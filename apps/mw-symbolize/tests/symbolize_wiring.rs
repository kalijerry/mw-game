//! `mw-symbolize` 命令行参数解析、错误拒收、退出码与边界集成测试。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

const USAGE_PREFIX: &str = "用法：mw-symbolize";
const FRAME_ASM_BAD_INDEX: &str = "--frame-asm 需要从 0 起算的帧号";
const FRAME_ASM_CONFLICT: &str = "--frame-asm 只与 --binary、--symbols 或 --text 一起使用";
const FRAME_ASM_NO_BINARY: &str = "--frame-asm 要用 --binary 给出生成报告时的程序文件";
const DISASM_NO_BINARY: &str = "反汇编要用 --binary 给出采样时跑的那个程序文件";
const NO_ADDRESS_SECTION: &str = "这份报告没有地址节";
const READ_ERROR_PREFIX: &str = "读不了报告：";

static TEMP_SEQ: AtomicUsize = AtomicUsize::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> Self {
        let id = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "mw-symbolize-wiring-{}-{}-{}",
            std::process::id(),
            label,
            id
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("创建临时目录失败");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn write(&self, name: &str, content: &str) -> PathBuf {
        let file = self.path.join(name);
        fs::write(&file, content).expect("写入测试文件失败");
        file
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn run_cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mw-symbolize"))
        .args(args)
        .output()
        .expect("执行 mw-symbolize 失败")
}

fn stderr_text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn minimal_crash_report() -> &'static str {
    "panic: boom\n\
     --- Stack Addresses ---\n\
     module 0 deadbeef demo.bin\n\
     frame 0 0x1234\n"
}

fn minimal_profile_with_missing_module() -> &'static str {
    "mwprof/1\n\
     build test\n\
     os linux\n\
     hz 100\n\
     duration_ms 1000\n\
     thread main\n\
     module deadbeef demo.bin\n\
     stack 0 5 0:1234\n"
}

#[test]
fn no_args_and_extra_positional_args_print_usage() {
    for args in [vec![], vec!["a.txt", "b.txt"]] {
        let out = run_cli(&args);
        assert_eq!(out.status.code(), Some(1));
        assert!(
            stderr_text(&out).contains(USAGE_PREFIX),
            "unexpected stderr for {args:?}: {}",
            stderr_text(&out)
        );
    }
}

#[test]
fn flags_requiring_values_reject_missing_argument() {
    for flag in [
        "--symbols",
        "--source",
        "--disasm",
        "--frame-asm",
        "--binary",
        "--module",
    ] {
        let out = run_cli(&[flag]);
        assert_eq!(out.status.code(), Some(1), "flag={flag}");
        assert!(
            stderr_text(&out).contains(USAGE_PREFIX),
            "flag={flag}, stderr={}",
            stderr_text(&out)
        );
    }
}

#[test]
fn frame_asm_rejects_invalid_index_and_conflicting_flags() {
    for bad in ["abc", "-1"] {
        let out = run_cli(&["--frame-asm", bad, "report.txt"]);
        assert_eq!(out.status.code(), Some(1), "bad={bad}");
        assert!(
            stderr_text(&out).contains(FRAME_ASM_BAD_INDEX),
            "bad={bad}, stderr={}",
            stderr_text(&out)
        );
    }

    let conflicts: &[&[&str]] = &[
        &["--frame-asm", "0", "--module", "demo.bin", "0x10"],
        &["--frame-asm", "0", "--disasm", "main", "p.mwprof"],
        &["--frame-asm", "0", "--source", ".", "r.txt"],
        &["--frame-asm", "0", "--all", "r.txt"],
    ];
    for args in conflicts {
        let out = run_cli(args);
        assert_eq!(out.status.code(), Some(1), "args={args:?}");
        assert!(
            stderr_text(&out).contains(FRAME_ASM_CONFLICT),
            "args={args:?}, stderr={}",
            stderr_text(&out)
        );
    }
}

#[test]
fn module_mode_rejects_invalid_hex_and_missing_symbols() {
    let dir = TempDir::new("module");
    let sym = dir.path().to_str().unwrap();

    let bad_hex = run_cli(&["--symbols", sym, "--module", "demo.bin", "not-hex"]);
    assert_eq!(bad_hex.status.code(), Some(1));
    assert!(stderr_text(&bad_hex).contains(USAGE_PREFIX));

    let missing_sym = run_cli(&["--symbols", sym, "--module", "demo.bin", "0x10", "20"]);
    assert_eq!(missing_sym.status.code(), Some(1));
    assert!(!stderr_text(&missing_sym).trim().is_empty());
}

#[test]
fn missing_report_and_text_flag_surface_read_error() {
    let dir = TempDir::new("missing");
    let sym = dir.path().to_str().unwrap();
    let missing = dir.path().join("nope.txt");
    let missing_str = missing.to_str().unwrap();

    for args in [
        vec!["--symbols", sym, missing_str],
        vec!["--symbols", sym, "--text", missing_str],
    ] {
        let out = run_cli(&args);
        assert_eq!(out.status.code(), Some(1), "args={args:?}");
        assert!(
            stderr_text(&out).contains(READ_ERROR_PREFIX),
            "args={args:?}, stderr={}",
            stderr_text(&out)
        );
    }
}

#[test]
fn legacy_report_without_address_section_fails_with_code_one() {
    let dir = TempDir::new("legacy");
    let sym = dir.path().to_str().unwrap();
    let report = dir.write("legacy.txt", "plain legacy crash log\n");
    let report_str = report.to_str().unwrap();

    let out = run_cli(&["--symbols", sym, report_str]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr_text(&out).contains(NO_ADDRESS_SECTION));

    // 省略 --symbols 时默认回退到可执行文件所在目录，应继续到达报告检查。
    let fallback = run_cli(&[report_str]);
    assert_eq!(fallback.status.code(), Some(1));
    assert!(stderr_text(&fallback).contains(NO_ADDRESS_SECTION));
}

#[test]
fn frame_asm_and_profile_disasm_require_binary_flag() {
    let dir = TempDir::new("binary-required");
    let sym = dir.path().to_str().unwrap();
    let report = dir.write("crash.txt", minimal_crash_report());
    let profile = dir.write("sample.mwprof", minimal_profile_with_missing_module());

    let out_frame = run_cli(&[
        "--symbols",
        sym,
        "--frame-asm",
        "0",
        report.to_str().unwrap(),
    ]);
    assert_eq!(out_frame.status.code(), Some(1));
    assert!(stderr_text(&out_frame).contains(FRAME_ASM_NO_BINARY));

    let out_disasm = run_cli(&[
        "--symbols",
        sym,
        "--disasm",
        "main",
        profile.to_str().unwrap(),
    ]);
    assert_eq!(out_disasm.status.code(), Some(1));
    assert!(stderr_text(&out_disasm).contains(DISASM_NO_BINARY));
}

#[test]
fn empty_profile_exits_with_code_zero() {
    let dir = TempDir::new("empty-profile");
    let sym = dir.path().to_str().unwrap();
    let profile = dir.write(
        "empty.mwprof",
        "mwprof/1\nbuild test\nos linux\nhz 100\nduration_ms 10\n",
    );

    let out = run_cli(&["--symbols", sym, profile.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(0), "stderr={}", stderr_text(&out));
    assert!(!out.stdout.is_empty());
}

#[test]
fn missing_symbols_return_exit_code_two_for_crash_and_profile() {
    let dir = TempDir::new("exit-two");
    let sym = dir.path().to_str().unwrap();
    let report = dir.write("crash.txt", minimal_crash_report());
    let profile = dir.write("sample.mwprof", minimal_profile_with_missing_module());

    let out_report = run_cli(&["--symbols", sym, report.to_str().unwrap()]);
    assert_eq!(out_report.status.code(), Some(2));
    assert!(!out_report.stdout.is_empty());

    let out_all = run_cli(&["--symbols", sym, "--all", report.to_str().unwrap()]);
    assert_eq!(out_all.status.code(), Some(2));
    assert!(!stderr_text(&out_all).trim().is_empty());

    let out_profile = run_cli(&["--symbols", sym, profile.to_str().unwrap()]);
    assert_eq!(out_profile.status.code(), Some(2));
    assert!(!out_profile.stdout.is_empty());
}
