use std::io::{ErrorKind, Write};
use std::process::{Command, Output, Stdio};
use std::thread;

use serde_json::{json, Value};

const BIN: &str = env!("CARGO_BIN_EXE_mw-simulator");

fn gear_fixture() -> Value {
    serde_json::from_str(include_str!("../../../fixtures/orders/gear-v1.json")).unwrap()
}

fn run_stdin(args: &[&str], input: &Value) -> Output {
    let mut child = Command::new(BIN)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let bytes = serde_json::to_vec(input).unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let writer = thread::spawn(move || stdin.write_all(&bytes));
    let output = child.wait_with_output().unwrap();
    if let Err(err) = writer.join().unwrap() {
        assert!(!output.status.success() && err.kind() == ErrorKind::BrokenPipe);
    }
    output
}

fn assert_stdin_rejected(input: &Value, expected: &str) {
    let output = run_stdin(&["-"], input);
    assert!(!output.status.success(), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains(expected),
        "expected {expected:?} in stderr: {stderr}"
    );
}

#[test]
fn help_flags_print_usage_and_succeed() {
    for flag in ["--help", "-h"] {
        let output = Command::new(BIN).arg(flag).output().unwrap();
        assert!(output.status.success(), "{flag}: {output:?}");
        assert!(output.stderr.is_empty(), "{flag}: {output:?}");
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(stdout.contains("Usage: mw-simulator"), "{stdout}");
        assert!(stdout.contains("--bench"), "{stdout}");
        assert!(stdout.contains("--at"), "{stdout}");
    }
}

#[test]
fn default_embedded_run_verifies_all_schedules() {
    let output = Command::new(BIN).output().unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.contains("3 schedules [events, direct, segmented]"),
        "{stdout}"
    );
}

#[test]
fn missing_fixture_path_reports_path_on_stderr() {
    let missing = "does-not-exist-mw-simulator-wiring.json";
    let output = Command::new(BIN).arg(missing).output().unwrap();
    assert!(!output.status.success(), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(missing), "{stderr}");
}

#[test]
fn invalid_at_and_cli_arguments_are_rejected() {
    for args in [
        vec!["--at"],
        vec!["--at", "continuous"],
        vec!["--at", "continuous", "not-a-number"],
        vec!["--at", "no_such_case", "0"],
        vec!["--unknown-flag"],
        vec!["--at", "continuous", "0", "extra"],
    ] {
        let output = Command::new(BIN).args(&args).output().unwrap();
        assert!(!output.status.success(), "{args:?}: {output:?}");
        assert!(output.stdout.is_empty(), "{args:?}: {output:?}");
        assert!(!output.stderr.is_empty(), "{args:?}: {output:?}");
    }
}

#[test]
fn at_query_covers_start_completion_and_past_completion_schema() {
    let expected_keys = [
        "assembling",
        "at_ms",
        "blocked_reason",
        "delivered",
        "eta_ms",
        "in_transit",
        "press_powered",
        "press_progress_ms",
        "pressed",
        "pressing",
        "waiting",
    ];

    let start_out = Command::new(BIN)
        .args(["--at", "continuous", "0"])
        .output()
        .unwrap();
    assert!(start_out.status.success(), "{start_out:?}");
    let start: Value = serde_json::from_slice(&start_out.stdout).unwrap();
    let mut keys: Vec<&str> = start
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(keys, expected_keys);
    assert_eq!(start["at_ms"], 0);
    assert_eq!(start["press_powered"], true);
    assert_eq!(start["delivered"], 0);
    assert_eq!(start["blocked_reason"], Value::Null);
    assert_eq!(start["eta_ms"], 1_225_000);

    for t in ["1225000", "2000000"] {
        let done_out = Command::new(BIN)
            .args(["--at", "continuous", t])
            .output()
            .unwrap();
        assert!(done_out.status.success(), "{t}: {done_out:?}");
        let done: Value = serde_json::from_slice(&done_out.stdout).unwrap();
        assert_eq!(done["at_ms"], t.parse::<u64>().unwrap());
        assert_eq!(done["delivered"], 10_000);
        assert_eq!(done["pressed"], 10_000);
        assert_eq!(done["pressing"], 0);
        assert_eq!(done["in_transit"], 0);
        assert_eq!(done["waiting"], 0);
        assert_eq!(done["assembling"], 0);
        assert_eq!(done["eta_ms"], 1_225_000);
        assert_eq!(done["blocked_reason"], Value::Null);
    }
}

#[test]
fn at_query_accepts_custom_fixture_via_stdin() {
    let mut input = gear_fixture();
    input["order"]["units"] = json!(100);
    input["line"]["transport_ms"] = json!(25);
    input["cases"].as_array_mut().unwrap().truncate(1);
    let output = run_stdin(&["-", "--at", "continuous", "22025"], &input);
    assert!(output.status.success(), "{output:?}");
    let snapshot: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(snapshot["at_ms"], 22_025);
    assert_eq!(snapshot["delivered"], 100);
    assert_eq!(snapshot["eta_ms"], 22_025);
    assert_eq!(snapshot["blocked_reason"], Value::Null);
}

#[test]
fn fixture_header_and_line_constraints_are_enforced() {
    let mut bad_format = gear_fixture();
    bad_format["format"] = json!("mw-game/order-replay/v99");
    assert_stdin_rejected(&bad_format, "unsupported format");

    let mut bad_order = gear_fixture();
    bad_order["event_order"] = json!(["observe", "allocate_and_start"]);
    assert_stdin_rejected(&bad_order, "unsupported event_order");

    for (field, value) in [
        ("press_parallel_batches", json!(2)),
        ("assembly_parallel_batches", json!(2)),
        ("input", json!("limited")),
        ("warehouse_space", json!("bounded")),
        ("transport_capacity", json!("bounded")),
        ("initial_state", json!("prefilled")),
        ("outage_scope", json!("assembly")),
        ("power_loss", json!("reset")),
    ] {
        let mut input = gear_fixture();
        input["line"][field] = value;
        assert_stdin_rejected(&input, "unsupported line configuration");
    }

    let mut unknown = gear_fixture();
    unknown["extra_field"] = json!(true);
    assert_stdin_rejected(&unknown, "unknown field");
}

#[test]
fn fixture_case_and_checkpoint_validation_rejects_malformed_inputs() {
    let mut empty_product = gear_fixture();
    empty_product["order"]["product"] = json!("   ");
    assert_stdin_rejected(&empty_product, "product and cases must not be empty");

    let mut empty_cases = gear_fixture();
    empty_cases["cases"] = json!([]);
    assert_stdin_rejected(&empty_cases, "product and cases must not be empty");

    let mut blank_name = gear_fixture();
    blank_name["cases"][0]["name"] = json!("");
    assert_stdin_rejected(&blank_name, "case names must be nonempty and unique");

    let mut dup_name = gear_fixture();
    let first_name = dup_name["cases"][0]["name"].clone();
    dup_name["cases"][1]["name"] = first_name;
    assert_stdin_rejected(&dup_name, "case names must be nonempty and unique");

    let mut empty_checkpoints = gear_fixture();
    empty_checkpoints["cases"][0]["expected"]["checkpoints"] = json!([]);
    assert_stdin_rejected(&empty_checkpoints, "nonempty checkpoints");

    let mut unsorted = gear_fixture();
    unsorted["cases"][0]["expected"]["checkpoints"]
        .as_array_mut()
        .unwrap()
        .swap(0, 1);
    assert_stdin_rejected(&unsorted, "chronological order");

    let mut unknown_cp = gear_fixture();
    unknown_cp["cases"][0]["expected"]["checkpoints"][0]["bogus"] = json!(1);
    assert_stdin_rejected(&unknown_cp, "unknown checkpoint field bogus");
}

#[test]
fn bench_rejects_dangling_unknown_and_over_limit_options() {
    let slow = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/orders/slow-press-v1.json"
    );
    for (args, expected) in [
        (vec![slow, "--bench", "--lines"], "Usage: mw-simulator"),
        (vec![slow, "--bench", "--bogus", "1"], "Usage: mw-simulator"),
        (
            vec![slow, "--bench", "--lines", "100001"],
            "--lines must be in",
        ),
        (
            vec![slow, "--bench", "--duration-ms", "86400001"],
            "--duration-ms must be in",
        ),
    ] {
        let output = Command::new(BIN).args(&args).output().unwrap();
        assert!(!output.status.success(), "{args:?}: {output:?}");
        assert!(output.stdout.is_empty(), "{args:?}: {output:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains(expected),
            "{args:?}: expected {expected:?} in {stderr}"
        );
    }
}
