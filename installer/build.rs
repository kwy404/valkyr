//! Embeds the application icon into the Windows executable.

fn main() {
    println!("cargo:rerun-if-changed=valkyr-installer.rc");
    println!("cargo:rerun-if-changed=../packaging/icons/valkyr.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("valkyr-installer.rc", embed_resource::NONE)
            .manifest_optional()
            .expect("compile the Windows icon resource");
    }
}
