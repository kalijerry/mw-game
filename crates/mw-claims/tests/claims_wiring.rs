//! `mw-claims` 跨模块接线集成测试：
//! 覆盖队伍/领地/权限/读投影与子模块联动、编解码坏数据拒收、顺序确定性与 64 位远坐标边界。

use mw_claims::tools_claims_and_homes_later::*;
use mw_claims::*;
use mw_world::{coord, BlockPos, Coord, CHUNK_SIZE};

const FAR_NEG_COL: Coord = -1_000_000_000_000;
const FAR_POS_COL: Coord = 1_000_000_000_000;
const CHUNK_W: Coord = coord(CHUNK_SIZE);

fn col(x: Coord, z: Coord) -> Col {
    Col { x, z }
}

fn block(x: Coord, y: Coord, z: Coord) -> BlockPos {
    BlockPos::new(x, y, z)
}

#[test]
fn registry_roundtrip_and_cross_module_wiring() {
    let mut reg = Registry::new();
    let alpha = reg.create_team(10, "north").unwrap();
    let beta = reg.create_team(20, "south").unwrap();
    reg.invite(10, 12, Tier::Member).unwrap();
    reg.invite(10, 11, Tier::Guest).unwrap();
    reg.set_flags(
        10,
        Flags {
            no_hostile_spawn: true,
            use_item_min: Tier::Guest,
            free_join: false,
            public: true,
        },
    )
    .unwrap();
    let target = col(2, -3);
    reg.claim(10, target).unwrap();

    // 序列化往返后，读投影与跨模块权限判断应完全一致。
    let raw = reg.to_bytes();
    let loaded = Registry::from_bytes(&raw).unwrap();
    assert_eq!(loaded.to_bytes(), raw);
    assert_eq!(loaded.team_name(alpha), Some("north"));
    assert_eq!(loaded.owner_of(alpha), Some(10));
    assert_eq!(loaded.team_name(99), None);
    assert_eq!(loaded.owner_of(99), None);
    assert_eq!(
        loaded.roster(alpha),
        vec![(10, Tier::Member), (11, Tier::Guest), (12, Tier::Member)]
    );
    assert_eq!(
        loaded.memberships(),
        vec![(10, alpha), (11, alpha), (12, alpha), (20, beta)]
    );

    let expected_rect = ClaimRect {
        x: 2 * CHUNK_W,
        z: -3 * CHUNK_W,
        w: CHUNK_SIZE,
        h: CHUNK_SIZE,
        name: "north".into(),
    };
    assert_eq!(
        loaded.all_claims(),
        vec![(alpha, true, expected_rect.clone())]
    );
    assert_eq!(loaded.visible_claims(20), vec![expected_rect]);

    // 联动门锁、邮箱、队伍聊天、进入标题与队伍面板。
    let inside = block(2 * CHUNK_W + 4, 64, -3 * CHUNK_W + 4);
    let outside = block(2 * CHUNK_W - 1, 64, -3 * CHUNK_W + 4);
    let lock = DoorLock::new(7, 10, &loaded);
    assert!(lock.can_open(12, &loaded, &[]));
    assert!(!lock.can_open(20, &loaded, &[]));

    let mut box_12 = Mailbox::place(&loaded, 12, inside).unwrap();
    let letter = Letter::new(10, 12, 1, vec![Attachment { item: 3, count: 2 }]).unwrap();
    box_12.deliver(&loaded, letter).unwrap();
    assert_eq!(box_12.pending(), 1);
    assert_eq!(
        box_12.deliver(&loaded, Letter::new(20, 12, 1, vec![]).unwrap()),
        Err(MailError::NotTeammates)
    );

    let mut chat = TeamChat::new();
    chat.say(&loaded, 10, "base ready", 100).unwrap();
    assert_eq!(chat.read(&loaded, 11).len(), 1);
    assert!(chat.read(&loaded, 20).is_empty());

    let titles = EnterTitles::new();
    let entered = titles
        .on_move(&loaded, outside, inside, &|id| {
            loaded.team_name(id).unwrap_or_default().to_owned()
        })
        .unwrap();
    assert_eq!((entered.team, entered.text.as_str()), (alpha, "north"));
    assert_eq!(claim_cell(&loaded, 12, target), CellView::Mine);
    assert_eq!(claim_cell(&loaded, 20, target), CellView::Other(alpha));
    assert_eq!(
        team_panel(&loaded, 12),
        Some(TeamPanel {
            team: alpha,
            used: 1,
            cap: 2 * BASE_QUOTA,
        })
    );

    // 成员离队或队伍解散后，权限与投影同步收敛。
    reg.remove(10, 12).unwrap();
    assert_eq!(reg.quota(alpha), (1, BASE_QUOTA));
    assert!(!lock.can_open(12, &reg, &[]));
    assert!(chat.read(&reg, 12).is_empty());
    assert_eq!(
        Mailbox::place(&reg, 12, inside),
        Err(MailError::NotInOwnClaim)
    );

    reg.disband(10).unwrap();
    assert!(reg.all_claims().is_empty());
    assert!(reg.visible_claims(20).is_empty());
    assert_eq!(claim_cell(&reg, 20, target), CellView::Free);
    assert_eq!(reg.memberships(), vec![(20, beta)]);
}

#[test]
fn team_and_claim_error_contracts() {
    let mut reg = Registry::new();
    let a = reg.create_team(1, "alpha").unwrap();
    let b = reg.create_team(2, "beta").unwrap();
    reg.invite(1, 3, Tier::Member).unwrap();
    reg.claim(1, col(0, 0)).unwrap();

    assert_eq!(reg.create_team(1, "dup"), Err(TeamError::AlreadyInTeam));
    assert_eq!(reg.invite(1, 4, Tier::Other), Err(TeamError::InvalidTier));
    assert_eq!(reg.set_tier(1, 1, Tier::Guest), Err(TeamError::IsOwner));
    assert_eq!(reg.set_tier(1, 3, Tier::Other), Err(TeamError::InvalidTier));
    assert_eq!(reg.set_tier(1, 2, Tier::Guest), Err(TeamError::NotMember));
    assert_eq!(reg.remove(1, 2), Err(TeamError::NotOwner));
    assert_eq!(reg.remove(1, 99), Err(TeamError::NotMember));
    assert_eq!(reg.remove(3, 1), Err(TeamError::NotOwner));
    assert_eq!(reg.join(4, 99), Err(TeamError::NoSuchTeam));
    assert_eq!(reg.join(4, a), Err(TeamError::Closed));

    assert_eq!(reg.claim(99, col(5, 5)), Err(ClaimError::NotInTeam));
    assert_eq!(reg.unclaim(99, col(0, 0)), Err(ClaimError::NotInTeam));
    assert_eq!(reg.unclaim(2, col(0, 0)), Err(ClaimError::NotOwner));
    assert_eq!(reg.unclaim(1, col(9, 9)), Err(ClaimError::NotOwner));
    assert_eq!(reg.claim(2, col(0, 0)), Err(ClaimError::Taken { by: a }));
    assert_eq!(reg.quota(b), (0, BASE_QUOTA));
    assert_eq!(reg.quota(99), (0, 0));
}

#[test]
fn far_coord_64bit_boundaries_and_roundtrip() {
    let mut reg = Registry::new();
    let t = reg.create_team(1, "edge").unwrap();
    let c_neg = col(FAR_NEG_COL, FAR_NEG_COL + 1);
    let c_pos = col(FAR_POS_COL, FAR_POS_COL - 1);

    assert_eq!(reg.claim(1, c_neg), Ok(()));
    assert_eq!(reg.claim(1, c_pos), Ok(()));

    let neg_min_x = c_neg.x * CHUNK_W;
    let neg_min_z = c_neg.z * CHUNK_W;
    let pos_min_x = c_pos.x * CHUNK_W;
    let pos_min_z = c_pos.z * CHUNK_W;

    assert_eq!(reg.owner_at(block(neg_min_x, -64, neg_min_z)), Some(t));
    assert_eq!(reg.owner_at(block(neg_min_x - 1, -64, neg_min_z)), None);
    assert_eq!(
        reg.owner_at(block(neg_min_x + CHUNK_W - 1, 256, neg_min_z + CHUNK_W - 1)),
        Some(t)
    );
    assert_eq!(reg.owner_at(block(pos_min_x, 0, pos_min_z)), Some(t));
    assert_eq!(reg.owner_at(block(pos_min_x + CHUNK_W, 0, pos_min_z)), None);

    let loaded = Registry::from_bytes(&reg.to_bytes()).unwrap();
    let rects = loaded.visible_claims(1);
    assert_eq!(rects.len(), 2);
    assert_eq!(rects[0].x, neg_min_x);
    assert_eq!(rects[0].z, neg_min_z);
    assert_eq!(rects[1].x, pos_min_x);
    assert_eq!(rects[1].z, pos_min_z);
    assert_eq!(claim_cell(&loaded, 1, c_neg), CellView::Mine);
    assert_eq!(
        claim_cell(&loaded, 1, col(FAR_NEG_COL - 1, c_neg.z)),
        CellView::Free
    );

    // 回家点与队伍路标同样保留 64 位远坐标。
    let far_home = block(pos_min_x + 7, 128, neg_min_z + 5);
    let mut homes = Homes::new();
    let mut anchors = HomeAnchors::new();
    anchors.place(&mut homes, 1, far_home).unwrap();
    anchors.begin(&mut homes, 1, 1000).unwrap();
    let mut restored_homes = Homes::from_bytes(&homes.to_bytes()).unwrap();
    assert_eq!(
        restored_homes.poll(1, 1000 + HOME_WARMUP_MS),
        HomeEvent::Teleport(far_home)
    );

    let mut chat = TeamChat::new();
    chat.share_waypoint(&loaded, 1, far_home, 5000).unwrap();
    assert_eq!(
        chat.read(&loaded, 1)[0].kind,
        ChatKind::Waypoint {
            by: 1,
            at: [far_home.x, far_home.y, far_home.z],
        }
    );
}

#[test]
fn insertion_order_determinism() {
    let build = |cols: &[(Coord, Coord)], members: &[PlayerId]| {
        let mut reg = Registry::new();
        reg.create_team(1, "det").unwrap();
        for &m in members {
            reg.invite(1, m, Tier::Member).unwrap();
        }
        for &(x, z) in cols {
            reg.claim(1, col(x, z)).unwrap();
        }
        reg
    };
    let a = build(&[(0, 1), (3, -2), (FAR_NEG_COL, 0)], &[5, 3, 9]);
    let b = build(&[(FAR_NEG_COL, 0), (3, -2), (0, 1)], &[9, 5, 3]);
    assert_eq!(a.to_bytes(), b.to_bytes());
    assert_eq!(a.visible_claims(1), b.visible_claims(1));
    assert_eq!(a.all_claims(), b.all_claims());
    assert_eq!(a.roster(1), b.roster(1));
    assert_eq!(a.memberships(), b.memberships());

    let mut r1 = Registry::new();
    let mut r2 = Registry::new();
    r1.create_team(1, "rect").unwrap();
    r2.create_team(1, "rect").unwrap();
    assert_eq!(r1.claim_rect(1, col(2, 3), col(0, 1)), Ok(9));
    assert_eq!(r2.claim_rect(1, col(0, 1), col(2, 3)), Ok(9));
    assert_eq!(r1.to_bytes(), r2.to_bytes());
}

#[test]
fn registry_and_homes_reject_corrupt_payloads() {
    let valid_team = r#"{"owner":1,"name":"a","flags":{"no_hostile_spawn":true,"use_item_min":"Member","free_join":false,"public":false}}"#;
    let bad_registry_cases = [
        // 未知版本
        format!(r#"[2,1,[[1,{valid_team}]],[[1,[1,"Member"]]],[]]"#),
        // team id 为 0 或超过 last
        format!(r#"[1,1,[[0,{valid_team}]],[[1,[0,"Member"]]],[]]"#),
        format!(r#"[1,0,[[1,{valid_team}]],[[1,[1,"Member"]]],[]]"#),
        // 重复 team id
        format!(r#"[1,1,[[1,{valid_team}],[1,{valid_team}]],[[1,[1,"Member"]]],[]]"#),
        // 成员引用不存在队伍
        format!(r#"[1,1,[[1,{valid_team}]],[[1,[1,"Member"]],[2,[9,"Member"]]],[]]"#),
        // 成员档位为 Other 或重复玩家
        format!(r#"[1,1,[[1,{valid_team}]],[[1,[1,"Member"]],[2,[1,"Other"]]],[]]"#),
        format!(r#"[1,1,[[1,{valid_team}]],[[1,[1,"Member"]],[1,[1,"Member"]]],[]]"#),
        // 缺少 owner 或 owner 降为 Guest
        format!(r#"[1,1,[[1,{valid_team}]],[],[]]"#),
        format!(r#"[1,1,[[1,{valid_team}]],[[1,[1,"Guest"]]],[]]"#),
        // 孤立领地与重复领地
        format!(r#"[1,1,[[1,{valid_team}]],[[1,[1,"Member"]]],[[{{"x":0,"z":0}},9]]]"#),
        format!(r#"[1,1,[[1,{valid_team}]],[[1,[1,"Member"]]],[[{{"x":0,"z":0}},1],[{{"x":0,"z":0}},1]]]"#),
        // 未知字段
        r#"[1,1,[[1,{"owner":1,"name":"a","extra":1,"flags":{"no_hostile_spawn":true,"use_item_min":"Member","free_join":false}}]],[[1,[1,"Member"]]],[]]"#.into(),
        r#"[1,1,[[1,{"owner":1,"name":"a","flags":{"no_hostile_spawn":true,"use_item_min":"Member","free_join":false,"extra":true}}]],[[1,[1,"Member"]]],[]]"#.into(),
        format!(r#"[1,1,[[1,{valid_team}]],[[1,[1,"Member"]]],[[{{"x":0,"z":0,"extra":1}},1]]]"#),
    ];
    for (i, payload) in bad_registry_cases.iter().enumerate() {
        assert!(
            Registry::from_bytes(payload.as_bytes()).is_err(),
            "registry case {i} should fail: {payload}"
        );
    }

    let overflow_ready = u64::MAX - HOME_COOLDOWN_MS + 1;
    let bad_home_cases = [
        // 未知版本
        r#"[2,[[1,{"at":[0,0,0],"ready":null,"until":0}]]]"#.into(),
        // ready 小于预热时间
        r#"[1,[[1,{"at":[0,0,0],"ready":9999,"until":0}]]]"#.into(),
        // ready - warmup 早于冷却截止
        r#"[1,[[1,{"at":[0,0,0],"ready":20000,"until":10001}]]]"#.into(),
        // ready + cooldown 溢出 u64
        format!(r#"[1,[[1,{{"at":[0,0,0],"ready":{overflow_ready},"until":0}}]]]"#),
        // 重复玩家
        r#"[1,[[1,{"at":[0,0,0],"ready":null,"until":0}],[1,{"at":[1,2,3],"ready":null,"until":0}]]]"#.into(),
        // 未知字段
        r#"[1,[[1,{"at":[0,0,0],"ready":null,"until":0,"extra":true}]]]"#.into(),
    ];
    for (i, payload) in bad_home_cases.iter().enumerate() {
        assert!(
            Homes::from_bytes(payload.as_bytes()).is_err(),
            "home case {i} should fail: {payload}"
        );
    }
}
