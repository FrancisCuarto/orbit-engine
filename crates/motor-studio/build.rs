//! Gives the Windows executable its icon and version details.

fn main() {
    let icon = "../../packaging/assets/orbit-engine.ico";
    println!("cargo:rerun-if-changed={icon}");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon(icon)
            .set("ProductName", "Orbit Engine Studio")
            .set("FileDescription", "Orbit Engine Studio")
            .set("CompanyName", "IV Orbit")
            .compile()
            .expect("embed the Windows icon");
    }
}
