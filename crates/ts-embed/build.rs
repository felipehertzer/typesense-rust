//! ONNX Runtime's prebuilt macOS library calls `__isPlatformVersionAtLeast` (its CoreML provider's
//! `@available` checks). That lives in clang's compiler-rt, which rustc does not link (`-nodefaultlibs`),
//! so link `libclang_rt.osx.a` from the toolchain's resource directory.

use std::process::Command;

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    let out = Command::new("xcrun")
        .args(["clang", "--print-resource-dir"])
        .output()
        .expect("xcrun clang --print-resource-dir");
    assert!(out.status.success(), "xcrun clang --print-resource-dir failed");
    let dir = String::from_utf8(out.stdout).expect("utf-8 path");
    println!("cargo:rustc-link-search=native={}/lib/darwin", dir.trim());
    println!("cargo:rustc-link-lib=static=clang_rt.osx");
    println!("cargo:rerun-if-changed=build.rs");
}
