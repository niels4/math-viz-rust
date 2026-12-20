use std::path::PathBuf;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=../../web/bridge.js");
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os == "emscripten" {
        let manifest_dir =
            PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".to_owned()));
        let bridge = manifest_dir.join("../../web/bridge.js");
        println!(
            "cargo::rustc-link-arg-bins=--js-library={}",
            bridge.display()
        );
        println!("cargo::rustc-link-arg-bins=-fwasm-exceptions");
        println!("cargo::rustc-link-arg-bins=-sALLOW_MEMORY_GROWTH=1");
        println!("cargo::rustc-link-arg-bins=-sMIN_WEBGL_VERSION=2");
        println!("cargo::rustc-link-arg-bins=-sMAX_WEBGL_VERSION=2");
        println!(
            "cargo::rustc-link-arg-bins=-sEXPORTED_FUNCTIONS=_main,_malloc,_free,_mv_on_hash_change,_mv_on_color_scheme,_mv_on_reduced_motion"
        );
        println!(
            "cargo::rustc-link-arg-bins=-sEXPORTED_RUNTIME_METHODS=UTF8ToString,stringToUTF8,lengthBytesUTF8"
        );
    } else if target_os == "android" {
        println!("cargo::rustc-link-arg-cdylib=-Wl,-z,max-page-size=16384");
    }
}
