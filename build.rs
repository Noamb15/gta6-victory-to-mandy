//! Puts the app's icon and Windows file details (name, version, author) into its .exe.

use std::path::Path;

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let version = env!("CARGO_PKG_VERSION");
    let nums: Vec<u16> = version.split('.').map(|n| n.parse().unwrap_or(0)).collect();
    let (a, b, c) = (nums.first().copied().unwrap_or(0), nums.get(1).copied().unwrap_or(0), nums.get(2).copied().unwrap_or(0));
    let root = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let out = std::env::var("OUT_DIR").unwrap();
    for (bin, icon, desc) in [
        ("Victory-to-Mandy", "app.ico", "Victory to Mandy - GTA VI saves, both ways"),
    ] {
        let icon_path = Path::new(&root).join("assets").join(icon);
        println!("cargo:rerun-if-changed={}", icon_path.display());
        let rc = format!(
            r#"1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {a},{b},{c},0
PRODUCTVERSION {a},{b},{c},0
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "CompanyName", "Noamb15"
      VALUE "FileDescription", "{desc}"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "{bin}"
      VALUE "LegalCopyright", "MIT License - made by Noamb15"
      VALUE "OriginalFilename", "{bin}.exe"
      VALUE "ProductName", "Victory to Mandy"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#,
            icon = icon_path.display().to_string().replace('\\', "\\\\"),
        );
        let rc_path = Path::new(&out).join(format!("{}.rc", bin));
        std::fs::write(&rc_path, rc).unwrap();
        embed_resource::compile_for(&rc_path, [bin], embed_resource::NONE).manifest_required().unwrap();
    }
    println!("cargo:rerun-if-changed=build.rs");
}
