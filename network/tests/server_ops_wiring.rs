//! `network` 侧独立验证 `mw_cheats::server_ops` 运维与治理纯底座契约。
//!
//! 无墙钟、无真实网络、无文件系统 I/O。

use mw_cheats::server_ops::{
    is_lower_sha256_hex, plan_backup_rotation, BackupRecord, BackupRotationPolicy, EvictionEntry,
    EvictionReason, ExplosionVerdict, JoinRuleStatus, PackDecision, QuotaPolicy, QuotaVerdict,
    ResourcePackError, ResourcePackManifest, RulesAckError, RulesAckRecord, RulesAckRegistry,
    ServerStatusSource, MAX_MOTD_BYTES, SHA256_HEX_LEN,
};

const VALID_SHA: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const OTHER_SHA: &str = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";

#[test]
fn status_probe_redacts_secrets_and_normalizes_lists() {
    let token = "tok_internal_9f8e7d6c5b4a";
    let endpoint = "10.240.0.17:5432/ops_internal";
    let notes = "rotate-maintenance-key-next-cycle";

    let src = ServerStatusSource {
        motd: "  星港工坊社区服  ".into(),
        online_players: 18,
        max_players: 12,
        sample_limit: 2,
        online_names: vec!["   ".into(), " 甲 ".into(), "乙".into(), "丙".into()],
        protocol_version: 7,
        enabled_packs: vec![
            " logistics ".into(),
            "".into(),
            "core".into(),
            "logistics".into(),
            "   ".into(),
            "farm".into(),
        ],
        admin_token: token.into(),
        internal_endpoint: endpoint.into(),
        internal_notes: notes.into(),
    };

    let public = src.to_public();
    let debug_repr = format!("{public:?}");
    for secret in [token, endpoint, notes] {
        assert!(!debug_repr.contains(secret), "公开摘要泄露: {secret}");
        assert!(!public.motd.contains(secret));
        assert!(public.sample_players.iter().all(|n| !n.contains(secret)));
        assert!(public.enabled_packs.iter().all(|p| !p.contains(secret)));
    }

    assert_eq!(public.motd, "星港工坊社区服");
    assert_eq!((public.online_players, public.max_players), (12, 12));
    assert_eq!(public.sample_limit, 2);
    assert_eq!(public.sample_players, vec!["甲", "乙"]);
    assert_eq!(public.protocol_version, 7);
    assert_eq!(public.enabled_packs, vec!["core", "farm", "logistics"]);
}

#[test]
fn status_probe_truncates_multibyte_utf8_motd_on_char_boundary() {
    let base = ServerStatusSource {
        motd: "星".repeat(120),
        online_players: 1,
        max_players: 8,
        sample_limit: 4,
        online_names: vec![],
        protocol_version: 1,
        enabled_packs: vec![],
        admin_token: "hidden-token".into(),
        internal_endpoint: "127.0.0.1:9000".into(),
        internal_notes: "internal-only".into(),
    };

    let public = base.to_public();
    assert!(public.motd.len() <= MAX_MOTD_BYTES);
    assert_eq!(public.motd, "星".repeat(MAX_MOTD_BYTES / 3));

    let mut straddle = "a".repeat(MAX_MOTD_BYTES - 2);
    straddle.push('中');
    let public_straddle = ServerStatusSource {
        motd: straddle,
        ..base
    }
    .to_public();
    assert_eq!(public_straddle.motd.len(), MAX_MOTD_BYTES - 2);
    assert!(public_straddle.motd.bytes().all(|b| b == b'a'));
}

#[test]
fn rules_ack_registry_enforces_versioning_and_validation() {
    assert_eq!(RulesAckRegistry::new(0), Err(RulesAckError::InvalidVersion));

    let mut reg = RulesAckRegistry::new(1).expect("版本 1 应合法");
    let req1 = JoinRuleStatus::RequiresAck {
        required_version: 1,
    };
    let req2 = JoinRuleStatus::RequiresAck {
        required_version: 2,
    };
    assert_eq!(reg.current_version(), 1);
    assert_eq!(reg.check_join("alice"), req1);
    assert_eq!(
        reg.acknowledge("   ", 1, 10),
        Err(RulesAckError::EmptyPlayerId)
    );
    assert_eq!(
        reg.acknowledge("alice", 0, 10),
        Err(RulesAckError::InvalidVersion)
    );
    assert_eq!(
        reg.acknowledge("alice", 2, 10),
        Err(RulesAckError::VersionMismatch {
            required: 1,
            submitted: 2,
        })
    );

    let rec = reg.acknowledge(" alice ", 1, 42).expect("确认应成功");
    let expected = RulesAckRecord {
        version: 1,
        accepted_tick: 42,
    };
    assert_eq!(rec, expected);
    assert_eq!(reg.check_join("alice"), JoinRuleStatus::Allowed);
    assert_eq!(reg.check_join("  alice  "), JoinRuleStatus::Allowed);
    assert_eq!(reg.record_of("alice"), Some(expected));

    assert_eq!(
        reg.set_current_version(0),
        Err(RulesAckError::InvalidVersion)
    );
    assert_eq!(reg.current_version(), 1);
    reg.set_current_version(2).expect("升级版本应成功");
    assert_eq!(reg.check_join("alice"), req2);
    assert_eq!(reg.acknowledge("alice", 2, 100).unwrap().accepted_tick, 100);
    assert_eq!(reg.check_join("alice"), JoinRuleStatus::Allowed);
}

#[test]
fn resource_pack_manifest_validates_url_and_sha256_contract() {
    assert_eq!(SHA256_HEX_LEN, 64);
    assert!(is_lower_sha256_hex(VALID_SHA));

    let short = &VALID_SHA[..63];
    let long = format!("{VALID_SHA}0");
    let upper = VALID_SHA.to_ascii_uppercase();
    let non_hex = format!("{}g", &VALID_SHA[..63]);
    for bad in ["", short, long.as_str(), upper.as_str(), non_hex.as_str()] {
        assert!(!is_lower_sha256_hex(bad), "不应接受非法摘要: {bad}");
        assert_eq!(
            ResourcePackManifest::new("https://packs.example/v1.pack", bad, true),
            Err(ResourcePackError::InvalidSha256)
        );
    }

    for bad_url in [
        "",
        "   ",
        "ftp://packs.example/v1.pack",
        "https://",
        "http://packs.example/a b.pack",
        "https://packs.example/\npack",
    ] {
        assert_eq!(
            ResourcePackManifest::new(bad_url, VALID_SHA, false),
            Err(ResourcePackError::InvalidUrl)
        );
    }

    let manifest = ResourcePackManifest::new("  https://packs.example/v1.pack  ", VALID_SHA, true)
        .expect("HTTPS 资源包清单应通过");
    assert_eq!(manifest.url(), "https://packs.example/v1.pack");
    assert_eq!(manifest.sha256(), VALID_SHA);
    assert!(manifest.required);

    let http = ResourcePackManifest::new("http://packs.example/v1.pack", VALID_SHA, false)
        .expect("HTTP 资源包清单应通过");
    assert!(!http.required);

    assert_eq!(manifest.resolve(true, Some(VALID_SHA)), PackDecision::Apply);
    for actual in [Some(VALID_SHA), None] {
        assert_eq!(
            manifest.resolve(false, actual),
            PackDecision::DeclinedFallback
        );
    }
    for actual in [None, Some(upper.as_str()), Some(short)] {
        assert_eq!(
            manifest.resolve(true, actual),
            PackDecision::InvalidDigestFallback
        );
    }
    assert_eq!(
        manifest.resolve(true, Some(OTHER_SHA)),
        PackDecision::MismatchFallback
    );
}

#[test]
fn backup_rotation_plan_evicts_deterministically_by_count_and_bytes() {
    let records = vec![
        BackupRecord::new("b-old", 10, 40),
        BackupRecord::pinned("b-pin", 5, 60),
        BackupRecord::new("b-mid-a", 20, 40),
        BackupRecord::new("b-mid-b", 20, 80),
        BackupRecord::new("b-new", 30, 30),
    ];
    let policy = BackupRotationPolicy {
        max_count: 3,
        max_total_bytes: 140,
    };

    let plan = plan_backup_rotation(&records, policy);
    assert_eq!(plan.keep_ids, vec!["b-new", "b-mid-a", "b-pin"]);
    assert_eq!(plan.retained_bytes, 130);
    assert_eq!(plan.delete_ids(), vec!["b-old", "b-mid-b"]);
    assert_eq!(
        plan.delete,
        vec![
            EvictionEntry {
                id: "b-old".into(),
                reason: EvictionReason::OverMaxCount,
            },
            EvictionEntry {
                id: "b-mid-b".into(),
                reason: EvictionReason::OverTotalBytes,
            },
        ]
    );

    let mut reversed = records;
    reversed.reverse();
    assert_eq!(plan_backup_rotation(&reversed, policy), plan);
}

#[test]
fn quota_and_explosion_policy_covers_allow_boundary_and_deny_branches() {
    let default_policy = QuotaPolicy::default();
    assert!(default_policy.allow_explosion_block_damage);
    assert!(default_policy.max_loaded_chunks_per_player > 0);
    assert!(default_policy.max_entities_per_cell > 0);

    let policy = QuotaPolicy {
        max_loaded_chunks_per_player: 10,
        max_entities_per_cell: 8,
        max_explosion_radius: 4,
        max_explosion_blocks_per_tick: 20,
        allow_explosion_block_damage: true,
    };

    assert_eq!(policy.check_chunk_load(6, 4), QuotaVerdict::Allow);
    assert_eq!(
        policy.check_chunk_load(6, 5),
        QuotaVerdict::Deny {
            attempted: 11,
            limit: 10,
        }
    );
    assert_eq!(
        policy.check_chunk_load(u32::MAX, 2),
        QuotaVerdict::Deny {
            attempted: u32::MAX,
            limit: 10,
        }
    );

    assert_eq!(policy.check_entity_stack(5, 3), QuotaVerdict::Allow);
    assert_eq!(
        policy.check_entity_stack(5, 4),
        QuotaVerdict::Deny {
            attempted: 9,
            limit: 8,
        }
    );

    assert_eq!(policy.check_explosion(4, 12, 8), ExplosionVerdict::Allow);
    assert_eq!(
        policy.check_explosion(5, 1, 0),
        ExplosionVerdict::DenyRadius {
            radius: 5,
            limit: 4,
        }
    );
    assert_eq!(
        policy.check_explosion(4, 13, 8),
        ExplosionVerdict::DenyBlockBudget {
            attempted: 21,
            limit: 20,
        }
    );

    let suppressed = QuotaPolicy {
        allow_explosion_block_damage: false,
        ..policy
    };
    assert_eq!(
        suppressed.check_explosion(99, 999, 999),
        ExplosionVerdict::SuppressBlockDamage
    );
}
