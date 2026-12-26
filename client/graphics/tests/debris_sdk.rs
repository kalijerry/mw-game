//! 开发机显式提供 SDK 后，用发布的头文件检查原生接口。普通构建无需 SDK。
#![cfg(target_os = "linux")]

#[test]
fn native_adapter_matches_preview_headers_if_installed() {
    use std::{env, path::PathBuf, process::Command};

    let Some(root) = env::var_os("MW_DEBRIS_SDK") else {
        eprintln!("未指定 MW_DEBRIS_SDK，跳过可选原生接口检查");
        return;
    };
    let adapter = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("native/debris");
    let status = Command::new(env::var_os("CXX").unwrap_or_else(|| "c++".into()))
        .args([
            "-std=c++17",
            "-fsyntax-only",
            "-DNDEBUG",
            "-DPX_SUPPORT_VULKAN_PHYSX=1",
            "-DDISABLE_CUDA_PHYSX",
            "-I",
        ])
        .arg(PathBuf::from(root).join("include"))
        .arg(adapter.join("debris.cpp"))
        .arg(adapter.join("smoke.cpp"))
        .status()
        .expect("需要本机 C++ 编译器");
    assert!(status.success(), "请核对 SDK 版本与接口");
}
