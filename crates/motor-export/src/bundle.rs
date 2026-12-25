//! The files of an exported game on each system, and writing them.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use image::DynamicImage;
use motor_core::{ExportInfo, EXPORT_FILE, EXPORT_ICON};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::{macos, png_bytes, Export, ExportError, Target, FILTER};

/// One file of the exported game. Its path starts with the game's folder and uses `/`.
pub struct Entry {
    pub path: String,
    pub bytes: Vec<u8>,
    pub program: bool,
}

const README: &str = "LEEME - README.txt";

fn forbidden(c: char) -> bool {
    c.is_control() || r#"<>:"/\|?*"#.contains(c)
}

/// Names that Windows keeps for devices, with any extension.
fn reserved(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default();
    let stem = stem.trim().to_uppercase();
    let numbered = |s: &str| {
        stem.strip_prefix(s)
            .is_some_and(|n| n.chars().count() == 1 && n != "0" && n.chars().all(char::is_numeric))
    };
    ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str()) || numbered("COM") || numbered("LPT")
}

/// Whether Windows, the strictest one, can have a file with this name.
pub fn works_on_windows(name: &str) -> bool {
    !name.contains(forbidden) && !name.ends_with(['.', ' ']) && !reserved(name)
}

/// The title as a file name that every system accepts.
pub fn file_name(title: &str) -> String {
    let name: String = title.chars().filter(|c| !forbidden(*c)).take(60).collect();
    let name = name.trim().trim_end_matches(['.', ' ']);
    if name.is_empty() || name.starts_with('.') || reserved(name) {
        format!("Juego {}", name.trim_start_matches('.'))
            .trim()
            .into()
    } else {
        name.into()
    }
}

/// What the player opens with a double click.
pub fn program_name(target: Target, info: &ExportInfo) -> String {
    let name = file_name(&info.title);
    match target {
        Target::Windows => format!("{name}.exe"),
        Target::Macos => format!("{name}.app"),
        Target::Linux => format!("{name}.x86_64"),
    }
}

pub fn entries(
    target: Target,
    players: &Path,
    info: &ExportInfo,
    icon: &DynamicImage,
    game: BTreeMap<String, Vec<u8>>,
) -> Result<Vec<Entry>, ExportError> {
    let read = |file: &str| {
        let path = players.join(file);
        fs::read(&path).map_err(|e| ExportError::CannotRead {
            path,
            msg: e.to_string(),
        })
    };
    let broken = |msg: String| ExportError::BrokenPlayer { target, msg };
    let mut program = read(target.program())?;
    let licenses = read(target.licenses())?;
    let name = file_name(&info.title);
    let opens = program_name(target, info);

    let mut entries = Vec::new();
    let mut add = |path: String, bytes: Vec<u8>, program: bool| {
        entries.push(Entry {
            path: format!("{name}/{path}"),
            bytes,
            program,
        })
    };
    add(README.into(), readme(target, &info.title).into(), false);
    let window_icon = png_bytes(&icon.resize_exact(256, 256, FILTER));
    if target == Target::Macos {
        const PROGRAM: &str = "motor-player";
        let mut resources: Vec<(String, Vec<u8>)> = game
            .into_iter()
            .map(|(path, bytes)| (format!("Resources/data/{path}"), bytes))
            .collect();
        resources.push(("Resources/icon.icns".into(), macos::icns(icon)));
        resources.push(("Resources/LICENSES.txt".into(), licenses));
        let hashed: Vec<_> = resources.iter().map(|(p, b)| (p.clone(), &b[..])).collect();
        let list = macos::code_resources(&hashed);
        let plist = macos::info_plist(&info.title, &info.id, PROGRAM);
        macos::resign(&mut program, plist.as_bytes(), list.as_bytes()).map_err(broken)?;
        let app = format!("{opens}/Contents");
        add(format!("{app}/Info.plist"), plist.into(), false);
        add(format!("{app}/MacOS/{PROGRAM}"), program, true);
        add(
            format!("{app}/_CodeSignature/CodeResources"),
            list.into(),
            false,
        );
        for (path, bytes) in resources {
            add(format!("{app}/{path}"), bytes, false);
        }
    } else {
        for (path, bytes) in game {
            add(format!("data/{path}"), bytes, false);
        }
        add(format!("data/{EXPORT_ICON}"), window_icon.clone(), false);
        add("LICENSES.txt".into(), licenses, false);
        if target == Target::Windows {
            let program = dress_exe(program, &info.title, icon).map_err(broken)?;
            add(opens, program, true);
        } else {
            add("icon.png".into(), window_icon, false);
            add(opens, program, true);
        }
    }
    Ok(entries)
}

/// Gives a Windows program the game's icon and name.
fn dress_exe(program: Vec<u8>, title: &str, icon: &DynamicImage) -> Result<Vec<u8>, String> {
    let mut exe = editpe::Image::parse(program).map_err(|e| e.to_string())?;
    let mut resources = exe.resource_directory().cloned().unwrap_or_default();
    // editpe adds icons without taking the old ones out.
    resources.remove_main_icon().map_err(|e| e.to_string())?;
    let mut sizes = Vec::new();
    for side in [256u32, 128, 64, 48, 32, 24, 16] {
        sizes.push((side, png_bytes(&icon.resize_exact(side, side, FILTER))));
    }
    resources
        .set_main_icon(ico(&sizes))
        .map_err(|e| e.to_string())?;
    let mut version = resources
        .get_version_info()
        .map_err(|e| e.to_string())?
        .unwrap_or_default();
    for table in &mut version.strings {
        for key in ["ProductName", "FileDescription"] {
            table.strings.insert(key.into(), title.into());
        }
    }
    resources
        .set_version_info(&version)
        .map_err(|e| e.to_string())?;
    exe.set_resource_directory(resources)
        .map_err(|e| e.to_string())?;
    Ok(exe.data().to_vec())
}

/// A Windows icon file with one PNG per size.
fn ico(images: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut out = vec![0, 0, 1, 0, images.len() as u8, 0];
    let mut at = 6 + 16 * images.len();
    for (side, png) in images {
        // 256 is written as 0.
        out.extend([*side as u8, *side as u8, 0, 0, 1, 0, 32, 0]);
        out.extend((png.len() as u32).to_le_bytes());
        out.extend((at as u32).to_le_bytes());
        at += png.len();
    }
    for (_, png) in images {
        out.extend(png);
    }
    out
}

/// How to open the game, for whoever receives it: they don't have Studio's guide.
fn readme(target: Target, title: &str) -> String {
    let (es, en) = match target {
        Target::Windows => (
            "Descomprime todo el .zip y abre el programa con doble clic.\n\
             Si Windows avisa de que protegió tu equipo: Más información > Ejecutar de todas formas.\n\
             Con el Control inteligente de aplicaciones activado, Windows no deja abrirlo.",
            "Extract the whole .zip and open the program with a double click.\n\
             If Windows says it protected your PC: More info > Run anyway.\n\
             With Smart App Control turned on, Windows does not let you open it.",
        ),
        Target::Macos => (
            "Descomprime el .zip y abre el juego con doble clic.\n\
             La primera vez macOS avisa de que no puede verificarlo. Cierra el aviso, abre\n\
             Ajustes del Sistema > Privacidad y seguridad y pulsa Abrir igualmente.",
            "Extract the .zip and open the game with a double click.\n\
             The first time, macOS warns that it cannot verify it. Close the warning, open\n\
             System Settings > Privacy & Security and press Open Anyway.",
        ),
        Target::Linux => (
            "Descomprime todo el .zip y abre el archivo .x86_64 con doble clic.\n\
             Si no se abre: clic derecho > Propiedades > Permitir ejecutar como programa.",
            "Extract the whole .zip and open the .x86_64 file with a double click.\n\
             If it does not open: right click > Properties > Allow executing as program.",
        ),
    };
    let keys_es = "Esc: pausa y salir. F11: pantalla completa. Se puede jugar con mando.";
    let keys_en = "Esc: pause and quit. F11: full screen. You can play with a gamepad.";
    let text = format!(
        "{title}\n\nESPAÑOL\n{es}\n{keys_es}\n\nENGLISH\n{en}\n{keys_en}\n\n\
         Hecho con / Made with Orbit Engine\n"
    );
    // Notepad on old Windows needs both characters.
    if target == Target::Windows {
        text.replace('\n', "\r\n")
    } else {
        text
    }
}

/// Writes the `.zip` and, for this computer's system, the folder. Everything is prepared aside
/// and put in place at the end.
pub fn write(
    request: &Export,
    info: &ExportInfo,
    entries: &[Entry],
) -> Result<(PathBuf, Option<PathBuf>), ExportError> {
    let out = &request.out;
    let name = file_name(&info.title);
    let system = request.target.name();
    let zip = out.join(format!("{name}-{system}.zip"));
    let folder = (request.target == Target::host()).then(|| out.join(format!("{name}-{system}")));

    for old in folder.iter().chain([&zip]).filter(|p| p.exists()) {
        if !made_by_orbit(old) {
            return Err(ExportError::NotOurs(old.clone()));
        }
        if !request.replace {
            return Err(ExportError::Exists(old.clone()));
        }
    }

    let cannot = |path: &Path, e: std::io::Error| ExportError::CannotWrite {
        path: path.to_path_buf(),
        msg: e.to_string(),
    };
    fs::create_dir_all(out).map_err(|e| cannot(out, e))?;
    // A new folder each time: an old one may hold the only copy of an earlier export.
    let dir = (0..)
        .map(|n| out.join(format!(".orbit-export-{}-{n}", std::process::id())))
        .find(|dir| !dir.exists())
        .expect("some number is free");
    fs::create_dir(&dir).map_err(|e| cannot(out, e))?;
    let mut aside = Aside { dir, keep: false };

    let new_zip = aside.dir.join("new.zip");
    write_zip(&new_zip, entries).map_err(|e| cannot(out, e))?;
    let mut ready = vec![(new_zip, zip.clone())];
    if let Some(folder) = &folder {
        let new_folder = aside.dir.join("new");
        write_folder(&new_folder, entries).map_err(|e| cannot(out, e))?;
        ready.push((new_folder.join(&name), folder.clone()));
    }
    put_in_place(&mut aside, &ready)?;
    Ok((zip, folder))
}

/// A folder for the work in progress, gone when it ends unless `keep`.
struct Aside {
    dir: PathBuf,
    keep: bool,
}

impl Drop for Aside {
    fn drop(&mut self) {
        if !self.keep {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }
}

/// Moves each new file or folder to its place. If one fails, the old ones come back.
fn put_in_place(aside: &mut Aside, ready: &[(PathBuf, PathBuf)]) -> Result<(), ExportError> {
    let mut undo: Vec<(PathBuf, Option<PathBuf>)> = Vec::new();
    let mut place = |i: usize, new: &Path, to: &Path| -> std::io::Result<()> {
        let old = aside.dir.join(format!("old{i}"));
        let had = to.exists();
        if had {
            fs::rename(to, &old)?;
        }
        undo.push((to.to_path_buf(), had.then_some(old)));
        fs::rename(new, to)
    };
    for (i, (new, to)) in ready.iter().enumerate() {
        if let Err(e) = place(i, new, to) {
            for (to, old) in undo.iter().rev() {
                if to.exists() {
                    let _ = fs::rename(to, aside.dir.join(format!("undone{i}")));
                }
                if let Some(old) = old {
                    aside.keep |= fs::rename(old, to).is_err();
                }
            }
            // It holds the only copy of what was there.
            if aside.keep {
                return Err(ExportError::KeptAside(aside.dir.clone()));
            }
            return Err(ExportError::InUse {
                path: to.clone(),
                msg: e.to_string(),
            });
        }
    }
    Ok(())
}

fn write_zip(path: &Path, entries: &[Entry]) -> std::io::Result<()> {
    let mut zip = ZipWriter::new(std::io::BufWriter::new(fs::File::create(path)?));
    for entry in entries {
        let mode = if entry.program { 0o755 } else { 0o644 };
        zip.start_file(
            &entry.path,
            // On Windows the default loses "this is a program", which macOS and Linux need.
            SimpleFileOptions::default()
                .system(zip::System::Unix)
                .unix_permissions(mode),
        )?;
        zip.write_all(&entry.bytes)?;
    }
    zip.finish()?.flush()
}

fn write_folder(root: &Path, entries: &[Entry]) -> std::io::Result<()> {
    for entry in entries {
        let path = root.join(&entry.path);
        fs::create_dir_all(path.parent().unwrap_or(root))?;
        fs::write(&path, &entry.bytes)?;
        #[cfg(unix)]
        if entry.program {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755))?;
        }
    }
    Ok(())
}

/// An export carries the game's `exportar.orbit` in its `data` folder; nothing else is replaced.
fn made_by_orbit(path: &Path) -> bool {
    let marker = format!("data/{EXPORT_FILE}");
    if path.is_dir() {
        return path.join(&marker).is_file()
            || fs::read_dir(path).into_iter().flatten().flatten().any(|e| {
                let resources = e.path().join("Contents/Resources");
                resources.join(&marker).is_file()
            });
    }
    // A file that is not a zip, or a zip of something else, is somebody's.
    let mut start = [0; 2];
    let is_zip = fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut start))
        .is_ok()
        && &start == b"PK";
    is_zip
        && fs::File::open(path)
            .ok()
            .and_then(|f| ZipArchive::new(f).ok())
            .is_some_and(|zip| {
                zip.file_names()
                    .any(|n| n.is_ok_and(|n| n.ends_with(&marker)))
            })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_previous_export_that_cannot_go_back_is_kept() {
        let root = std::env::temp_dir().join(format!("orbit-aside-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (dir, to) = (root.join("aside"), root.join("Nova-Linux"));
        for folder in [&dir.join("new"), &to] {
            fs::create_dir_all(folder).unwrap();
        }
        fs::write(dir.join("new/a"), "new").unwrap();
        fs::write(to.join("a"), "old").unwrap();
        // The new folder cannot be moved away again, and the second file does not exist.
        fs::create_dir_all(dir.join("undone1/x")).unwrap();
        let ready = [
            (dir.join("new"), to),
            (dir.join("nothing"), root.join("Nova-Linux.zip")),
        ];
        let mut aside = Aside {
            dir: dir.clone(),
            keep: false,
        };
        let error = put_in_place(&mut aside, &ready).unwrap_err();
        drop(aside);
        assert_eq!(error, ExportError::KeptAside(dir.clone()));
        assert_eq!(fs::read(dir.join("old0/a")).unwrap(), b"old");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn titles_become_names_every_system_accepts() {
        for (title, name) in [
            ("Nova", "Nova"),
            ("¿Dónde está el faro?", "¿Dónde está el faro"),
            ("A/B: C...", "AB C"),
            ("CON", "Juego CON"),
            ("com1.txt", "Juego com1.txt"),
            ("Comando", "Comando"),
            ("???", "Juego"),
            (".oculto", "Juego oculto"),
            ("冒険", "冒険"),
        ] {
            assert_eq!(file_name(title), name, "{title}");
        }
    }
}
