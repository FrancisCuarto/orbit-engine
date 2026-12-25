//! The games of this computer: the remembered list and the search that fills it.
//!
//! A project is a folder with `proyecto.orbit`. The search only reads folder names and those
//! files, on its own thread, and never leaves the person's folders and local disks.

use std::collections::{HashMap, HashSet, VecDeque};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use motor_core::{parse_project, EXPORT_FILE, PROJECT_FILE};
use serde::{Deserialize, Serialize};

/// Folders below a disk or the personal folder that are still looked into.
const MAX_DEPTH: usize = 8;
/// Coming back to the list sooner than this only checks the projects already in it.
const SEARCH_AGAIN_AFTER: Duration = Duration::from_secs(600);
/// Never games, wherever they are, and huge.
const SKIP: [&str; 7] = [
    "Backups.backupdb",
    "node_modules",
    "target",
    "__pycache__",
    "venv",
    "site-packages",
    "lost+found",
];
/// Windows' own folders at the top of a disk.
const WINDOWS: [&str; 9] = [
    "$RECYCLE.BIN",
    "System Volume Information",
    "Windows",
    "Program Files",
    "Program Files (x86)",
    "ProgramData",
    "PerfLogs",
    "Recovery",
    "MSOCache",
];
/// The same for a disk with Linux or macOS installed.
const UNIX: [&str; 19] = [
    "System",
    "Library",
    "Applications",
    "bin",
    "boot",
    "dev",
    "etc",
    "lib",
    "lib64",
    "nix",
    "opt",
    "private",
    "proc",
    "run",
    "snap",
    "sys",
    "timeshift",
    "usr",
    "var",
];

/// One project of the list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    /// Last change to its scenes or project file, in seconds since 1970.
    pub modified: u64,
    /// `proyecto.orbit` has an error.
    #[serde(default)]
    pub broken: bool,
    /// The folder was not there the last time Studio looked.
    #[serde(default)]
    pub missing: bool,
    /// When it was last opened here.
    #[serde(default)]
    pub opened: Option<u64>,
    #[serde(default)]
    added: bool,
    #[serde(default)]
    hidden: bool,
    /// Where this project is in the main folder of its git repository; `path` itself unless it
    /// is inside a copy made with `git worktree`.
    main: PathBuf,
}

impl Entry {
    /// Reads the project in `dir`; `None` if there is none.
    fn read(dir: &Path) -> Option<Entry> {
        let file = dir.join(PROJECT_FILE);
        // A link or a pipe with that name is not opened.
        if !std::fs::symlink_metadata(&file).ok()?.is_file() {
            return None;
        }
        let path = canonical(dir)?;
        // shortcut: folders whose name is not valid text are left out, JSON can't keep them
        path.to_str()?;
        let mut text = String::new();
        let project = std::fs::File::open(&file)
            .and_then(|f| f.take(64 * 1024).read_to_string(&mut text))
            .ok()
            .and_then(|_| parse_project(&text).ok());
        let folder_name = path.file_name().unwrap_or(path.as_os_str());
        Some(Entry {
            name: match &project {
                Some(p) => p.name.replace('_', " "),
                None => folder_name.to_string_lossy().into_owned(),
            },
            modified: last_change(&path),
            broken: project.is_none(),
            missing: false,
            opened: None,
            added: false,
            hidden: false,
            main: main_copy(&path).unwrap_or_else(|| path.clone()),
            path,
        })
    }

    /// The person chose this very folder, so it is listed even if it is a copy.
    fn chosen(&self) -> bool {
        self.added || self.opened.is_some()
    }
}

fn seconds(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

pub fn now() -> u64 {
    seconds(SystemTime::now())
}

/// The newest change to the scenes and the project file of `dir`.
fn last_change(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .filter(|e| {
            let name = e.file_name();
            name == PROJECT_FILE || Path::new(&name).extension().is_some_and(|x| x == "dsl")
        })
        .filter_map(|e| e.metadata().ok()?.modified().ok())
        .map(seconds)
        .max()
        .unwrap_or(0)
}

/// The one true path of a folder, without the `\\?\` that Windows puts before a drive.
pub fn canonical(path: &Path) -> Option<PathBuf> {
    let real = std::fs::canonicalize(path).ok()?;
    let plain = real
        .to_str()
        .and_then(|s| s.strip_prefix(r"\\?\"))
        .filter(|s| s.as_bytes().get(1) == Some(&b':'))
        .map(PathBuf::from);
    Some(plain.unwrap_or(real))
}

/// For a project inside a `git worktree` copy, where it is in the main folder of the repository.
fn main_copy(dir: &Path) -> Option<PathBuf> {
    let root = dir.ancestors().find(|a| a.join(".git").exists())?;
    // A copy has a file `.git` that says `gitdir: <repository>/.git/worktrees/<name>`.
    let text = std::fs::read_to_string(root.join(".git")).ok()?;
    let git_dir = canonical(&root.join(text.trim().strip_prefix("gitdir:")?.trim()))?;
    let worktrees = git_dir.parent().filter(|p| p.ends_with("worktrees"))?;
    let shared = worktrees.parent()?;
    // Without a main folder (a bare repository) the repository itself tells the copies apart.
    let repository = if shared.ends_with(".git") {
        shared.parent()?
    } else {
        shared
    };
    Some(repository.join(dir.strip_prefix(root).ok()?))
}

/// What is remembered between runs.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    projects: Vec<Entry>,
    /// Folders added by hand: they are searched too.
    folders: Vec<PathBuf>,
    /// macOS: also search where the system asks for permission.
    everywhere: bool,
}

/// The list of projects, kept in `projects.json` next to Studio's other settings.
#[derive(Default)]
pub struct Projects {
    file: Option<PathBuf>,
    saved: Saved,
    /// The last change could not be written: what is in memory is newer than the file.
    unsaved: bool,
    last_search: Option<Instant>,
}

impl Projects {
    /// `<settings folder>/OrbitEngine/projects.json`; only in memory in tests.
    pub fn open_default() -> Self {
        if cfg!(test) {
            return Self::default();
        }
        Self::open(dirs::config_dir().map(|d| d.join("OrbitEngine").join("projects.json")))
    }

    fn open(file: Option<PathBuf>) -> Self {
        Self {
            saved: file.as_deref().and_then(load).unwrap_or_default(),
            file,
            unsaved: false,
            last_search: None,
        }
    }

    /// Changes the list and saves it. It is read again first, so two open Studios don't undo
    /// each other's changes.
    fn change(&mut self, f: impl FnOnce(&mut Saved)) {
        let file = self.file.as_deref().filter(|_| !self.unsaved);
        let before = file.and_then(load);
        let mut saved = before.clone().unwrap_or_else(|| self.saved.clone());
        f(&mut saved);
        if before.as_ref() != Some(&saved) {
            if let Some(file) = &self.file {
                let result = save(file, &saved);
                self.unsaved = result.is_err();
                if let Err(err) = result {
                    eprintln!("could not save the list of projects: {err}");
                }
            }
        }
        self.saved = saved;
    }

    /// What the list shows: the ones opened here first, newest first, then the rest by date.
    /// A game with several `git worktree` copies takes one row: the main folder's, or else the
    /// newest copy's. Copies that were opened or added by hand have their own row.
    pub fn rows(&self, search: &str) -> Vec<&Entry> {
        let search = search.trim().to_lowercase();
        let mut copies: HashMap<&Path, Vec<&Entry>> = HashMap::new();
        for e in &self.saved.projects {
            copies.entry(&e.main).or_default().push(e);
        }
        let mut rows: Vec<&Entry> = Vec::new();
        for group in copies.values() {
            // Taking the row of a game off the list must not bring up another of its copies.
            let removed = group
                .iter()
                .any(|e| e.hidden && (e.path == e.main || !e.chosen()));
            let best = group
                .iter()
                .max_by_key(|e| (!e.missing, e.path == e.main, e.modified, &e.path));
            rows.extend(group.iter().filter(|e| {
                !e.hidden && (e.chosen() || (!removed && best.is_some_and(|b| b.path == e.path)))
            }));
        }
        rows.retain(|e| {
            e.name.to_lowercase().contains(&search)
                || e.path.to_string_lossy().to_lowercase().contains(&search)
        });
        rows.sort_by(|a, b| {
            (b.opened, b.modified)
                .cmp(&(a.opened, a.modified))
                .then_with(|| a.path.cmp(&b.path))
        });
        rows
    }

    /// Notes that the project in `dir` was opened now. Does nothing if `dir` has no project.
    pub fn opened(&mut self, dir: &Path) {
        if let Some(mut entry) = Entry::read(dir) {
            entry.opened = Some(now());
            self.change(|s| put(s, entry));
        }
    }

    /// Adds a folder by hand. If it is not a project, the next search looks inside it.
    /// Returns whether it was a project.
    pub fn add_folder(&mut self, dir: &Path) -> bool {
        match Entry::read(dir) {
            Some(mut entry) => {
                entry.added = true;
                self.change(|s| put(s, entry));
                true
            }
            None => {
                let dir = dir.to_path_buf();
                self.change(|s| {
                    if !s.folders.contains(&dir) {
                        s.folders.push(dir);
                    }
                });
                false
            }
        }
    }

    /// Takes a project off the list. Its files are not touched.
    pub fn remove(&mut self, path: &Path) {
        self.change(|s| {
            // One that is gone is forgotten: if it comes back, it is listed again.
            s.projects.retain(|e| !(e.missing && e.path == path));
            for e in s.projects.iter_mut().filter(|e| e.path == path) {
                e.hidden = true;
            }
        });
    }

    pub fn everywhere(&self) -> bool {
        self.saved.everywhere
    }

    pub fn search_everywhere(&mut self) {
        self.change(|s| s.everywhere = true);
    }

    /// Checks the listed projects and looks for new ones; without `force`, only when the last
    /// search was a while ago.
    pub fn search(&self, force: bool) -> Search {
        let known = self.saved.projects.iter().map(|e| e.path.clone()).collect();
        let recent = self
            .last_search
            .is_some_and(|t| t.elapsed() < SEARCH_AGAIN_AFTER);
        if cfg!(test) || (recent && !force) {
            return Search::start(known, false, Places::default);
        }
        let (folders, everywhere) = (self.saved.folders.clone(), self.saved.everywhere);
        Search::start(known, true, move || {
            Places::of_this_computer(folders, everywhere)
        })
    }

    /// Takes in what the search found so far. Returns whether the search is still running.
    pub fn take(&mut self, search: &Search) -> bool {
        let mut found = Vec::new();
        let running = loop {
            match search.found.try_recv() {
                Ok(f) => found.push(f),
                Err(TryRecvError::Empty) => break true,
                Err(TryRecvError::Disconnected) => break false,
            }
        };
        if !found.is_empty() {
            self.change(|s| {
                for f in found {
                    match f {
                        Found::Project(entry) => put(s, *entry),
                        Found::Gone(path) => {
                            for e in s.projects.iter_mut().filter(|e| e.path == path) {
                                e.missing = true;
                            }
                        }
                    }
                }
            });
        }
        if !running && search.full {
            self.last_search = Some(Instant::now());
        }
        running
    }
}

/// Adds or updates a project. One that was taken off the list only comes back if the person
/// opens or adds it.
fn put(saved: &mut Saved, mut entry: Entry) {
    match saved.projects.iter_mut().find(|e| e.path == entry.path) {
        Some(old) => {
            entry.hidden = old.hidden && !entry.chosen();
            entry.opened = entry.opened.or(old.opened);
            entry.added |= old.added;
            *old = entry;
        }
        None => saved.projects.push(entry),
    }
}

fn load(file: &Path) -> Option<Saved> {
    serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()
}

/// Through another file, so a crash half way never leaves a cut list.
fn save(file: &Path, saved: &Saved) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let part = file.with_extension(format!("{}.part", std::process::id()));
    std::fs::write(&part, serde_json::to_string_pretty(saved)?)?;
    std::fs::rename(&part, file)
}

// ---------------------------------------------------------------------------------------
// Search

enum Found {
    Project(Box<Entry>),
    /// A listed project that is no longer there.
    Gone(PathBuf),
}

/// A search running on its own thread. Dropping it stops it.
pub struct Search {
    found: Receiver<Found>,
    stop: Arc<AtomicBool>,
    /// It also looks for new projects, not only at the known ones.
    full: bool,
}

impl Search {
    fn start(
        known: Vec<PathBuf>,
        full: bool,
        places: impl FnOnce() -> Places + Send + 'static,
    ) -> Self {
        let (tx, found) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        std::thread::spawn(move || {
            for dir in known {
                if stopped.load(Ordering::Relaxed) {
                    return;
                }
                let entry = Entry::read(&dir);
                if entry.as_ref().is_none_or(|e| e.path != dir) {
                    let _ = tx.send(Found::Gone(dir));
                }
                if let Some(entry) = entry {
                    let _ = tx.send(Found::Project(Box::new(entry)));
                }
            }
            walk(places(), &stopped, &mut |dir| {
                if let Some(entry) = Entry::read(dir) {
                    let _ = tx.send(Found::Project(Box::new(entry)));
                }
            });
        });
        Self { found, stop, full }
    }
}

impl Drop for Search {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Calls `found` with every folder that has a `proyecto.orbit`, the shallowest first.
/// Folders that can't be read are passed over.
fn walk(places: Places, stop: &AtomicBool, found: &mut dyn FnMut(&Path)) {
    let Places { roots, mut skip } = places;
    // A place inside another one is walked once, on its own.
    skip.extend(roots.iter().cloned());
    let mut pending: VecDeque<(PathBuf, usize)> = roots.into_iter().map(|r| (r, 0)).collect();
    while let Some((dir, depth)) = pending.pop_front() {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            // The kind of the entry itself: links are neither files nor folders.
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_file() && entry.file_name() == PROJECT_FILE {
                if !is_exported_game(&dir) {
                    found(&dir);
                }
            } else if kind.is_dir() && depth < MAX_DEPTH && !passed_over(&entry) {
                let path = entry.path();
                if !skip.contains(&path) {
                    pending.push_back((path, depth + 1));
                }
            }
        }
    }
}

/// The files inside a game exported to be played, not the project it came from.
fn is_exported_game(dir: &Path) -> bool {
    dir.ends_with("data") && dir.join(EXPORT_FILE).exists()
}

/// Hidden folders, programs and folders full of generated files.
fn passed_over(entry: &std::fs::DirEntry) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const HIDDEN_OR_SYSTEM: u32 = 0x2 | 0x4;
        if entry
            .metadata()
            .is_ok_and(|m| m.file_attributes() & HIDDEN_OR_SYSTEM != 0)
        {
            return true;
        }
    }
    let name = entry.file_name();
    let name = name.to_string_lossy();
    name.starts_with('.') || name.ends_with(".app") || SKIP.contains(&name.as_ref())
}

/// Where to search and what to leave out.
#[derive(Debug, Default)]
struct Places {
    roots: Vec<PathBuf>,
    skip: HashSet<PathBuf>,
}

impl Places {
    /// The personal folder, the person's local disks and the folders added by hand.
    fn of_this_computer(folders: Vec<PathBuf>, everywhere: bool) -> Self {
        let mut places = Self::default();
        // macOS asks for permission the first time a program reads these folders or an external
        // disk. Without the person's go-ahead they are left alone.
        let ask_first = cfg!(target_os = "macos") && !everywhere;
        if let Some(home) = dirs::home_dir() {
            if cfg!(target_os = "macos") {
                for name in ["Library", "Applications", "Movies", "Music", "Pictures"] {
                    places.skip.insert(home.join(name));
                }
            }
            if ask_first {
                for name in ["Desktop", "Documents", "Downloads"] {
                    places.skip.insert(home.join(name));
                }
            }
            places.skip.insert(home.join("snap"));
            places.roots.push(home);
        }
        // Studio already uses this one when it starts.
        places.roots.extend(crate::workdir::work_dir());
        for (path, local) in disks() {
            if !local {
                places.skip.insert(path);
            } else if !ask_first && is_the_persons(&path) {
                places.skip.extend(system_folders(&path));
                places.roots.push(path);
            }
        }
        places.roots.extend(folders);
        places
    }
}

/// The folders of `disk` that belong to a system. Names such as `dev` are only the system's when
/// there is one: on any other disk they are the person's.
fn system_folders(disk: &Path) -> Vec<PathBuf> {
    let has_unix = disk.join("etc").is_dir() && disk.join("usr").is_dir();
    let unix = if has_unix { &UNIX[..] } else { &[] };
    let names = WINDOWS.iter().chain(unix);
    names.map(|name| disk.join(name)).collect()
}

/// Whether a mounted disk is one the person sees as theirs.
fn is_the_persons(path: &Path) -> bool {
    cfg!(windows)
        || ["/media", "/run/media", "/mnt", "/Volumes"]
            .iter()
            .any(|p| path.starts_with(p))
}

/// The mounted disks and whether each one is in this computer (not on the network).
#[cfg(target_os = "linux")]
fn disks() -> Vec<(PathBuf, bool)> {
    parse_proc_mounts(&std::fs::read_to_string("/proc/self/mounts").unwrap_or_default())
}

#[cfg(target_os = "macos")]
fn disks() -> Vec<(PathBuf, bool)> {
    std::process::Command::new("/sbin/mount")
        .output()
        .map(|out| parse_macos_mount(&String::from_utf8_lossy(&out.stdout)))
        .unwrap_or_default()
}

#[cfg(windows)]
fn disks() -> Vec<(PathBuf, bool)> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetDriveTypeW(root: *const u16) -> u32;
        fn SetThreadErrorMode(mode: u32, old: *mut u32) -> i32;
    }
    const FAIL_CRITICAL_ERRORS: u32 = 1;
    const REMOVABLE: u32 = 2;
    const FIXED: u32 = 3;
    // Without this, a card reader with no card makes Windows show an error window.
    // SAFETY: a null `old` is allowed; it only changes this thread.
    unsafe { SetThreadErrorMode(FAIL_CRITICAL_ERRORS, std::ptr::null_mut()) };
    ('C'..='Z')
        .map(|letter| format!("{letter}:\\"))
        .filter(|root| {
            let wide: Vec<u16> = root.encode_utf16().chain([0]).collect();
            // SAFETY: `wide` ends in 0 and outlives the call.
            matches!(unsafe { GetDriveTypeW(wide.as_ptr()) }, REMOVABLE | FIXED)
        })
        .map(|root| (PathBuf::from(root), true))
        .collect()
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn disks() -> Vec<(PathBuf, bool)> {
    Vec::new()
}

/// Lines such as `/dev/sdb1 /run/media/ana/My\040disk ext4 rw 0 0`.
#[cfg(any(target_os = "linux", test))]
fn parse_proc_mounts(text: &str) -> Vec<(PathBuf, bool)> {
    const LOCAL: [&str; 17] = [
        "ext2", "ext3", "ext4", "btrfs", "xfs", "f2fs", "jfs", "zfs", "bcachefs", "vfat", "exfat",
        "ntfs", "ntfs3", "fuseblk", "hfs", "hfsplus", "apfs",
    ];
    text.lines()
        .filter_map(|line| {
            let mut fields = line.split(' ').skip(1);
            let path = fields.next()?;
            let kind = fields.next()?;
            let path = path
                .replace("\\040", " ")
                .replace("\\011", "\t")
                .replace("\\012", "\n")
                .replace("\\134", "\\");
            Some((PathBuf::from(path), LOCAL.contains(&kind)))
        })
        .collect()
}

/// Lines such as `/dev/disk4s1 on /Volumes/My disk (apfs, local, nodev)`.
#[cfg(any(target_os = "macos", test))]
fn parse_macos_mount(text: &str) -> Vec<(PathBuf, bool)> {
    text.lines()
        .filter_map(|line| {
            let (path, flags) = line.split_once(" on ")?.1.rsplit_once(" (")?;
            let local = flags
                .trim_end_matches(')')
                .split(", ")
                .any(|f| f == "local");
            Some((PathBuf::from(path), local))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("orbit-projects-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        canonical(&dir).unwrap()
    }

    fn game(dir: &Path, name: &str) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join("a.dsl"), "scene a mode=2d\n").unwrap();
        std::fs::write(dir.join(PROJECT_FILE), format!("game {name} start=a\n")).unwrap();
    }

    /// Searches `root` to the end and takes in what it finds.
    fn search(projects: &mut Projects, root: &Path) {
        let known = projects.saved.projects.iter().map(|e| e.path.clone());
        let roots = vec![root.to_path_buf()];
        let search = Search::start(known.collect(), true, move || Places {
            roots,
            skip: HashSet::new(),
        });
        while projects.take(&search) {
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn names(projects: &Projects, text: &str) -> Vec<String> {
        let rows = projects.rows(text);
        rows.iter().map(|e| e.name.clone()).collect()
    }

    fn sorted(projects: &Projects) -> Vec<String> {
        let mut names = names(projects, "");
        names.sort();
        names
    }

    fn entry(path: &str, modified: u64) -> Entry {
        Entry {
            path: path.into(),
            name: path.trim_start_matches('/').into(),
            modified,
            broken: false,
            missing: false,
            opened: None,
            added: false,
            hidden: false,
            main: path.into(),
        }
    }

    #[test]
    fn finds_games_and_passes_over_the_rest() {
        let root = temp("walk");
        game(&root.join("juegos/Mi juego"), "Mi_juego");
        game(&root.join("juegos/Mi juego/dentro"), "Dentro");
        for name in ["node_modules", "target", ".oculta", "Algo.app"] {
            game(&root.join(name).join("x"), "No");
        }
        let deep = |levels: usize| (0..levels).fold(root.clone(), |d, i| d.join(format!("n{i}")));
        game(&deep(MAX_DEPTH), "Hondo");
        game(&deep(MAX_DEPTH + 1), "Demasiado");
        std::fs::create_dir_all(root.join("roto")).unwrap();
        std::fs::write(root.join("roto").join(PROJECT_FILE), [0xff, 0xfe, b'x']).unwrap();
        game(&root.join("Mi juego-Linux/data"), "Exportado");
        std::fs::write(root.join("Mi juego-Linux/data").join(EXPORT_FILE), "").unwrap();
        // A folder with that name is not a project.
        std::fs::create_dir_all(root.join("carpeta").join(PROJECT_FILE)).unwrap();

        let mut projects = Projects::default();
        search(&mut projects, &root);
        assert_eq!(sorted(&projects), ["Dentro", "Hondo", "Mi juego", "roto"]);
        let broken: Vec<bool> = projects.rows("roto").iter().map(|e| e.broken).collect();
        assert_eq!(broken, [true]);
        assert!(projects.rows("mi juego")[0].modified > 0);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn links_are_not_followed_and_locked_folders_are_passed_over() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let root = temp("links");
        let outside = temp("links-outside");
        game(&outside, "Afuera");
        game(&root.join("bueno"), "Bueno");
        symlink(&outside, root.join("enlace")).unwrap();
        symlink(&root, root.join("bueno/vuelta")).unwrap();
        std::fs::create_dir_all(root.join("falso")).unwrap();
        let real = outside.join(PROJECT_FILE);
        symlink(real, root.join("falso").join(PROJECT_FILE)).unwrap();
        let locked = root.join("cerrada");
        game(&locked.join("x"), "Cerrado");
        let lock = |mode| std::fs::set_permissions(&locked, PermissionsExt::from_mode(mode));
        lock(0o000).unwrap();
        // The administrator can read everything.
        let can_read = std::fs::read_dir(&locked).is_ok();

        let mut projects = Projects::default();
        search(&mut projects, &root);
        lock(0o755).unwrap();
        if !can_read {
            assert_eq!(names(&projects, ""), ["Bueno"]);
        }
        std::fs::remove_dir_all(&root).unwrap();
        std::fs::remove_dir_all(&outside).unwrap();
    }

    #[test]
    fn a_place_inside_another_is_walked_once_and_left_out_ones_never() {
        let root = temp("places");
        game(&root.join("disco/a"), "A");
        game(&root.join("red/b"), "B");
        let mut found = Vec::new();
        let places = Places {
            roots: vec![root.clone(), root.join("disco")],
            skip: HashSet::from([root.join("red")]),
        };
        walk(places, &AtomicBool::new(false), &mut |d| {
            found.push(d.to_path_buf())
        });
        assert_eq!(found, [root.join("disco/a")]);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_folder_called_dev_is_the_systems_only_next_to_a_system() {
        let disk = temp("system");
        let dev = disk.join("dev");
        assert!(!system_folders(&disk).contains(&dev));
        assert!(system_folders(&disk).contains(&disk.join("Program Files")));
        std::fs::create_dir_all(disk.join("etc")).unwrap();
        std::fs::create_dir_all(disk.join("usr")).unwrap();
        assert!(system_folders(&disk).contains(&dev));
        std::fs::remove_dir_all(&disk).unwrap();
    }

    #[test]
    fn a_list_that_cannot_be_written_still_works_until_closing() {
        let root = temp("readonly");
        game(&root.join("a"), "A");
        game(&root.join("b"), "B");
        // A folder where the list should be: it can't be replaced.
        let file = root.join("projects.json");
        std::fs::create_dir_all(file.join("x")).unwrap();
        let mut projects = Projects::open(Some(file.clone()));
        projects.add_folder(&root.join("a"));
        // Now there is an old list that can be read again.
        std::fs::remove_dir_all(&file).unwrap();
        std::fs::write(&file, "{}").unwrap();
        projects.add_folder(&root.join("b"));
        assert_eq!(sorted(&projects), ["A", "B"]);
        assert_eq!(sorted(&Projects::open(Some(file))), ["A", "B"]);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn copies_of_two_bare_repositories_are_two_games() {
        let root = temp("bare");
        for name in ["a", "b"] {
            let git_dir = root.join(format!("{name}.git/worktrees/w"));
            std::fs::create_dir_all(&git_dir).unwrap();
            game(&root.join(name).join("juego"), name);
            let link = format!("gitdir: {}\n", git_dir.display());
            std::fs::write(root.join(name).join(".git"), link).unwrap();
        }
        let mut projects = Projects::default();
        search(&mut projects, &root);
        assert_eq!(sorted(&projects), ["a", "b"]);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_stopped_search_ends_at_once() {
        let root = temp("stop");
        for i in 0..50 {
            game(&root.join(format!("g{i}")), "G");
        }
        let places = |root: &Path| Places {
            roots: vec![root.to_path_buf()],
            skip: HashSet::new(),
        };
        let stop = AtomicBool::new(false);
        let mut found = 0;
        walk(places(&root), &stop, &mut |_| {
            found += 1;
            stop.store(true, Ordering::Relaxed);
        });
        assert_eq!(found, 1);

        // Closing the list drops the search, which tells its thread to stop.
        let search = Search::start(Vec::new(), true, Places::default);
        let stop = search.stop.clone();
        drop(search);
        assert!(stop.load(Ordering::Relaxed));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn git_copies_of_a_game_take_one_row() {
        let root = temp("git");
        let repo = root.join("motor");
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        game(&repo.join("examples/nova"), "Nova");
        let copy = |name: &str| {
            let git_dir = repo.join(".git/worktrees").join(name);
            std::fs::create_dir_all(&git_dir).unwrap();
            let dir = root.join("copias").join(name);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join(".git"), format!("gitdir: {}\n", git_dir.display())).unwrap();
            game(&dir.join("examples/nova"), "Nova");
            dir
        };
        let (one, two) = (copy("uno"), copy("dos"));
        // Only in a copy: a real project, it must be listed.
        game(&two.join("examples/faro"), "Faro");
        // Another clone of the repository is another project.
        std::fs::create_dir_all(root.join("clon/.git")).unwrap();
        game(&root.join("clon/examples/nova"), "Nova");

        let mut projects = Projects::default();
        search(&mut projects, &root);
        let paths = |p: &Projects, text: &str| -> Vec<PathBuf> {
            let mut paths: Vec<_> = p.rows(text).iter().map(|e| e.path.clone()).collect();
            paths.sort();
            paths
        };
        let clone = root.join("clon/examples/nova");
        let main = repo.join("examples/nova");
        assert_eq!(paths(&projects, "nova"), [clone.clone(), main.clone()]);
        assert_eq!(paths(&projects, "faro"), [two.join("examples/faro")]);

        // A copy that was opened has its own row, and taking it off leaves the main one.
        let opened = one.join("examples/nova");
        projects.opened(&opened);
        assert_eq!(projects.rows("nova")[0].path, opened);
        assert_eq!(projects.rows("nova").len(), 3);
        projects.remove(&opened);
        assert_eq!(paths(&projects, "nova"), [clone.clone(), main.clone()]);
        // Taking the main one off does not bring up the copies.
        projects.remove(&main);
        search(&mut projects, &root);
        assert_eq!(paths(&projects, "nova"), [clone]);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn opened_first_then_newest_and_filtered() {
        let mut projects = Projects::default();
        projects.saved.projects = vec![
            entry("/viejo", 10),
            entry("/nuevo", 90),
            Entry {
                opened: Some(5),
                ..entry("/abierto-antes", 1)
            },
            Entry {
                opened: Some(7),
                ..entry("/abierto", 2)
            },
        ];
        assert_eq!(
            names(&projects, ""),
            ["abierto", "abierto-antes", "nuevo", "viejo"]
        );
        assert_eq!(names(&projects, " ABIERTO-"), ["abierto-antes"]);
        assert!(names(&projects, "zzz").is_empty());
    }

    #[test]
    fn the_list_is_remembered_and_removing_never_deletes() {
        let root = temp("saved");
        let file = root.join("config/OrbitEngine/projects.json");
        let (a, b) = (root.join("juegos/a"), root.join("juegos/b"));
        game(&a, "A");
        game(&b, "B");
        let mut projects = Projects::open(Some(file.clone()));
        search(&mut projects, &root);
        projects.opened(&b);
        assert_eq!(names(&Projects::open(Some(file.clone())), ""), ["B", "A"]);

        // Removed: hidden for good, files untouched, until it is added by hand.
        projects.remove(&a);
        search(&mut projects, &root);
        assert_eq!(names(&projects, ""), ["B"]);
        assert!(a.join("a.dsl").is_file() && a.join(PROJECT_FILE).is_file());
        assert!(projects.add_folder(&a));
        assert_eq!(names(&projects, ""), ["B", "A"]);

        // Gone: still listed, marked, and it can be taken off.
        std::fs::remove_dir_all(&b).unwrap();
        search(&mut projects, &root);
        assert!(projects.rows("b")[0].missing);
        projects.remove(&b);
        assert_eq!(names(&Projects::open(Some(file.clone())), ""), ["A"]);
        // Back again: it is listed as any other.
        game(&b, "B");
        search(&mut projects, &root);
        assert_eq!(sorted(&projects), ["A", "B"]);

        // A folder that is not a project is kept to search in it.
        assert!(!projects.add_folder(&root));
        assert_eq!(
            Projects::open(Some(file.clone())).saved.folders,
            std::slice::from_ref(&root)
        );

        // Another Studio's changes are kept.
        let mut other = Projects::open(Some(file.clone()));
        other.remove(&a);
        projects.opened(&b);
        assert_eq!(names(&projects, ""), ["B"]);

        // A damaged list starts empty instead of failing.
        std::fs::write(&file, "{").unwrap();
        assert!(Projects::open(Some(file)).rows("").is_empty());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn network_disks_are_told_apart() {
        let linux = parse_proc_mounts(
            "/dev/sda1 / ext4 rw 0 0\n/dev/sdb1 /run/media/ana/Mi\\040disco ntfs3 rw 0 0\n\
             nas:/x /mnt/nas nfs4 rw 0 0\nana@pc: /home/ana/pc fuse.sshfs rw 0 0\nbroken\n",
        );
        let expected = [
            ("/", true),
            ("/run/media/ana/Mi disco", true),
            ("/mnt/nas", false),
            ("/home/ana/pc", false),
        ];
        assert_eq!(linux, expected.map(|(p, l)| (PathBuf::from(p), l)));
        let macos = parse_macos_mount(
            "/dev/disk3s1 on / (apfs, sealed, local, read-only)\n\
             /dev/disk4s1 on /Volumes/Mi disco (USB) (apfs, local, nodev)\n\
             //ana@nas/x on /Volumes/x (smbfs, nodev, nosuid)\n",
        );
        let expected = [
            ("/", true),
            ("/Volumes/Mi disco (USB)", true),
            ("/Volumes/x", false),
        ];
        assert_eq!(macos, expected.map(|(p, l)| (PathBuf::from(p), l)));
    }

    /// `cargo test --release -p motor-studio -- --ignored --nocapture real_search`
    #[test]
    #[ignore = "searches this computer, to measure it"]
    fn real_search() {
        let start = Instant::now();
        let mut projects = Projects::default();
        let search = Search::start(Vec::new(), true, || {
            Places::of_this_computer(Vec::new(), true)
        });
        let mut first = None;
        while projects.take(&search) {
            if first.is_none() && !projects.saved.projects.is_empty() {
                first = Some(start.elapsed());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        println!("first at {first:?}, all in {:?}", start.elapsed());
        println!("{} found", projects.saved.projects.len());
        for e in projects.rows("") {
            println!("{} | {} | {}", e.name, e.modified, e.path.display());
        }
        if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
            println!(
                "{}",
                status.lines().find(|l| l.starts_with("VmHWM")).unwrap()
            );
        }
    }
}
