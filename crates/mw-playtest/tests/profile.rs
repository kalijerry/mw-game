//! `mw-playtest` 策略、前缀校验与角色隔离的集成测试。

use mw_playtest::{
    command_owner_role, validate_non_overlapping_prefixes, AgentProfile, McpRole, ToolPolicy,
    CMD_AUDIO_ANOMALIES, CMD_AUDIO_CUES, COMMAND_PREFIXES,
};

#[test]
fn prefix_validation_rejects_overlaps() {
    assert!(validate_non_overlapping_prefixes(&COMMAND_PREFIXES).is_ok());
    assert!(validate_non_overlapping_prefixes(&["agent.", "agent.audio"]).is_err());
    assert!(validate_non_overlapping_prefixes(&["agent.audio", "agent."]).is_err());
    assert!(validate_non_overlapping_prefixes(&["agent.", "agent."]).is_err());
    assert!(validate_non_overlapping_prefixes(&[""]).is_err());
    assert!(validate_non_overlapping_prefixes(&["bad prefix."]).is_err());
}

#[test]
fn default_deny_and_role_isolation() {
    let deny = ToolPolicy::default();
    assert!(!deny.is_allowed("agent.state"));
    assert!(!deny.is_allowed(CMD_AUDIO_CUES));
    assert!(!deny.is_allowed(CMD_AUDIO_ANOMALIES));

    let mut player = ToolPolicy::for_role(McpRole::Player, AgentProfile::Authentic);
    assert!(player.is_allowed(CMD_AUDIO_CUES));
    assert!(!player.is_allowed(CMD_AUDIO_ANOMALIES));
    assert!(!player.is_allowed("oracle.events"));
    assert!(!player.is_allowed("agent.teleport"));
    assert!(player.allow_command("oracle.events").is_err());
    assert!(player.allow_command(CMD_AUDIO_ANOMALIES).is_err());
    player.allow_command("agent.state").unwrap();
    assert!(player.is_allowed("agent.state"));

    // 即使手工篡改 allowed_commands，角色硬禁仍然生效。
    player.allowed_commands.insert("oracle.replay".to_string());
    assert!(!player.is_allowed("oracle.replay"));

    let oracle = ToolPolicy::for_role(McpRole::Oracle, AgentProfile::Authentic);
    assert!(oracle.is_allowed("oracle.events"));
    assert!(oracle.is_allowed(CMD_AUDIO_ANOMALIES));
    assert!(!oracle.is_allowed("agent.move"));

    let dev = ToolPolicy::for_role(McpRole::Dev, AgentProfile::Dev);
    assert!(dev.is_allowed("agent.state"));
    assert!(dev.is_allowed(CMD_AUDIO_CUES));
    assert!(dev.is_allowed(CMD_AUDIO_ANOMALIES));
    assert!(dev.is_allowed("oracle.events"));

    assert_eq!(command_owner_role(CMD_AUDIO_CUES), Some(McpRole::Player));
    assert_eq!(
        command_owner_role(CMD_AUDIO_ANOMALIES),
        Some(McpRole::Oracle)
    );
    assert_eq!(command_owner_role("oracle.snapshot"), Some(McpRole::Oracle));
    assert_eq!(command_owner_role("agent.state"), Some(McpRole::Player));
    assert_eq!(command_owner_role("audio.debug"), Some(McpRole::Dev));
    assert_eq!(command_owner_role("mw_stop"), None);
}

#[test]
fn profile_and_role_parse_roundtrip() {
    for p in [AgentProfile::Authentic, AgentProfile::Dev] {
        assert_eq!(AgentProfile::parse(p.as_str()), Some(p));
        let json = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<AgentProfile>(&json).unwrap(), p);
    }
    assert_eq!(AgentProfile::parse("unknown"), None);

    for r in [McpRole::Player, McpRole::Oracle, McpRole::Dev] {
        assert_eq!(McpRole::parse(r.as_str()), Some(r));
        let json = serde_json::to_string(&r).unwrap();
        assert_eq!(serde_json::from_str::<McpRole>(&json).unwrap(), r);
    }
    assert_eq!(McpRole::parse("admin"), None);
}
