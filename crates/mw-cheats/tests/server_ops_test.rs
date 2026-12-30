//! 独立服务端社区运维规则模型（`mw_cheats::server_ops`）确定性集成测试。

use mw_cheats::server_ops::{
    is_lower_sha256_hex, plan_backup_rotation, BackupRecord, BackupRotationPolicy, EvictionReason,
    ExplosionVerdict, JoinRuleStatus, PackDecision, QuotaPolicy, QuotaVerdict, ResourcePackError,
    ResourcePackManifest, RulesAckError, RulesAckRegistry, ServerStatusSource, MAX_MOTD_BYTES,
};

const VALID_SHA256: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const OTHER_SHA256: &str = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";

#[test]
fn status_public_filters_sensitive_fields_and_clamps_samples() {
    let long_motd = format!("  {}  ", "欢".repeat(120));
    let source = ServerStatusSource {
        motd: long_motd,
        online_players: 12,
        max_players: 8,
        sample_limit: 2,
        online_names: vec![
            "  ".to_string(),
            " 玩家甲 ".to_string(),
            "玩家乙".to_string(),
            "玩家丙".to_string(),
        ],
        protocol_version: 42,
        enabled_packs: vec![
            "pack-b".to_string(),
            "pack-a".to_string(),
            "pack-a".to_string(),
            "   ".to_string(),
        ],
        admin_token: "secret-admin-token-do-not-leak".to_string(),
        internal_endpoint: "10.0.0.99:5432".to_string(),
        internal_notes: "maintenance key rotation".to_string(),
    };

    let public = source.to_public();
    assert!(public.motd.len() <= MAX_MOTD_BYTES);
    assert_eq!(public.online_players, 8);
    assert_eq!(public.max_players, 8);
    assert_eq!(public.sample_limit, 2);
    assert_eq!(public.sample_players, vec!["玩家甲", "玩家乙"]);
    assert_eq!(public.protocol_version, 42);
    assert_eq!(public.enabled_packs, vec!["pack-a", "pack-b"]);

    let debug_text = format!("{public:?}");
    assert!(!debug_text.contains("secret-admin-token-do-not-leak"));
    assert!(!debug_text.contains("10.0.0.99:5432"));
    assert!(!debug_text.contains("maintenance key rotation"));
}

#[test]
fn rules_ack_validates_player_and_version_upgrade() {
    assert_eq!(RulesAckRegistry::new(0), Err(RulesAckError::InvalidVersion));

    let mut reg = RulesAckRegistry::new(1).expect("v1 valid");
    assert_eq!(
        reg.check_join("player-a"),
        JoinRuleStatus::RequiresAck {
            required_version: 1
        }
    );
    assert_eq!(
        reg.acknowledge("   ", 1, 10),
        Err(RulesAckError::EmptyPlayerId)
    );
    assert_eq!(
        reg.acknowledge("player-a", 0, 10),
        Err(RulesAckError::InvalidVersion)
    );
    assert_eq!(
        reg.acknowledge("player-a", 2, 10),
        Err(RulesAckError::VersionMismatch {
            required: 1,
            submitted: 2
        })
    );

    let rec = reg
        .acknowledge(" player-a ", 1, 120)
        .expect("ack v1 should succeed");
    assert_eq!(rec.version, 1);
    assert_eq!(rec.accepted_tick, 120);
    assert_eq!(reg.check_join("player-a"), JoinRuleStatus::Allowed);
    assert_eq!(reg.record_of("player-a"), Some(rec));

    // 准则升级到 v2 后，旧版确认自动失效
    assert_eq!(
        reg.set_current_version(0),
        Err(RulesAckError::InvalidVersion)
    );
    reg.set_current_version(2).expect("upgrade to v2");
    assert_eq!(reg.current_version(), 2);
    assert_eq!(
        reg.check_join("player-a"),
        JoinRuleStatus::RequiresAck {
            required_version: 2
        }
    );
    assert_eq!(
        reg.acknowledge("player-a", 1, 200),
        Err(RulesAckError::VersionMismatch {
            required: 2,
            submitted: 1
        })
    );
    reg.acknowledge("player-a", 2, 205).expect("ack v2");
    assert_eq!(reg.check_join("player-a"), JoinRuleStatus::Allowed);
}

#[test]
fn resource_pack_manifest_enforces_lowercase_sha256_and_safe_fallback() {
    assert!(is_lower_sha256_hex(VALID_SHA256));
    assert!(!is_lower_sha256_hex(&VALID_SHA256.to_ascii_uppercase()));
    assert!(!is_lower_sha256_hex("abcd"));
    assert!(!is_lower_sha256_hex(&format!("{}g", &VALID_SHA256[..63])));

    assert_eq!(
        ResourcePackManifest::new("ftp://example.com/pack.zip", VALID_SHA256, true),
        Err(ResourcePackError::InvalidUrl)
    );
    assert_eq!(
        ResourcePackManifest::new("https:///pack.zip", VALID_SHA256, true),
        Err(ResourcePackError::InvalidUrl)
    );
    assert_eq!(
        ResourcePackManifest::new("https://example.com/a b.zip", VALID_SHA256, true),
        Err(ResourcePackError::InvalidUrl)
    );
    assert_eq!(
        ResourcePackManifest::new(
            "https://example.com/pack.zip",
            &VALID_SHA256.to_ascii_uppercase(),
            false
        ),
        Err(ResourcePackError::InvalidSha256)
    );

    let manifest = ResourcePackManifest::new(
        " https://assets.example.invalid/base.zip ",
        VALID_SHA256,
        true,
    )
    .expect("valid manifest");
    assert_eq!(manifest.url(), "https://assets.example.invalid/base.zip");
    assert_eq!(manifest.sha256(), VALID_SHA256);

    assert_eq!(
        manifest.resolve(false, Some(VALID_SHA256)),
        PackDecision::DeclinedFallback
    );
    assert_eq!(
        manifest.resolve(true, None),
        PackDecision::InvalidDigestFallback
    );
    assert_eq!(
        manifest.resolve(true, Some(&VALID_SHA256.to_ascii_uppercase())),
        PackDecision::InvalidDigestFallback
    );
    assert_eq!(
        manifest.resolve(true, Some(OTHER_SHA256)),
        PackDecision::MismatchFallback
    );
    assert_eq!(
        manifest.resolve(true, Some(VALID_SHA256)),
        PackDecision::Apply
    );
}

#[test]
fn backup_rotation_is_deterministic_and_respects_pins_and_budgets() {
    let records = vec![
        BackupRecord::new("b-1", 100, 30),
        BackupRecord::pinned("b-pin", 50, 40),
        BackupRecord::new("b-2", 200, 30),
        BackupRecord::new("b-3", 200, 35),
        BackupRecord::new("b-4", 300, 25),
    ];
    let policy = BackupRotationPolicy {
        max_count: 3,
        max_total_bytes: 100,
    };

    let plan_a = plan_backup_rotation(&records, policy);
    let mut reversed = records.clone();
    reversed.reverse();
    let plan_b = plan_backup_rotation(&reversed, policy);

    assert_eq!(plan_a, plan_b);
    // 保留 b-pin(40) + b-4(25) + b-3(35) = 100，刚好命中上限 3 份与 100 字节
    assert_eq!(plan_a.keep_ids, vec!["b-4", "b-3", "b-pin"]);
    assert_eq!(plan_a.retained_bytes, 100);
    assert_eq!(plan_a.delete_ids(), vec!["b-1", "b-2"]);
    assert_eq!(plan_a.delete[0].reason, EvictionReason::OverMaxCount);
    assert_eq!(plan_a.delete[1].reason, EvictionReason::OverMaxCount);

    // 放宽份数上限后，最旧未钉选快照按容量预算淘汰
    let byte_limited = plan_backup_rotation(
        &records,
        BackupRotationPolicy {
            max_count: 10,
            max_total_bytes: 70,
        },
    );
    assert_eq!(byte_limited.keep_ids, vec!["b-4", "b-pin"]);
    assert_eq!(byte_limited.retained_bytes, 65);
    assert!(byte_limited
        .delete
        .iter()
        .all(|e| e.reason == EvictionReason::OverTotalBytes));
}

#[test]
fn quota_policy_checks_chunks_entities_and_explosions() {
    let policy = QuotaPolicy {
        max_loaded_chunks_per_player: 10,
        max_entities_per_cell: 6,
        max_explosion_radius: 4,
        max_explosion_blocks_per_tick: 50,
        allow_explosion_block_damage: true,
    };

    assert_eq!(policy.check_chunk_load(7, 3), QuotaVerdict::Allow);
    assert_eq!(
        policy.check_chunk_load(8, 3),
        QuotaVerdict::Deny {
            attempted: 11,
            limit: 10
        }
    );

    assert_eq!(policy.check_entity_stack(4, 2), QuotaVerdict::Allow);
    assert_eq!(
        policy.check_entity_stack(5, 2),
        QuotaVerdict::Deny {
            attempted: 7,
            limit: 6
        }
    );

    assert_eq!(policy.check_explosion(4, 20, 30), ExplosionVerdict::Allow);
    assert_eq!(
        policy.check_explosion(5, 10, 0),
        ExplosionVerdict::DenyRadius {
            radius: 5,
            limit: 4
        }
    );
    assert_eq!(
        policy.check_explosion(3, 21, 30),
        ExplosionVerdict::DenyBlockBudget {
            attempted: 51,
            limit: 50
        }
    );

    let safe_policy = QuotaPolicy {
        allow_explosion_block_damage: false,
        ..policy
    };
    assert_eq!(
        safe_policy.check_explosion(3, 10, 0),
        ExplosionVerdict::SuppressBlockDamage
    );
}
