fn main() {
    println!("cargo:rerun-if-changed=native");
    println!("cargo:rerun-if-env-changed=SDL3_DIR");
    let target = std::env::var("CARGO_CFG_TARGET_OS").unwrap();
    if target == "linux" {
        return;
    }
    if let Ok(dir) = std::env::var("SDL3_DIR") {
        let kind = if target == "macos" {
            "framework"
        } else {
            "native"
        };
        println!("cargo:rustc-link-search={kind}={dir}");
    }
    match target.as_str() {
        "macos" => {
            cc::Build::new()
                .file("native/macos.m")
                .flag("-fobjc-arc")
                .compile("shell");
            println!("cargo:rustc-link-lib=framework=AppKit");
            println!("cargo:rustc-link-lib=framework=Foundation");
            println!("cargo:rustc-link-lib=objc");
            println!("cargo:rustc-link-arg=-Wl,-rpath,@executable_path/../Frameworks");
        }
        "windows" => {
            cc::Build::new().file("native/windows.c").compile("shell");
            for library in ["user32", "shell32"] {
                println!("cargo:rustc-link-lib={library}");
            }
        }
        _ => panic!("Unsupported desktop"),
    }
}
