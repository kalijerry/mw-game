//! `mw-mod-claims` 模组接线集成测试：领地圈地/权限/冲突拒收联动、
//! 状态编解码往返与损坏载荷拒收、步长无关确定性及 64 位 `Coord` 远坐标隔离。

use mw_claims::{Action, DenyReason, Tier, Verdict, HOME_COOLDOWN_MS, HOME_WARMUP_MS};
use mw_mod_claims::{
    parse_legacy_home, ClaimRect, ClaimsHost, ClaimsModule, ClaimsSnapshot, Col, CLAIMS_ID,
    MANIFEST, STATE_DOMAIN,
};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};
use mw_world::{coord, BlockPos, Coord, CHUNK_SIZE};

fn build_world() -> World {
    let mut set = ModuleSet::new();
    set.add(ClaimsModule);
    set.build(WorldConfig {
        threads: 1,
        seed: 42,
        ..Default::default()
    })
    .unwrap()
}

fn submit_raw(w: &mut World, player: u64, payload: &[u8]) -> Result<Vec<u8>, ()> {
    let expected_revision = w.revision(CLAIMS_ID).unwrap();
    let before = w.digest();
    match w.submit(RawCmd {
        target: CLAIMS_ID.into(),
        player,
        op: expected_revision + 1,
        expected_revision,
        payload: payload.to_vec(),
    }) {
        Ok(receipt) => Ok(receipt.output),
        Err(_) => {
            assert_eq!(before, w.digest(), "失败命令不得改动世界摘要");
            Err(())
        }
    }
}

fn exec(w: &mut World, player: u64, cmd: &str) -> Result<Vec<u8>, ()> {
    submit_raw(w, player, cmd.as_bytes())
}

fn snap(w: &World) -> &ClaimsSnapshot {
    w.snapshot::<ClaimsSnapshot>().unwrap().1
}

fn team_id_from_out(out: &[u8]) -> u32 {
    u32::from_le_bytes(out.try_into().unwrap())
}

#[test]
fn manifest_and_state_domain_match_claims_module() {
    assert_eq!(MANIFEST.id, "claims");
    assert_eq!(MANIFEST.domains, &[CLAIMS_ID]);
    assert_eq!(STATE_DOMAIN, "claims_state");
    let w = build_world();
    assert!(w.snapshot::<ClaimsSnapshot>().is_some());
    assert!(w.revision(CLAIMS_ID).is_some());
}

#[test]
fn claim_conflict_permissions_and_removal_wire_correctly() {
    let mut w = build_world();
    let p_a: u64 = 10;
    let p_b: u64 = 20;
    let guest: u64 = 30;
    let stranger: u64 = 40;
    let target_block = BlockPos::new(coord(CHUNK_SIZE) * 3 + 2, 12, coord(CHUNK_SIZE) * -2 + 1);

    let tid_a = team_id_from_out(&exec(&mut w, p_a, "team alpha").unwrap());
    let tid_b = team_id_from_out(&exec(&mut w, p_b, "team beta").unwrap());
    assert_ne!(tid_a, tid_b);
    assert_eq!(snap(&w).permissions.team_of(p_a), Some(tid_a));
    assert_eq!(snap(&w).permissions.team_of(p_b), Some(tid_b));

    // 重复建队与超长队名拒收。
    assert!(exec(&mut w, p_a, "team dup").is_err());
    assert!(exec(&mut w, stranger, &format!("team {}", "a".repeat(97))).is_err());

    // 队伍 A 圈地后，队伍 B 冲突圈地及非成员退领必须拒收且不改归属。
    exec(&mut w, p_a, "claim 3 -2").unwrap();
    assert!(exec(&mut w, p_b, "claim 3 -2").is_err());
    assert!(exec(&mut w, p_b, "unclaim 3 -2").is_err());
    assert_eq!(snap(&w).permissions.owner_at(target_block), Some(tid_a));

    let deny = |have, need| Verdict::Deny(DenyReason::NeedTier { have, need });

    // 陌生人无权限。
    let perms = &snap(&w).permissions;
    assert_eq!(
        perms.check(stranger, target_block, Action::Break),
        deny(Tier::Other, Tier::Member)
    );

    // 访客仅能开门，不能管理队伍、改公开标志或圈退领。
    exec(&mut w, p_a, "invite 30 guest").unwrap();
    let perms = &snap(&w).permissions;
    assert_eq!(
        perms.check(guest, target_block, Action::OpenDoor),
        Verdict::Allow
    );
    assert_eq!(
        perms.check(guest, target_block, Action::Place),
        deny(Tier::Guest, Tier::Member)
    );
    for cmd in [
        "claim 4 -2",
        "unclaim 3 -2",
        "public on",
        "invite 40 guest",
        "remove 10",
    ] {
        assert!(exec(&mut w, guest, cmd).is_err(), "访客不应执行: {cmd}");
    }

    // 队主不能移出自己；移出访客后权限立即回收。
    assert!(exec(&mut w, p_a, "remove 10").is_err());
    exec(&mut w, p_a, "remove 30").unwrap();
    assert_eq!(snap(&w).permissions.team_of(guest), None);
    assert_eq!(
        snap(&w)
            .permissions
            .check(guest, target_block, Action::OpenDoor),
        deny(Tier::Other, Tier::Guest)
    );
}

#[test]
fn invalid_commands_and_malformed_legacy_home_are_rejected() {
    let mut w = build_world();
    let bad_utf8: &[u8] = &[0xff, 0xfe, 0x80];
    assert!(submit_raw(&mut w, 1, bad_utf8).is_err());
    for bad in [
        "",
        "unknown 1 2",
        "team a b",
        "invite 2 owner",
        "tier 2 invalid",
        "public maybe",
        "claim not_a_num 0",
        "home_set 1 2",
        "home",
        "damage",
    ] {
        assert!(exec(&mut w, 1, bad).is_err(), "应拒收非法指令: {bad:?}");
    }

    assert_eq!(parse_legacy_home("wp camp 1 2 3\n").unwrap(), None);
    assert!(parse_legacy_home("home 1 two 3\n").is_err());
    assert!(parse_legacy_home("home 1 2 3 4\n").is_err());
    assert!(parse_legacy_home("home 1 2\n").is_err());
}

#[test]
fn claims_host_codec_roundtrip_and_corrupt_payload_rejection() {
    let mut host = ClaimsHost::open(None).unwrap();
    host.apply(1, 0, "team ridge").unwrap();
    host.apply(1, 0, "claim 2 5").unwrap();
    host.apply(1, 0, "invite 2 member").unwrap();
    host.apply(1, 0, "public false").unwrap();
    host.apply(1, 0, "home_set 34 64 82").unwrap();
    host.apply(1, 1_000, "home").unwrap();

    let saved = host.save();
    let restored = ClaimsHost::open(Some(&saved)).unwrap();
    assert_eq!(restored.memberships(), vec![(1, 1), (2, 1)]);
    assert_eq!(restored.team_at(BlockPos::new(32, 0, 80)), Some(1));
    assert!(restored.can_edit(2, BlockPos::new(32, 10, 80)));
    assert_eq!(restored.all_claims().len(), 1);
    assert_eq!(
        restored.snapshot().homes[&1],
        (BlockPos::new(34, 64, 82), Some(1_000 + HOME_WARMUP_MS))
    );

    // 截断：任意真前缀都必须被拒收。
    for len in [0, 1, 4, 8, 12, saved.len() / 2, saved.len() - 1] {
        assert!(
            ClaimsHost::open(Some(&saved[..len])).is_err(),
            "截断长度 {len} 应被拒收"
        );
    }

    // 魔数损坏。
    let mut bad_magic = saved.clone();
    bad_magic[0] ^= 0xff;
    assert!(ClaimsHost::open(Some(&bad_magic)).is_err());

    // 版本号不匹配。
    let mut bad_ver = saved.clone();
    bad_ver[4] ^= 0x01;
    assert!(ClaimsHost::open(Some(&bad_ver)).is_err());

    // 尾随多余字节。
    let mut trailing = saved.clone();
    trailing.push(0x00);
    assert!(ClaimsHost::open(Some(&trailing)).is_err());

    // 内部载荷损坏。
    let mut bad_payload = saved.clone();
    let mid = 12 + (bad_payload.len() - 12) / 2;
    bad_payload[mid] ^= 0x55;
    assert!(ClaimsHost::open(Some(&bad_payload)).is_err());

    // 回家预约校验：把内部时间字段破坏后应被拒绝，而非静默恢复。
    assert!(ClaimsHost::open(Some(b"CLM1\x01\x00\x00\x00\x02\x00\x00\x00{}")).is_err());
}

#[test]
fn advance_step_sizes_produce_identical_claims_state_and_cooldown() {
    let run_with_steps = |steps: &[u64]| -> (u64, u64) {
        let mut w = build_world();
        exec(&mut w, 1, "team north").unwrap();
        exec(&mut w, 1, "claim 0 0").unwrap();
        exec(&mut w, 1, "home_set 5 10 5").unwrap();
        exec(&mut w, 1, "home").unwrap();
        // 引导进行中再次请求 home 必须被拒收。
        assert!(exec(&mut w, 1, "home").is_err());

        for &dt in steps {
            w.advance(dt).unwrap();
        }
        assert_eq!(snap(&w).arrivals[&1].destination, BlockPos::new(5, 10, 5));
        assert_eq!(snap(&w).arrivals[&1].at_ms, HOME_WARMUP_MS);
        // 冷却期内再次请求 home 必须被拒收。
        assert!(exec(&mut w, 1, "home").is_err());

        let left = snap(&w).cooldown.cooldown_left_ms(1, HOME_WARMUP_MS);
        assert_eq!(left, HOME_COOLDOWN_MS);
        (w.digest(), left)
    };

    let baseline = run_with_steps(&[HOME_WARMUP_MS]);
    assert_eq!(run_with_steps(&[2_500, 2_500, 2_500, 2_500]), baseline);
    assert_eq!(run_with_steps(&[1, 999, 3_000, 5_999, 1]), baseline);
}

#[test]
fn far_64bit_coord_claims_and_homes_stay_isolated() {
    let chunk: Coord = coord(CHUNK_SIZE);
    let far_col_pos = Col {
        x: (Coord::MAX / chunk) - 2,
        z: (Coord::MIN / chunk) + 2,
    };
    let far_block = BlockPos::new(far_col_pos.x * chunk + 3, 64, far_col_pos.z * chunk + 4);
    let origin_block = BlockPos::new(3, 64, 4);
    let far_home = BlockPos::new(Coord::MAX - 5, 80, Coord::MIN + 7);

    let mut host = ClaimsHost::open(None).unwrap();
    host.apply(1, 0, "team far_east").unwrap();
    host.apply(1, 0, &format!("claim {} {}", far_col_pos.x, far_col_pos.z))
        .unwrap();
    host.apply(2, 0, "team origin").unwrap();
    host.apply(2, 0, "claim 0 0").unwrap();
    host.apply(1, 0, "public on").unwrap();

    // 远坐标与原点互不干扰。
    assert_eq!(host.team_at(far_block), Some(1));
    assert_eq!(host.team_at(origin_block), Some(2));
    assert!(!host.can_edit(2, far_block));
    assert!(!host.can_edit(1, origin_block));
    let rect = |x, z, name: &str| ClaimRect {
        x,
        z,
        w: CHUNK_SIZE,
        h: CHUNK_SIZE,
        name: name.into(),
    };
    assert_eq!(
        host.visible_claims(2),
        vec![
            rect(0, 0, "origin"),
            rect(far_col_pos.x * chunk, far_col_pos.z * chunk, "far_east"),
        ]
    );

    let saved = host.save();
    let reopened = ClaimsHost::open(Some(&saved)).unwrap();
    assert_eq!(reopened.team_at(far_block), Some(1));
    assert_eq!(reopened.team_at(origin_block), Some(2));

    // World 层面验证远坐标回家点在读档与传送完成后仍精确保持 64 位坐标。
    let mut w = build_world();
    exec(
        &mut w,
        1,
        &format!("home_set {} {} {}", far_home.x, far_home.y, far_home.z),
    )
    .unwrap();
    exec(&mut w, 1, "home").unwrap();
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();

    let mut loaded = build_world();
    loaded.load(&mut store).unwrap();
    loaded.advance(HOME_WARMUP_MS).unwrap();
    assert_eq!(snap(&loaded).arrivals[&1].destination, far_home);
    assert_ne!(snap(&loaded).arrivals[&1].destination, origin_block);
}
