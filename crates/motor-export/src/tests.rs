//! Whole exports, with small stand-ins for the players. CI exports with the real ones.

use std::io::Read;

use super::*;

/// A project folder, an output folder and players.
struct Case {
    game: PathBuf,
    out: PathBuf,
    players: PathBuf,
}

fn case(name: &str) -> Case {
    let root = std::env::temp_dir().join(format!("orbit-export-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let case = Case {
        game: root.join("juego"),
        out: root.join("salida"),
        players: root.join("players"),
    };
    fs::create_dir_all(case.game.join("assets")).unwrap();
    for target in [Target::Macos, Target::Linux] {
        let program = case.players.join(target.program());
        fs::create_dir_all(program.parent().unwrap()).unwrap();
        fs::write(&program, macos::tests::signed_program(2)).unwrap();
        fs::write(case.players.join(target.licenses()), "notices").unwrap();
    }
    case
}

impl Case {
    fn put(&self, file: &str, text: &str) -> &Self {
        fs::write(self.game.join(file), text).unwrap();
        self
    }

    fn png(&self, file: &str) -> &Self {
        let picture = DynamicImage::new_rgba8(4, 2);
        fs::write(self.game.join(file), png_bytes(&picture)).unwrap();
        self
    }

    fn request(&self, target: Target) -> Export {
        Export {
            game: self.game.join("proyecto.orbit"),
            title: Some("Mi juego: ¡ya!".into()),
            icon: None,
            target,
            out: self.out.clone(),
            replace: false,
            players: self.players.clone(),
        }
    }
}

/// A game of two scenes with shared elements, and things that must stay at home.
fn full_game(name: &str) -> Case {
    let case = case(name);
    case.put(
        "proyecto.orbit",
        "# nota privada\ngame Mi_juego start=a autosave\nkeep n\n",
    )
    .put(
        "a.dsl",
        "# nota privada\nuse elementos.dsl\nscene a mode=2d\nvar n=0\ne h :heroe at(0,0)\n\
             on start -> p(h img(on.png)), add(n 0.00001), goto(b)\n",
    )
    .put("b.dsl", "scene b mode=2d\n")
    .put(
        "elementos.dsl",
        "# nota privada\ndef heroe @rect(1,1) img(heroe.png)\n",
    )
    .put("pin_feedback.json", "nota privada")
    .put("intent.ir.txt", "nota privada")
    .put("claves.txt", "nota privada")
    .png("assets/heroe.png")
    .png("assets/on.png")
    .png("assets/sin_usar.png");
    case
}

fn zip_files(zip: &Path) -> Vec<(String, u32, Vec<u8>)> {
    let mut zip = zip::ZipArchive::new(fs::File::open(zip).unwrap()).unwrap();
    let mut files: Vec<_> = (0..zip.len())
        .map(|i| {
            let mut file = zip.by_index(i).unwrap();
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes).unwrap();
            let name = file.name().unwrap().into_owned();
            (name, file.unix_mode().unwrap() & 0o777, bytes)
        })
        .collect();
    files.sort();
    files
}

#[test]
fn has_what_the_game_uses_and_nothing_else() {
    let case = full_game("todo");
    let done = export(&case.request(Target::Linux)).unwrap();
    assert_eq!(done.zip, case.out.join("Mi juego ¡ya!-Linux.zip"));
    let files = zip_files(&done.zip);
    let names: Vec<_> = files.iter().map(|f| f.0.as_str()).collect();
    assert_eq!(
        names,
        [
            "LEEME - README.txt",
            "LICENSES.txt",
            "Mi juego ¡ya!.x86_64",
            "data/a.dsl",
            "data/assets/heroe.png",
            "data/assets/on.png",
            "data/b.dsl",
            "data/elementos.dsl",
            "data/exportar.orbit",
            "data/exportar.png",
            "data/proyecto.orbit",
            "icon.png",
        ]
        .map(|f| format!("Mi juego ¡ya!/{f}"))
    );
    for (name, mode, bytes) in &files {
        let program = name.ends_with(".x86_64");
        assert_eq!(*mode, if program { 0o755 } else { 0o644 }, "{name}");
        let text = String::from_utf8_lossy(bytes);
        assert!(!text.contains("privada"), "{name}");
        assert!(!text.contains("orbit-export-"), "a path in {name}");
    }
    let scene = files.iter().find(|f| f.0.ends_with("a.dsl")).unwrap();
    let scene = String::from_utf8_lossy(&scene.2);
    assert!(
        scene.contains("0.00001"),
        "the text is not rewritten: {scene}"
    );

    // The player finds a game it can play.
    if let Some(folder) = &done.folder {
        let source = motor_core::project::DirSource::open(&folder.join("data")).unwrap();
        assert_eq!(source.scenes(), ["a", "b"]);
        assert!(source.project().unwrap().autosave);
    }
    assert_eq!(done.folder.is_some(), Target::host() == Target::Linux);
}

#[test]
fn exports_the_sounds() {
    let case = case("sonidos");
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/sonido");
    for folder in ["", "assets", "tools"] {
        fs::create_dir_all(case.game.join(folder)).unwrap();
        for entry in fs::read_dir(example.join(folder)).unwrap().flatten() {
            if entry.path().is_file() {
                let to = case.game.join(folder).join(entry.file_name());
                fs::copy(entry.path(), to).unwrap();
            }
        }
    }
    let done = export(&case.request(Target::Linux)).unwrap();
    let files = zip_files(&done.zip);
    let mut sounds: Vec<_> = files
        .iter()
        .filter_map(|f| {
            f.0.split_once("/data/assets/")
                .map(|(_, file)| (file, &f.2))
        })
        .collect();
    sounds.sort();
    let names: Vec<_> = sounds.iter().map(|s| s.0).collect();
    let all = [
        "caida.wav",
        "dia.wav",
        "ganar.wav",
        "golpe.wav",
        "moneda.wav",
        "salto.wav",
    ];
    assert_eq!(names, all);
    for (file, bytes) in sounds {
        assert!(*bytes == fs::read(example.join("assets").join(file)).unwrap());
    }
    assert!(!files.iter().any(|f| f.0.contains("tools")));

    case.put("nivel2.dsl", "scene nivel2 mode=2d music=tema.ogg\n");
    let mut again = case.request(Target::Linux);
    again.replace = true;
    let error = export(&again).unwrap_err();
    assert!(
        matches!(&error, ExportError::MissingFile { file, used_in }
            if file == "tema.ogg" && used_in == "nivel2.dsl"),
        "{error:?}"
    );
}

#[test]
fn macos_app_is_signed_with_the_game_inside() {
    let case = full_game("mac");
    let done = export(&case.request(Target::Macos)).unwrap();
    let files = zip_files(&done.zip);
    let get = |end: &str| &files.iter().find(|f| f.0.ends_with(end)).expect(end).2;
    let program = files.iter().find(|f| f.0.ends_with("MacOS/motor-player"));
    assert_eq!(program.unwrap().1, 0o755);
    let list = String::from_utf8_lossy(get("_CodeSignature/CodeResources"));
    assert!(list.contains("<key>Resources/data/assets/heroe.png</key>"));
    assert!(list.contains("<key>Resources/icon.icns</key>"));
    use sha2::{Digest, Sha256};
    for signed in ["Contents/Info.plist", "_CodeSignature/CodeResources"] {
        let hash = Sha256::digest(get(signed));
        let found = program.unwrap().2.windows(32).filter(|w| *w == &hash[..]);
        assert_eq!(found.count(), 2, "{signed}, once per architecture");
    }
}

#[test]
fn without_a_project_only_the_scenes_of_the_game_go() {
    let case = case("suelta");
    case.put("uno.dsl", "scene u mode=2d\non start -> goto(dos)\n")
        .put("dos.dsl", "scene d mode=2d\n")
        .put("otro juego.dsl", "scene o\n")
        .put("rota.dsl", "esto no es una escena\n");
    let mut request = case.request(Target::Linux);
    request.game = case.game.join("uno.dsl");
    request.title = None;
    let done = export(&request).unwrap();
    let names: Vec<_> = zip_files(&done.zip).into_iter().map(|f| f.0).collect();
    assert!(names.contains(&"uno/data/dos.dsl".to_string()), "{names:?}");
    assert_eq!(names.iter().filter(|n| n.ends_with(".dsl")).count(), 2);
}

#[test]
fn says_what_is_wrong_and_leaves_nothing() {
    use ExportError::*;
    let fails = |name: &str, change: &dyn Fn(&Case)| {
        let case = full_game(name);
        change(&case);
        let error = export(&case.request(Target::Linux)).unwrap_err();
        let left = fs::read_dir(&case.out).map_or(0, |dir| dir.count());
        assert_eq!(left, 0, "{error}");
        assert!(!case.game.join("exportar.orbit").exists());
        error
    };
    let error = fails("falta", &|c| {
        fs::remove_file(c.game.join("assets/on.png")).unwrap()
    });
    assert_eq!(
        error,
        MissingFile {
            file: "on.png".into(),
            used_in: "a.dsl".into()
        }
    );
    let error = fails("caja", &|c| {
        let assets = c.game.join("assets");
        fs::rename(assets.join("heroe.png"), assets.join("Heroe.png")).unwrap();
    });
    assert!(matches!(error, OtherCase { found, .. } if found == "Heroe.png"));
    let error = fails("sin-assets", &|c| {
        fs::remove_dir_all(c.game.join("assets")).unwrap();
    });
    assert!(matches!(error, MissingFile { .. }), "{error}");
    // Windows itself can't create this one.
    if cfg!(unix) {
        let error = fails("reservado", &|c| {
            c.put("aux.dsl", "scene aux\n");
        });
        assert_eq!(error, BadFileName("aux.dsl".into()));
    }
    let error = fails("carpetas", &|c| {
        for folder in ["arte", "Arte"] {
            let _ = fs::create_dir(c.game.join("assets").join(folder));
        }
        // On Windows and macOS both are the same folder: nothing to tell apart.
        c.png("assets/arte/a.png").png("assets/Arte/b.png");
        c.put("b.dsl", "scene b mode=2d\ne x @rect(1,1) at(0,0) img(arte/a.png)\ne y @rect(1,1) at(0,0) img(Arte/b.png)\n");
    });
    assert!(matches!(error, SameName(..) | OtherCase { .. }), "{error}");
    let error = fails("rota", &|c| {
        c.put("b.dsl", "scene b\nnada\n");
    });
    assert!(matches!(error, BrokenScene { scene, .. } if scene == "b"));
    let error = fails("goto", &|c| {
        c.put("b.dsl", "scene b\non start -> goto(A)\n");
    });
    assert!(matches!(error, MissingScene { to, .. } if to == "A"));
    let error = fails("nombre", &|c| {
        c.put("nivel 1.dsl", "scene n\n");
    });
    assert_eq!(error, BadSceneName("nivel 1.dsl".into()));
    let error = fails("inicio", &|c| {
        c.put("proyecto.orbit", "game J start=z\n");
    });
    assert_eq!(error, NoStart("z".into()));
    let error = fails("sin-player", &|c| {
        fs::remove_dir_all(c.players.join("linux")).unwrap();
    });
    assert_eq!(error, NoPlayer(Target::Linux));
}

#[test]
fn never_replaces_without_asking_nor_what_is_not_an_export() {
    let case = full_game("reemplazo");
    let mut request = case.request(Target::Linux);
    let first = export(&request).unwrap();
    let info = fs::read_to_string(case.game.join("exportar.orbit")).unwrap();
    assert!(info.starts_with("title Mi juego: ¡ya!\nid "), "{info}");

    let before = fs::read(&first.zip).unwrap();
    assert!(matches!(export(&request), Err(ExportError::Exists(_))));
    assert_eq!(fs::read(&first.zip).unwrap(), before);

    request.replace = true;
    request.title = None;
    case.put("b.dsl", "scene b mode=3d\n");
    let second = export(&request).unwrap();
    assert_eq!(second, first, "the name is remembered");
    assert_ne!(fs::read(&second.zip).unwrap(), before);
    let kept = fs::read_to_string(case.game.join("exportar.orbit")).unwrap();
    assert_eq!(kept, info, "the id does not change between versions");
    // What an export that failed had to keep is not touched by the next one.
    let kept = format!(".orbit-export-{}-0", std::process::id());
    fs::create_dir(case.out.join(&kept)).unwrap();
    fs::write(case.out.join(&kept).join("old0"), "").unwrap();
    export(&request).unwrap();
    assert!(case.out.join(&kept).join("old0").exists());
    fs::remove_dir_all(case.out.join(&kept)).unwrap();
    let left = fs::read_dir(&case.out).unwrap().count();
    assert_eq!(left, 1 + usize::from(first.folder.is_some()));

    fs::write(&first.zip, "PK my own file").unwrap();
    assert!(matches!(export(&request), Err(ExportError::NotOurs(_))));
    assert_eq!(fs::read(&first.zip).unwrap(), b"PK my own file");
}

#[test]
fn the_icon_has_to_be_a_png_and_is_remembered() {
    let case = full_game("icono");
    let mut request = case.request(Target::Linux);
    let icon = case.game.join("mío.png");
    fs::write(&icon, "GIF89a").unwrap();
    request.icon = Some(icon.clone());
    assert_eq!(export(&request), Err(ExportError::BadIcon(icon.clone())));
    case.png("mío.png");
    export(&request).unwrap();
    let (_, remembered) = suggested(&request.game);
    let square = image::open(remembered.unwrap()).unwrap();
    assert_eq!((square.width(), square.height()), (512, 512));
}

#[test]
fn a_game_file_that_is_not_there_is_said() {
    let case = full_game("errata");
    let mut request = case.request(Target::Linux);
    request.game = case.game.join("errata.dsl");
    let error = export(&request).unwrap_err();
    assert!(matches!(error, ExportError::CannotRead { .. }), "{error}");
}

#[cfg(unix)]
#[test]
fn links_never_take_out_what_is_outside_the_game() {
    use std::os::unix::fs::symlink;
    let case = full_game("enlaces");
    let private = case.game.with_file_name("privado");
    fs::create_dir_all(&private).unwrap();
    fs::write(private.join("clave.png"), "clave privada").unwrap();
    fs::write(private.join("b.dsl"), "scene b mode=2d\n").unwrap();
    let outside = |file: &str| {
        let error = export(&case.request(Target::Linux)).unwrap_err();
        assert_eq!(error, ExportError::Outside(file.into()));
    };

    let (scene, asset) = (case.game.join("b.dsl"), case.game.join("assets/on.png"));
    fs::remove_file(&scene).unwrap();
    symlink(private.join("b.dsl"), &scene).unwrap();
    outside("b.dsl");
    fs::remove_file(&scene).unwrap();
    case.put(
        "b.dsl",
        "scene b mode=2d\ne x @rect(1,1) at(0,0) img(d/clave.png)\n",
    );
    symlink(&private, case.game.join("assets/d")).unwrap();
    outside("d/clave.png");
    case.put("b.dsl", "scene b mode=2d\n");
    fs::remove_file(&asset).unwrap();
    symlink(private.join("clave.png"), &asset).unwrap();
    outside("on.png");

    fs::remove_file(&asset).unwrap();
    symlink(case.game.join("claves.txt"), &asset).unwrap();
    outside("on.png");

    // A link to another image of the game is fine.
    fs::remove_file(&asset).unwrap();
    symlink(case.game.join("assets/heroe.png"), &asset).unwrap();
    // Remembering the name never writes through a link.
    symlink(private.join("nuevo"), case.game.join("exportar.orbit")).unwrap();
    let done = export(&case.request(Target::Linux)).unwrap();
    assert!(!done.remembered);
    assert!(!private.join("nuevo").exists());

    let picture = DynamicImage::new_rgba8(4, 2);
    fs::write(private.join("foto.png"), png_bytes(&picture)).unwrap();
    symlink(private.join("foto.png"), case.game.join("exportar.png")).unwrap();
    fs::remove_file(case.game.join("exportar.orbit")).unwrap();
    outside("exportar.png");
}

#[cfg(unix)]
#[test]
fn a_folder_without_permission_is_said() {
    use std::os::unix::fs::PermissionsExt;
    let case = full_game("permiso");
    fs::create_dir_all(&case.out).unwrap();
    fs::set_permissions(&case.out, fs::Permissions::from_mode(0o555)).unwrap();
    if fs::write(case.out.join("x"), "").is_ok() {
        return; // root can write anywhere
    }
    let error = export(&case.request(Target::Linux)).unwrap_err();
    assert!(matches!(error, ExportError::CannotWrite { .. }), "{error}");
}

#[test]
fn project_checks_look_at_buttons() {
    let case = case("ui-botones");
    case.put(
        "menu.dsl",
        "scene menu mode=2d\n\
         ui aviso text(Mira img(x.png) y -> sound(falso.wav))\n\
         ui jugar button(Jugar) -> goto(nivel)\n",
    )
    .put("nivel.dsl", "scene nivel mode=2d\n");

    let mut request = case.request(Target::Linux);
    request.game = case.game.join("menu.dsl");
    request.title = None;
    let done = export(&request).unwrap();
    let names: Vec<_> = zip_files(&done.zip).into_iter().map(|f| f.0).collect();
    assert!(
        names.contains(&"menu/data/menu.dsl".to_string()),
        "{names:?}"
    );
    assert!(
        names.contains(&"menu/data/nivel.dsl".to_string()),
        "{names:?}"
    );

    // If the scene a button goes to is missing, export fails with MissingScene.
    fs::remove_file(case.game.join("nivel.dsl")).unwrap();
    request.replace = true;
    let error = export(&request).unwrap_err();
    assert_eq!(
        error,
        ExportError::MissingScene {
            from: "menu".into(),
            to: "nivel".into(),
        }
    );
}
