fn main() {
    println!("cargo::rerun-if-env-changed=MV_ANDROID_SDL3_LIB_DIR");
    println!("cargo::rerun-if-changed=build.rs");
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os == "android" {
        if let Ok(dir) = std::env::var("MV_ANDROID_SDL3_LIB_DIR") {
            println!("cargo::rustc-link-search=native={dir}");
        }
        println!("cargo::rustc-link-lib=dylib=SDL3");
    }
}
