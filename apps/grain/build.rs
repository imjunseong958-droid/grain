//! On Windows, gives grain.exe GRAIN's icon (assets/icon/grain.rc).

fn main() {
    println!("cargo:rerun-if-changed=assets/icon/grain.rc");
    println!("cargo:rerun-if-changed=assets/icon/industrial-kerf.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("assets/icon/grain.rc", embed_resource::NONE)
            .manifest_optional()
            .expect("the icon resource compiles");
    }
}
