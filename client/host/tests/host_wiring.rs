//! 本地宿主接线与边界集成测试：配置默认值、生命周期、邀请码确定性、
//! 限流淘汰、局域网地址过滤及高 64 位 `Coord` 出生点边界。

use mw_local_host::invite::{
    parse_invite_code, InviteBook, RedeemLimiter, DEFAULT_INVITE_TTL_MS, DEFAULT_INVITE_USES,
    MAX_ACTIVE_INVITES, MAX_INVITE_TTL_MS, MAX_INVITE_USES, MIN_INVITE_TTL_MS,
};
use mw_local_host::{
    create, is_hosted, is_lan, load_cheats, mark_hosted, save_cheats, Backup, HostConfig,
    LocalHost, NewWorldSpec, Range, DEFAULT_PORT, OWNER_ID,
};
use mw_network::authority::{ServerPacks, DEFAULT_SIM_DISTANCE, DEFAULT_VIEW, OWNER};
use mw_save::{ChunkStore, DirStore};
use mw_world::{from_i64, BlockPos, Coord, Registry, HORIZONTAL_LIMIT};
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn quiet_config(dir: &Path) -> HostConfig {
    HostConfig {
        web_port: None,
        ..HostConfig::new(dir)
    }
}

fn new_hosted_world(root: &Path, name: &str, seed: i64) -> PathBuf {
    let dir = root.join(name);
    create(&dir, &NewWorldSpec::new(seed)).unwrap();
    dir
}

fn set_spawn(dir: &Path, spawn: Option<[Coord; 3]>) {
    let mut store = DirStore::open(dir, &Registry::new()).unwrap();
    store.update_meta(|m| m.spawn = spawn).unwrap();
    store.flush().unwrap();
}

#[test]
fn defaults_and_owner_constants_are_consistent() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = HostConfig::new(tmp.path());
    assert_eq!(OWNER_ID, OWNER.0);
    assert_eq!(DEFAULT_PORT, 28080);
    assert_eq!(cfg.dir, tmp.path());
    assert_eq!(cfg.name, "player");
    assert_eq!(cfg.autosave, Duration::from_secs(30));
    let expected = Range {
        view: DEFAULT_VIEW,
        sim: DEFAULT_SIM_DISTANCE,
    };
    assert_eq!(cfg.range, expected);
    assert!(cfg.packs.is_none());
    assert!(!is_hosted(tmp.path()));
    assert!(!is_hosted(&tmp.path().join("missing")));
    assert!(!load_cheats(tmp.path()));

    save_cheats(tmp.path(), true).unwrap();
    assert!(load_cheats(tmp.path()));
    std::fs::write(tmp.path().join("cheats.txt"), "  on \n").unwrap();
    assert!(load_cheats(tmp.path()));
    std::fs::write(tmp.path().join("cheats.txt"), "ON").unwrap();
    assert!(!load_cheats(tmp.path()));
    save_cheats(tmp.path(), false).unwrap();
    assert!(!load_cheats(tmp.path()));
}

#[test]
fn create_and_open_reject_invalid_inputs_and_creative_enables_cheats() {
    let tmp = tempfile::tempdir().unwrap();
    assert!(LocalHost::open(quiet_config(&tmp.path().join("missing"))).is_err());

    let creative_dir = tmp.path().join("creative");
    let spec = NewWorldSpec {
        creative: true,
        ..NewWorldSpec::new(17)
    };
    create(&creative_dir, &spec).unwrap();
    assert!(is_hosted(&creative_dir));
    assert!(load_cheats(&creative_dir));
    // 已存在的目录不能被覆盖。
    assert!(create(&creative_dir, &NewWorldSpec::new(18)).is_err());

    let bad_pack = NewWorldSpec {
        packs: Some(vec!["no_such_pack_xyz".into()]),
        ..NewWorldSpec::new(19)
    };
    assert!(create(&tmp.path().join("bad-pack"), &bad_pack).is_err());

    let host =
        LocalHost::open_with_packs(quiet_config(&creative_dir), ServerPacks::default()).unwrap();
    assert!(host.world_cheats_enabled());
    assert_eq!(host.close(None, None), []);

    let no_spawn = new_hosted_world(tmp.path(), "no-spawn", 23);
    set_spawn(&no_spawn, None);
    let err = LocalHost::open(quiet_config(&no_spawn)).err().unwrap();
    assert!(err.contains("no spawn point"), "{err}");
}

#[test]
fn host_opens_high_64bit_coord_spawn_cleanly() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = new_hosted_world(tmp.path(), "high-coord", 29);
    let high_x: Coord = (1_i64 << 32) + 123;
    let high_y: Coord = 64;
    let high_z: Coord = -((1_i64 << 32) + 456);
    assert!(from_i64(high_x).is_some() && from_i64(high_z).is_some());
    assert!(high_x.abs() <= HORIZONTAL_LIMIT && high_z.abs() <= HORIZONTAL_LIMIT);
    let chunk = BlockPos::new(high_x, high_y, high_z).chunk();
    assert!(chunk.x != 0 && chunk.z != 0);

    set_spawn(&dir, Some([high_x, high_y, high_z]));
    let host = LocalHost::open(quiet_config(&dir)).unwrap();
    assert_eq!(host.dir(), dir.as_path());
    assert!(host.web_addr().is_none());
    assert_eq!(host.close(None, None), []);
    // Note: spawn = [i64::MAX, 0, 0] currently reaches mw-worldgen OreStage::apply
    // and panics on `ox + SIZE + r` overflow instead of returning an error.
}

#[test]
fn host_lifecycle_invite_guards_manual_save_and_backup_keep_zero() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("lifecycle");
    mw_network::authority::create_world(&dir, 41).unwrap();
    assert!(!is_hosted(&dir));
    mark_hosted(&dir).unwrap();
    assert!(is_hosted(&dir));

    let mut host = LocalHost::open(quiet_config(&dir)).unwrap();
    assert_eq!(host.dir(), dir.as_path());
    assert!(host.web_addr().is_none() && host.lan_port().is_none());
    assert!(host.lan_players().is_empty() && host.dormant_packs().is_empty());
    assert!(!host.world_cheats_enabled());
    assert_eq!(host.take_problems(), []);
    assert_eq!(
        host.owner_config().expected_packs,
        host.requirements().clone()
    );
    let _service = host.service();

    // 局域网未开放时拒绝生成邀请码，其余查询/吊销操作安全无副作用。
    assert_eq!(
        host.generate_invite().err().as_deref(),
        Some("lan is not open")
    );
    assert!(host.active_invites().is_empty());
    assert!(!host.revoke_invite("ABCD-EFGH"));
    assert!(!host.redeem_invite("peer-1", "ABCD-EFGH"));
    host.revoke_all_invites();

    assert!(host.request_save().is_ok());
    assert!(host.save().is_ok());
    assert_eq!(host.take_problems(), []);
    assert_eq!(host.close(None, Some(Backup { stamp: 7, keep: 0 })), []);
    assert!(dir.join("backups/b.7/world.txt").exists());

    let host2 = LocalHost::open(quiet_config(&dir)).unwrap();
    assert_eq!(host2.close(None, Some(Backup { stamp: 8, keep: 0 })), []);
    assert!(dir.join("backups/b.7/world.txt").exists());
    assert!(dir.join("backups/b.8/world.txt").exists());
}

#[test]
fn invite_parse_clamping_collision_and_determinism() {
    assert_eq!(parse_invite_code("abcd-efgh"), Some(*b"ABCDEFGH"));
    assert_eq!(parse_invite_code(" ab_cd ef gh "), Some(*b"ABCDEFGH"));
    // 排除易混淆字符与非法长度。
    let bad_codes = [
        "0000-0000",
        "1111-1111",
        "IIII-IIII",
        "OOOO-OOOO",
        "ABCD-EFG",
        "ABCD-EFGHJ",
        "ABCD-EFG!",
        "甲乙丙丁-戊己庚辛",
    ];
    for bad in bad_codes {
        assert_eq!(parse_invite_code(bad), None, "{bad}");
    }

    let entropy = [0x12, 0x34, 0x56, 0x78, 0x9a];
    let (mut book_a, mut book_b) = (InviteBook::default(), InviteBook::default());
    let rec_a = book_a.generate_with_entropy(entropy, 100, 1, 0).unwrap();
    let rec_b = book_b.generate_with_entropy(entropy, 100, 1, 0).unwrap();
    assert_eq!(rec_a, rec_b);
    // TTL 与使用次数下界钳制。
    assert_eq!(rec_a.expires_ms, 100 + MIN_INVITE_TTL_MS);
    assert_eq!(rec_a.uses_left, 1);
    // 同熵活跃时报告冲突。
    let dup = book_a.generate_with_entropy(entropy, 200, DEFAULT_INVITE_TTL_MS, 2);
    assert_eq!(dup.err().as_deref(), Some("invite code collision"));
    // 吊销后同熵可重新生成；非法语法吊销返回 false。
    assert!(!book_a.revoke("invalid"));
    assert!(book_a.revoke(&rec_a.code));
    assert!(!book_a.revoke(&rec_a.code));
    let upper = book_a
        .generate_with_entropy(
            entropy,
            u64::MAX - 1000,
            MAX_INVITE_TTL_MS.saturating_add(999),
            MAX_INVITE_USES + 50,
        )
        .unwrap();
    assert_eq!(upper.expires_ms, u64::MAX);
    assert_eq!(upper.uses_left, MAX_INVITE_USES);

    let mut full = InviteBook::default();
    for i in 0..MAX_ACTIVE_INVITES {
        let rec = full
            .generate_with_entropy([i as u8; 5], 0, DEFAULT_INVITE_TTL_MS, DEFAULT_INVITE_USES)
            .unwrap();
        assert_eq!(rec.uses_left, DEFAULT_INVITE_USES);
    }
    assert_eq!(full.active(0).len(), MAX_ACTIVE_INVITES);
    let over = full.generate_with_entropy([0xfe; 5], 0, DEFAULT_INVITE_TTL_MS, 1);
    assert_eq!(over.err().as_deref(), Some("active invite limit reached"));
    assert!(full.active(DEFAULT_INVITE_TTL_MS).is_empty());
}

#[test]
fn redeem_limiter_clear_cooldown_reset_and_bounded_eviction() {
    let mut lim = RedeemLimiter::default();
    for _ in 0..4 {
        lim.record_failure("peer-x", 0);
    }
    assert!(!lim.is_blocked("peer-x", 10));
    lim.clear("peer-x");
    lim.record_failure("peer-x", 20);
    assert!(!lim.is_blocked("peer-x", 20));

    for _ in 0..5 {
        lim.record_failure("peer-cool", 100);
    }
    assert!(lim.is_blocked("peer-cool", 30_099));
    assert!(!lim.is_blocked("peer-cool", 30_100));
    // 冷却结束后单次失败从 1 重新计数。
    lim.record_failure("peer-cool", 30_100);
    assert!(!lim.is_blocked("peer-cool", 30_101));

    // 超过 MAX_TRACKED_PEERS (256) 时有界淘汰，不 panic 且保留新近封禁来源。
    for i in 0..300_usize {
        let peer = format!("p-{i:04}");
        for _ in 0..5 {
            lim.record_failure(&peer, 500);
        }
    }
    assert!(lim.is_blocked("p-0299", 600));
}

#[test]
fn lan_ip_filter_handles_address_boundaries() {
    let allowed = [
        "10.0.0.0",
        "172.31.255.255",
        "192.168.0.1",
        "fc00::1",
        "fdff::1",
        "febf::1",
        "::ffff:127.0.0.1",
        "::ffff:10.0.0.1",
    ];
    for text in allowed {
        let ip: IpAddr = text.parse().unwrap();
        assert!(is_lan(ip), "expected allowed: {text}");
    }
    let denied = [
        "0.0.0.0",
        "255.255.255.255",
        "172.15.255.255",
        "192.167.255.255",
        "::",
        "fec0::1",
        "::ffff:8.8.8.8",
    ];
    for text in denied {
        let ip: IpAddr = text.parse().unwrap();
        assert!(!is_lan(ip), "expected denied: {text}");
    }
}
