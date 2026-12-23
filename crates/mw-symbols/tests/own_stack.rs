//! 抓自己的栈、用自己这个测试程序当符号，应当还原到本文件里的行。
//!
//! Windows 上符号在旁边的 PDB 里，macOS 上在 `.dSYM` 里，由发版脚本的自检覆盖。
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use mw_symbols::{symbolize, Error, SymbolDir, Symbols};

#[inline(never)]
fn marker() -> (mw_stack::Capture, u32) {
    (mw_stack::capture(), line!())
}

#[test]
fn resolves_to_this_file_and_line() {
    let (capture, line) = marker();
    let exe = std::env::current_exe().unwrap();
    let dir = std::env::temp_dir().join(format!("mw-symbols-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(&exe, dir.join(exe.file_name().unwrap())).unwrap();
    let report = format!("x\n{}", capture.section());
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let stack = symbolize(&report, &SymbolDir::new(&dir), Some(source)).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let problems = stack.problems.clone();
    let text = stack.text();
    assert!(text.starts_with("mw-diag/1 build="), "{text}");
    let full = stack.all_frames();
    assert!(full.contains("(mw_stack::capture(), line!())"), "{full}");
    let stack = full;
    assert!(stack.contains("own_stack::marker"), "{stack}");
    assert!(
        stack.contains(&format!("own_stack.rs line={line} ")),
        "{stack}"
    );
    // 系统库没有放进目录，只应报缺符号。
    assert!(problems.iter().all(|p| p.contains("没有")), "{problems:?}");
}

#[test]
fn rejects_symbols_from_another_build() {
    let exe = std::env::current_exe().unwrap();
    let other = "elf:0000";
    assert!(matches!(
        Symbols::open(&exe, Some(other)),
        Err(Error::Mismatch { .. })
    ));
}
