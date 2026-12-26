//! Gives the Windows program its icon and details; exporting a game replaces them.

fn main() {
    let icon = "../../packaging/assets/orbit-engine.ico";
    println!("cargo:rerun-if-changed={icon}");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon(icon)
            .set("ProductName", "Orbit Engine")
            .set("FileDescription", "Orbit Engine")
            .compile()
            .expect("embed the Windows icon");
    }
}
