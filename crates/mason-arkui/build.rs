fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("ohos") {
        return;
    }
    for lib in [
        "ace_ndk.z",
        "native_drawing",
        "native_display_manager",
        "image_source",
        "pixelmap",
        "hilog_ndk.z",
        "udmf",
    ] {
        println!("cargo:rustc-link-lib=dylib={lib}");
    }
}
