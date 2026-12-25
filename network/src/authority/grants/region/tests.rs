//! 区域视距窗口订阅与模拟距离上限的单元测试。

use super::*;

#[test]
fn region_round_trip_renews_only_expired_subscriptions() {
    let mut g = AuthorityGrants::new();
    g.set_view_radius([8, 4]);
    let id = PlayerId(1);
    let p = ChunkPos::new(0, 0, 0);
    g.regions
        .add(&["1", "read", "-32", "-4", "-8", "32", "4", "8"])
        .unwrap();
    let go = |x| g.track_position(id, [(x * mw_world::CHUNK_SIZE) as f32, 0., 0.]);
    go(0);
    let first = g.subscription(id, p).unwrap();
    go(8);
    assert_eq!(g.subscription(id, p), Some(first));
    go(9);
    assert_eq!(g.subscription(id, p), None);
    go(0);
    let returned = g.subscription(id, p).unwrap();
    assert!(returned > first);
    g.set_visible(id, p, false).unwrap();
    go(10);
    go(0);
    assert_eq!(g.subscription(id, p), None);
    let restored = g.set_visible(id, p, true).unwrap();
    assert_eq!(g.subscription(id, p), Some(restored));
    assert!(restored > returned);
    g.clear_position(id);
    assert_eq!(g.subscription(id, p), None);
    go(0);
    assert!(g.subscription(id, p).unwrap() > restored);
}

#[test]
fn sim_distance_cap_clamps_to_view_radius() {
    let g = AuthorityGrants::new();
    assert_eq!(g.view_radius(), DEFAULT_VIEW);
    assert_eq!(g.sim_distance(), DEFAULT_SIM_DISTANCE);
    g.set_sim_distance(20);
    assert_eq!(g.sim_distance(), DEFAULT_VIEW[0]);
    g.set_view_radius([6, 4]);
    assert_eq!(g.sim_distance(), 6);
    g.set_sim_distance(4);
    assert_eq!(g.sim_distance(), 4);
    g.set_view_radius([3, 2]);
    assert_eq!(g.sim_distance(), 3);
    g.set_sim_distance(0);
    assert_eq!(g.sim_distance(), 1);
}

#[test]
fn horizontal_limit_is_the_world_edge_and_vertical_is_not() {
    // 垂直方向：i32 毫米的 134_217 个区块扣掉 2。水平方向：一千亿格的 62.5 亿区块扣掉 2。
    let tall: i64 = 134_215;
    let wide: i64 = 6_249_999_998;
    let add = |x: i64, y: i64, z: i64| {
        let mut g = AuthorityGrants::new();
        let [a, b, c] = [x, y, z].map(|v| v.to_string());
        let [d, e, f] = [-x, -y, -z].map(|v| v.to_string());
        let fields = ["1", "edit", &d, &e, &f, &a, &b, &c];
        g.regions.add(&fields).is_ok()
    };
    assert!(add(wide, tall, wide));
    assert!(!add(wide + 1, tall, wide));
    assert!(!add(wide, tall + 1, wide));
    assert!(!add(wide, tall, wide + 1));

    let everywhere = Rule::everywhere();
    let ends = [everywhere.start, everywhere.end].map(|p| [p.x, p.y, p.z]);
    assert_eq!(
        ends,
        [[mw_coord::Coord::MIN; 3], [mw_coord::Coord::MAX; 3],]
    );
}

#[test]
fn everywhere_rule_permits_unbounded_coords_on_all_axes() {
    let mut g = AuthorityGrants::new();
    let id = PlayerId(7);
    let ticket = hash_ticket(&[7; 32]);
    g.grant(ticket, id, 1, ChunkPos::new(0, 0, 0)).unwrap();
    g.regions.rules.insert(id, vec![Rule::everywhere()]);
    let far_blocks: &[mw_coord::Coord] = &[
        0,
        1_000_000,
        -1_000_000,
        2_000_000_000,
        -2_000_000_000,
        99_900_000_000,
        -99_900_000_000,
    ];
    for &b in far_blocks {
        let c = b.div_euclid(i64::from(mw_world::CHUNK_SIZE));
        for p in [
            ChunkPos::new(c, 0, 0),
            ChunkPos::new(0, c, 0),
            ChunkPos::new(0, 0, c),
            ChunkPos::new(c, c, -c),
        ] {
            assert!(g.ruled(id, p, true), "everywhere rule denied {p:?}");
        }
    }
    for p in [
        ChunkPos::new(mw_coord::Coord::MIN, 0, mw_coord::Coord::MAX),
        ChunkPos::new(0, mw_coord::Coord::MIN, 0),
        ChunkPos::new(0, mw_coord::Coord::MAX, 0),
    ] {
        assert!(g.ruled(id, p, true), "everywhere rule denied extreme {p:?}");
    }
}

#[test]
fn changing_the_open_range_moves_standing_windows_at_once() {
    let mut g = AuthorityGrants::new();
    g.set_view_radius([4, 2]);
    let id = PlayerId(1);
    g.regions
        .add(&["1", "read", "-32", "-4", "-8", "32", "4", "8"])
        .unwrap();
    // 服务端拿的是克隆，改动两边都看得到。
    let served = g.clone();
    served.track_position(id, [0.0_f32; 3]);
    let (near, far) = (ChunkPos::new(0, 0, 0), ChunkPos::new(6, 0, 0));
    let kept = served.subscription(id, near).unwrap();
    assert_eq!(served.subscription(id, far), None);

    // 人站着不动，放大后立刻看得到，原来看得到的不用重取。
    g.set_view_radius([8, 2]);
    assert!(served.subscription(id, far).unwrap() > kept);
    assert_eq!(served.subscription(id, near), Some(kept));
    g.set_view_radius([4, 2]);
    assert_eq!(served.subscription(id, far), None);
    assert_eq!(served.subscription(id, near), Some(kept));
}

#[test]
fn only_the_local_owner_sees_past_the_server_limit() {
    let g = AuthorityGrants::default();
    let guest = PlayerId(OWNER.0 + 1);
    g.set_owner_view([255, 255]);
    assert_eq!(g.view_of(OWNER), MAX_OWNER_VIEW);
    assert_eq!(g.view_of(guest), MAX_VIEW);
    // 模拟距离不跟着房主放大。
    g.set_sim_distance(u8::MAX);
    assert_eq!(g.sim_distance(), MAX_VIEW[0]);
    // 独立服务端对谁都一样。
    g.set_view_radius([255, 255]);
    assert_eq!(g.view_of(OWNER), MAX_VIEW);
}
