// Windows: embed the ASCII Glow icon in the .exe/.scr. Other targets: nothing.
fn main() {
    println!("cargo:rerun-if-changed=assets/icon/asciiglow.rc");
    println!("cargo:rerun-if-changed=assets/icon/asciiglow.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("assets/icon/asciiglow.rc", embed_resource::NONE)
            .manifest_optional()
            .expect("embed the Windows icon");
    }
}
