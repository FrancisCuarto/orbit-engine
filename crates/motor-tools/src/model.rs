//! `make_model`: the AI writes Sculta-Pipe code and Sculta turns it into `assets/<name>.glb`.
//!
//! Sculta is GPL-3.0, so Orbit Engine never links it: it runs as a separate program that is
//! found next to the running executable, at `ORBIT_ENGINE_SCULTA`, or on `PATH`.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use motor_core::assets::glb_info;
use serde_json::Value;

/// Longest a Sculta run may take before it is stopped.
const SCULTA_TIMEOUT: Duration = Duration::from_secs(60);
/// Longest piece of Sculta's own output passed back to the AI.
const MAX_REPORT: usize = 3000;

/// What `make_model` produced.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelMade {
    pub text: String,
    /// Sculta's studio render of the model, when it made one.
    pub preview_png: Option<Vec<u8>>,
}

/// The Sculta executable: `ORBIT_ENGINE_SCULTA`, then next to the running program (how
/// Studio ships it), then `PATH`.
pub fn find_sculta() -> Option<PathBuf> {
    let exe = format!("sculta{}", std::env::consts::EXE_SUFFIX);
    if let Some(p) = std::env::var_os("ORBIT_ENGINE_SCULTA").map(PathBuf::from) {
        if p.is_file() {
            return Some(p);
        }
    }
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(Path::to_path_buf))
    {
        let p = dir.join(&exe);
        if p.is_file() {
            return Some(p);
        }
    }
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|dir| dir.join(&exe))
        .find(|p| p.is_file())
}

/// Runs the `make_model` tool: `{name, code?, preview?}`. Without `code` it returns Sculta's language
/// reference. With it, Sculta builds the model and it is saved as `<assets_dir>/<name>.glb`.
pub fn make_model(
    assets_dir: &Path,
    args: &Value,
    sculta: Option<&Path>,
) -> Result<ModelMade, String> {
    let name = args
        .get("name")
        .and_then(Value::as_str)
        .ok_or("missing 'name' (e.g. \"casa\": the model is saved as assets/casa.glb)")?;
    validate_name(name)?;
    let target = assets_dir.join(format!("{name}.glb"));
    if target.exists() {
        let made_by_sculta = std::fs::read(&target)
            .ok()
            .and_then(|b| glb_info(&b))
            .is_some_and(|i| i.generator.starts_with("sculta"));
        if !made_by_sculta {
            return Err(format!(
                "assets/{name}.glb already exists and was not made by Sculta (the person added \
                 it): choose another name"
            ));
        }
    }
    let Some(sculta) = sculta else {
        return Err(
            "Sculta is not installed, so models can't be made here. Build the object \
                    from shapes instead (several entities with @box/@sphere and col(...)), or \
                    ask the person to add a .glb model to the assets/ folder."
                .to_string(),
        );
    };

    let Some(code) = args.get("code").and_then(Value::as_str) else {
        let (ok, out) = run(sculta, &["spec"], None)?;
        return if ok {
            Ok(ModelMade {
                text: format!(
                    "Sculta-Pipe reference (call make_model again with 'code'):\n{}",
                    clip(&out)
                ),
                preview_png: None,
            })
        } else {
            Err(format!("Sculta failed: {}", clip(&out)))
        };
    };

    static RUNS: AtomicU64 = AtomicU64::new(0);
    let work = std::env::temp_dir().join(format!(
        "orbit-sculta-{}-{}-{}",
        std::process::id(),
        nanos(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&work).map_err(|e| format!("could not prepare Sculta: {e}"))?;
    let preview = args
        .get("preview")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let result = build(sculta, &work, code, preview, assets_dir, name, &target);
    let _ = std::fs::remove_dir_all(&work);
    result
}

fn build(
    sculta: &Path,
    work: &Path,
    code: &str,
    preview: bool,
    assets_dir: &Path,
    name: &str,
    target: &Path,
) -> Result<ModelMade, String> {
    let glb = work.join("model.glb");
    let png = work.join("preview.png");
    let mut cmd: Vec<&std::ffi::OsStr> = vec![
        "eval".as_ref(),
        "--strict".as_ref(),
        "--scene".as_ref(),
        "--out".as_ref(),
        glb.as_os_str(),
    ];
    if preview {
        cmd.extend(["--render".as_ref(), png.as_os_str()]);
    }
    let (ok, report) = run(sculta, &cmd, Some(code))?;
    let bytes = std::fs::read(&glb).ok().filter(|_| ok);
    let Some(info) = bytes.as_deref().and_then(glb_info) else {
        return Err(format!(
            "Sculta could not build the model (nothing was saved):\n{}",
            clip(&report)
        ));
    };
    std::fs::create_dir_all(assets_dir)
        .and_then(|_| std::fs::write(target, bytes.as_deref().unwrap_or_default()))
        .map_err(|e| format!("could not save assets/{name}.glb: {e}"))?;
    let [x, y, z] = info.size.map(|v| (v * 100.0).round() / 100.0);
    Ok(ModelMade {
        text: format!(
            "saved assets/{name}.glb ({} meshes, size {x}x{y}x{z} as width x height x depth; \
             glTF is Y-up). Show it with mdl({name}.glb), e.g. `p <id> mdl({name}.glb)`, and \
             give the entity a shape with the same proportions.{}",
            info.meshes,
            part_sizes(&report)
        ),
        preview_png: preview.then(|| std::fs::read(&png).ok()).flatten(),
    })
}

/// Sculta's per-part sizes in one short line (Z-up, as written in the code), e.g.
/// `\nparts: base 2x1x1, techo 2.2x1.2x0.5`. Empty when the report has none.
fn part_sizes(report: &str) -> String {
    const MAX_PARTS: usize = 12;
    let parts: Vec<String> = report
        .lines()
        .filter_map(|line| {
            let (name, rest) = line.strip_prefix("- ")?.split_once(':')?;
            let size = rest.split("size=[").nth(1)?.split(']').next()?;
            let dims: Vec<String> = size
                .split(',')
                .map(|v| {
                    let v: f32 = v.trim().parse().unwrap_or(0.0);
                    format!("{}", (v * 100.0).round() / 100.0)
                })
                .collect();
            Some(format!("{name} {}", dims.join("x")))
        })
        .collect();
    if parts.is_empty() {
        return String::new();
    }
    let more = parts.len().saturating_sub(MAX_PARTS);
    let mut line = format!(
        "\nparts: {}",
        parts[..parts.len().min(MAX_PARTS)].join(", ")
    );
    if more > 0 {
        line.push_str(&format!(" (+{more} more)"));
    }
    line
}

fn validate_name(name: &str) -> Result<(), String> {
    let ok = !name.is_empty()
        && name.len() <= 40
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-');
    if ok {
        Ok(())
    } else {
        Err(format!(
            "invalid model name '{name}': use 1-40 lowercase letters, digits, '_' or '-' \
             (no extension; it becomes assets/<name>.glb)"
        ))
    }
}

/// Runs Sculta with `args`, feeding `stdin`, within [`SCULTA_TIMEOUT`]. Returns whether it
/// succeeded and its combined output.
fn run<S: AsRef<std::ffi::OsStr>>(
    sculta: &Path,
    args: &[S],
    stdin: Option<&str>,
) -> Result<(bool, String), String> {
    let mut child = Command::new(sculta)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("could not start Sculta ({}): {e}", sculta.display()))?;
    if let Some(mut input) = child.stdin.take() {
        // A write error means Sculta exited early; its output explains why.
        let _ = input.write_all(stdin.unwrap_or_default().as_bytes());
    }
    let mut out = child.stdout.take().expect("piped stdout");
    let mut err = child.stderr.take().expect("piped stderr");
    let out_reader = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = out.read_to_string(&mut s);
        s
    });
    let err_reader = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = err.read_to_string(&mut s);
        s
    });
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < SCULTA_TIMEOUT => {
                std::thread::sleep(Duration::from_millis(20))
            }
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "Sculta took longer than {} s and was stopped; simplify the model",
                    SCULTA_TIMEOUT.as_secs()
                ));
            }
            Err(e) => return Err(format!("Sculta failed: {e}")),
        }
    };
    let mut text = out_reader.join().unwrap_or_default();
    let stderr = err_reader.join().unwrap_or_default();
    if !stderr.trim().is_empty() {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(&stderr);
    }
    Ok((status.success(), text))
}

fn clip(text: &str) -> String {
    if text.len() <= MAX_REPORT {
        return text.to_string();
    }
    let mut end = MAX_REPORT;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}\n... (cut)", &text[..end])
}

fn nanos() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos())
}
