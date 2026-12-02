//! Embeds the GTA Studio icon (`src-tauri/icons/icon.ico`) in `gta-studio-mcp.exe` on Windows.

fn main() {
    let icon = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/icons/icon.ico");
    println!("cargo:rerun-if-changed={}", icon.display());
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") || !icon.is_file() {
        return;
    }
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let rc = out.join("gta-studio-mcp.rc");
    let path = icon.canonicalize().unwrap_or(icon).display().to_string();
    let path = path.trim_start_matches(r"\\?\").replace('\\', "\\\\");
    std::fs::write(&rc, format!("1 ICON \"{path}\"\n")).expect("write .rc");
    embed_resource::compile(&rc, embed_resource::NONE)
        .manifest_optional()
        .expect("embed icon");
}
