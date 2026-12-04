// Windows: embed the ASCII Glow icon and version details in the .exe/.scr.
// The version details (product name, version) are what Windows shows under
// Properties, and code signing checks them. Other targets: nothing.
fn main() {
    println!("cargo:rerun-if-changed=assets/icon/asciiglow.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap().replace('\\', "/");
    let version = std::env::var("CARGO_PKG_VERSION").unwrap();
    let nums: Vec<u32> = version
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|p| p.parse().ok())
        .chain(std::iter::repeat(0))
        .take(4)
        .collect();
    let bin = format!("{},{},{},{}", nums[0], nums[1], nums[2], nums[3]);
    let rc = format!(
        r#"1 ICON "{dir}/assets/icon/asciiglow.ico"

1 VERSIONINFO
FILEVERSION {bin}
PRODUCTVERSION {bin}
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "Nibdi"
      VALUE "FileDescription", "ASCII Glow screensaver"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "asciiglow"
      VALUE "LegalCopyright", "Copyright (c) 2026 Nibdi. MIT License."
      VALUE "OriginalFilename", "asciiglow.exe"
      VALUE "ProductName", "ASCII Glow"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    );
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("asciiglow.rc");
    std::fs::write(&out, rc).expect("write the Windows resource file");
    embed_resource::compile(&out, embed_resource::NONE)
        .manifest_optional()
        .expect("embed the Windows icon and version details");
}
