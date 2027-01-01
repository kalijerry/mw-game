//! `mw-console-server` 二进制的命令行解析、错误拒收、退出码与边界集成测试。
//!
//! 仅验证参数解析与退出行为，不启动端口监听、不访问外网、不写入持久化状态。

use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_mw-console-server");
const USAGE_FLAGS: &str = "--port --bind --account --views --state --demo-map --demo-camera";

fn run_cli(args: &[&str]) -> Output {
    Command::new(BIN)
        .args(args)
        .output()
        .expect("spawn mw-console-server binary")
}

fn assert_rejected(args: &[&str], expected_substrings: &[&str]) {
    let out = run_cli(args);
    assert_eq!(
        out.status.code(),
        Some(2),
        "args={args:?} expected exit code 2, got {:?}, stderr={:?}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        out.stdout.is_empty(),
        "args={args:?} expected empty stdout, got {:?}",
        String::from_utf8_lossy(&out.stdout)
    );
    let stderr = String::from_utf8(out.stderr).expect("stderr must be valid UTF-8");
    assert!(
        stderr.starts_with("mw-console-server: "),
        "args={args:?} stderr missing binary prefix: {stderr:?}"
    );
    for needle in expected_substrings {
        assert!(
            stderr.contains(needle),
            "args={args:?} stderr {stderr:?} missing expected {needle:?}"
        );
    }
}

#[test]
fn missing_views_exits_with_code_2() {
    assert_rejected(&[], &["缺少 --views", "web/mock/views.json"]);
    assert_rejected(&["--demo-map"], &["缺少 --views"]);
    assert_rejected(&["--demo-camera"], &["缺少 --views"]);
    assert_rejected(&["--demo-map", "--demo-camera"], &["缺少 --views"]);
}

#[test]
fn unknown_arguments_are_rejected_with_available_flags() {
    for unknown in ["--bogus", "-h", "--help", "positional", "--port=8080", "--"] {
        assert_rejected(&[unknown], &[&format!("未知参数 {unknown}"), USAGE_FLAGS]);
    }
    assert_rejected(
        &["--port", "0", "--bind", "::1", "--account", "1", "--extra"],
        &["未知参数 --extra", USAGE_FLAGS],
    );
}

#[test]
fn missing_option_values_are_rejected() {
    for flag in ["--port", "--bind", "--account", "--views", "--state"] {
        assert_rejected(&[flag], &[&format!("{flag} 需要一个值")]);
    }
    assert_rejected(
        &["--views", "web/mock/views.json", "--demo-map", "--port"],
        &["--port 需要一个值"],
    );
    assert_rejected(
        &["--views", "web/mock/views.json", "--state"],
        &["--state 需要一个值"],
    );
}

#[test]
fn invalid_port_values_are_rejected() {
    for bad in ["not-a-number", "65536", "-1", "", "8088.0", "--views"] {
        assert_rejected(&["--port", bad], &["端口无效"]);
    }
    assert_rejected(
        &["--views", "web/mock/views.json", "--port", "70000"],
        &["端口无效"],
    );
}

#[test]
fn invalid_bind_values_are_rejected() {
    for bad in [
        "not-an-ip",
        "999.999.999.999",
        "localhost",
        "",
        "127.0.0.1:8088",
        "--demo-map",
    ] {
        assert_rejected(&["--bind", bad], &["地址无效"]);
    }
    assert_rejected(
        &["--views", "web/mock/views.json", "--bind", "invalid-host"],
        &["地址无效"],
    );
}

#[test]
fn invalid_account_values_are_rejected() {
    for bad in [
        "abc",
        "-1",
        "18446744073709551616",
        "",
        "1.5",
        "--demo-camera",
    ] {
        assert_rejected(&["--account", bad], &["账户编号无效"]);
    }
    assert_rejected(
        &["--views", "web/mock/views.json", "--account", "bad"],
        &["账户编号无效"],
    );
}

#[test]
fn valid_boundary_options_pass_parsing_before_missing_views_check() {
    let cases: &[&[&str]] = &[
        &["--port", "0"],
        &["--port", "8088"],
        &["--port", "65535"],
        &["--bind", "127.0.0.1"],
        &["--bind", "0.0.0.0"],
        &["--bind", "::1"],
        &["--bind", "::"],
        &["--account", "0"],
        &["--account", "1"],
        &["--account", "18446744073709551615"],
        &["--state", "nonexistent-console-state-dir"],
        &[
            "--port",
            "0",
            "--bind",
            "::1",
            "--account",
            "18446744073709551615",
            "--state",
            "nonexistent-console-state-dir",
            "--demo-map",
            "--demo-camera",
        ],
    ];
    for args in cases {
        assert_rejected(args, &["缺少 --views"]);
    }
}

#[test]
fn repeated_flags_parse_eagerly_in_order() {
    assert_rejected(
        &[
            "--port",
            "1",
            "--port",
            "65535",
            "--bind",
            "127.0.0.1",
            "--bind",
            "::1",
            "--account",
            "0",
            "--account",
            "42",
            "--demo-map",
            "--demo-map",
        ],
        &["缺少 --views"],
    );
    assert_rejected(&["--port", "65535", "--port", "65536"], &["端口无效"]);
    assert_rejected(&["--bind", "127.0.0.1", "--bind", "bad"], &["地址无效"]);
    assert_rejected(&["--account", "1", "--account", "-2"], &["账户编号无效"]);
}

#[test]
fn parse_errors_take_precedence_after_views_flag() {
    assert_rejected(
        &["--views", "web/mock/views.json", "--unknown"],
        &["未知参数 --unknown", USAGE_FLAGS],
    );
    assert_rejected(
        &[
            "--views",
            "web/mock/views.json",
            "--bind",
            "bad",
            "--port",
            "bad",
        ],
        &["地址无效"],
    );
    assert_rejected(
        &[
            "--views",
            "web/mock/views.json",
            "--account",
            "0",
            "--port",
            "99999",
        ],
        &["端口无效"],
    );
}
