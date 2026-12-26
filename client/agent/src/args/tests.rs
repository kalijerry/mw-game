//! `args` 的测试。

use super::*;

#[test]
fn parse_all_flags() {
    let parsed = Args::parse([
        "--seed",
        "42",
        "--trial",
        "console",
        "--creative",
        "--flat",
        "--world",
        "/tmp/w",
        "--port",
        "9123",
        "--script",
        "a.jsonl",
        "--playtest-profile=dev",
        "--replay-out",
        "/tmp/replay.jsonl",
    ])
    .unwrap();
    assert_eq!(parsed.seed, Some(42));
    assert_eq!(parsed.trial.as_deref(), Some("console"));
    assert!(parsed.creative);
    assert!(parsed.flat);
    assert_eq!(parsed.world, Some(PathBuf::from("/tmp/w")));
    assert_eq!(parsed.port, 9123);
    assert_eq!(parsed.script, Some(PathBuf::from("a.jsonl")));
    assert_eq!(parsed.playtest_profile, AgentProfile::Dev);
    assert_eq!(parsed.replay_out, Some(PathBuf::from("/tmp/replay.jsonl")));
    assert_eq!(parsed.clock_mode, ClockMode::ThinkPause);
    assert_eq!(parsed.remote, None);
}

#[test]
fn defaults_to_dev_and_accepts_both_forms() {
    let def = Args::parse(std::iter::empty::<&str>()).unwrap();
    assert_eq!(def.playtest_profile, AgentProfile::Dev);
    assert_eq!(def.replay_out, None);

    let eq_form =
        Args::parse(["--playtest-profile=authentic", "--replay-out=/tmp/r.jsonl"]).unwrap();
    assert_eq!(eq_form.playtest_profile, AgentProfile::Authentic);
    assert_eq!(eq_form.replay_out, Some(PathBuf::from("/tmp/r.jsonl")));

    let sp_form = Args::parse(["--playtest-profile", "authentic"]).unwrap();
    assert_eq!(sp_form.playtest_profile, AgentProfile::Authentic);
}

#[test]
fn remote_forces_realtime_and_rejects_think_pause() {
    let ok = Args::parse([
        "--playtest-profile=authentic",
        "--connect=127.0.0.1:59290",
        "--user",
        "alice",
        "--password",
        "pw",
        "--register",
        "--invite",
        "code",
        "--mode=tcp",
        "--server-pin=abc",
    ])
    .unwrap();
    assert_eq!(ok.clock_mode, ClockMode::Realtime);
    let r = ok.remote.unwrap();
    assert_eq!(r.connect, "127.0.0.1:59290");
    assert_eq!(r.user.as_deref(), Some("alice"));
    assert_eq!(r.mode, NetTransport::Tcp);
    assert!(r.register);
    assert_eq!(r.invite.as_deref(), Some("code"));
    assert_eq!(r.server_pin.as_deref(), Some("abc"));

    for flag in ["--clock-mode=think_pause", "--clock-mode=think-pause"] {
        let err = Args::parse(["--connect=127.0.0.1:28080", "--user=a", flag]).unwrap_err();
        assert!(
            err.contains("realtime") && err.contains("think_pause"),
            "{err}"
        );
    }
    assert!(Args::parse(["--connect=127.0.0.1:28080"]).is_err());
    assert!(Args::parse(["--connect=127.0.0.1:28080", "--user=a", "--flat"]).is_err());
    assert!(Args::parse([
        "--connect=127.0.0.1:28080",
        "--ticket-file=/tmp/t",
        "--user=a"
    ])
    .is_err());
    assert!(Args::parse(["--connect=127.0.0.1:28080", "--ticket-file=/tmp/t"]).is_ok());
}

#[test]
fn reject_bad_flags() {
    assert!(Args::parse(["--unknown"]).is_err());
    assert!(Args::parse(["--seed", "abc"]).is_err());
    assert!(Args::parse(["--port"]).is_err());
    assert!(Args::parse(["--playtest-profile=bogus"]).is_err());
    assert!(Args::parse(["--replay-out="]).is_err());
    assert!(Args::parse(["--mode=udp"]).is_err());
    assert!(Args::parse(["--clock-mode=turbo"]).is_err());
    assert!(Args::parse(["--packs=unknown"]).is_err());
}

#[test]
fn packs_defaults_to_default_and_parses_sandbox() {
    let def = Args::parse(std::iter::empty::<&str>()).unwrap();
    assert_eq!(def.packs, PackMode::Default);
    let sb = Args::parse(["--packs", "sandbox"]).unwrap();
    assert_eq!(sb.packs, PackMode::Sandbox);
    let eq = Args::parse(["--packs=default"]).unwrap();
    assert_eq!(eq.packs, PackMode::Default);
}
