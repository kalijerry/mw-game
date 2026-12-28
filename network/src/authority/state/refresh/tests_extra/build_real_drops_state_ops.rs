//! 从 `tests_extra` 拆出：`build_real_drops_state`、`spawn_real_drop`、`real_drops_module_stationary_drops_reencode_zero_chunks` 等。

use super::*;

pub(super) fn build_real_drops_state(threads: usize) -> AuthorityState {
    let positions: BTreeSet<ChunkPos> = (0..4).map(|x| ChunkPos::new(x, 0, 0)).collect();
    let blocks = Arc::new(NameTable::from_names(vec![
        "base:air".into(),
        "base:stone".into(),
    ]));
    let items = Arc::new(NameTable::from_names(vec!["base:iron".into()]));
    let chunks: BTreeMap<ChunkPos, Chunk> =
        positions.iter().map(|&p| (p, Chunk::default())).collect();
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new((*blocks).clone(), chunks));
    set.add(DropsModule);
    let world = set
        .build(WorldConfig {
            tick_ms: 50,
            threads,
            ..Default::default()
        })
        .unwrap();
    let terrain = world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID).unwrap().1;
    let drops = world.snapshot_of::<DropsSnapshot>(DROPS_ID).map(|(_, s)| s);
    let (pubs, published_drops) = build_publications(
        &positions,
        (1, 0),
        &terrain.chunks,
        drops,
        &blocks,
        &items,
        true,
    )
    .unwrap();
    AuthorityState::for_test(
        world,
        blocks,
        items,
        Arc::new(RwLock::new(pubs)),
        published_drops,
    )
}

pub(super) fn spawn_real_drop(st: &mut AuthorityState, x_mm: i32, y_mm: i32, z_mm: i32, op: u64) {
    let expected_revision = st.world.revision(DROPS_ID).unwrap_or(0);
    st.world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op,
            expected_revision,
            payload: format!("spawn {x_mm} {y_mm} {z_mm} 0 0 0 0 1 0").into_bytes(),
        })
        .unwrap();
}

#[test]
fn real_drops_module_stationary_drops_reencode_zero_chunks() {
    let mut st = build_real_drops_state(1);
    spawn_real_drop(&mut st, 2000, 0, 2000, 1);
    spawn_real_drop(&mut st, 18000, 0, 2000, 2);
    // 先结算落地并完成初始发布。
    for _ in 0..5 {
        st.world.step().unwrap();
    }
    let initial = refresh_publications(&mut st).unwrap();
    assert_eq!(initial, 2);
    let rev_after_settle = st.online.next_scene_rev;
    let encoded_after_settle = st.encoded_chunks;

    for _ in 0..100 {
        st.world.step().unwrap();
        assert_eq!(refresh_publications(&mut st).unwrap(), 0);
    }
    assert_eq!(st.encoded_chunks, encoded_after_settle);
    assert_eq!(st.online.next_scene_rev, rev_after_settle);
}

#[test]
fn thread_budgets_one_two_four_produce_identical_digest_and_publications() {
    let run = |threads: usize| {
        let mut st = build_real_drops_state(threads);
        place(&mut st, 1, 2, 3, 1);
        place(&mut st, 17, 3, 4, 2);
        spawn_real_drop(&mut st, 2000, 0, 2000, 3);
        spawn_real_drop(&mut st, 34000, 0, 2000, 4);
        refresh_publications(&mut st).unwrap();
        for _ in 0..10 {
            st.world.step().unwrap();
            refresh_publications(&mut st).unwrap();
        }
        place(&mut st, 33, 1, 1, 5);
        refresh_publications(&mut st).unwrap();
        let digest = st.world.digest();
        let replies: BTreeMap<ChunkPos, Vec<u8>> = st
            .publications
            .read()
            .unwrap()
            .iter()
            .map(|(&pos, p)| (pos, p.reply_for_test([0; 32])))
            .collect();
        (digest, replies)
    };
    let r1 = run(1);
    let r2 = run(2);
    let r4 = run(4);
    assert_eq!(r1.0, r2.0);
    assert_eq!(r1.0, r4.0);
    assert_eq!(r1.1, r2.1);
    assert_eq!(r1.1, r4.1);
}
