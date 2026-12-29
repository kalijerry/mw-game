//! 进度里程碑树与玩家行为统计账本单元测试。

use mw_quest::{
    default_advancements, format_distance_mm, format_duration_ms, AdvEvent, AdvFrame, AdvProgress,
    AdvTab, MoveKind, PlayerStats, MAX_ADV_BYTES, MAX_STATS_BYTES,
};

#[test]
fn base_tree_covers_all_six_tabs_and_frames() {
    let tree = default_advancements();
    for tab in AdvTab::all() {
        let nodes = tree.nodes_in_tab(tab);
        assert!(!nodes.is_empty(), "标签 {:?} 应至少包含一个节点", tab);
    }
    assert!(tree.nodes().iter().any(|n| n.frame == AdvFrame::Task));
    assert!(tree.nodes().iter().any(|n| n.frame == AdvFrame::Goal));
    assert!(tree.nodes().iter().any(|n| n.frame == AdvFrame::Challenge));
    assert!(tree.get("base:first_log").is_some());
    assert!(tree.get("base:enter_cinder_rift").is_some());
    assert!(tree.get("base:enter_void_sanctum").is_some());
    assert!(tree.get("base:sleep_straw_bed").is_some());
}

#[test]
fn advancement_progress_respects_parents_rewards_and_idempotent_announcements() {
    let tree = default_advancements();
    let mut prog = AdvProgress::default();
    // 子节点在父节点解锁前不应被推进。
    assert!(prog
        .record(&tree, AdvEvent::Crafted("workbench", 1), 100)
        .is_empty());
    assert!(!prog.is_unlocked("base:craft_workbench"));

    // 挖首块原木解锁根节点并排队历练值奖励。
    let newly = prog.record(&tree, AdvEvent::Broke("base:oak_log"), 200);
    assert_eq!(newly, vec!["base:first_log"]);
    assert!(prog.is_unlocked("base:first_log"));
    assert_eq!(
        prog.pending_xp_rewards(&tree),
        vec![("base:first_log".to_owned(), 10)]
    );
    prog.mark_rewarded("base:first_log");
    assert!(prog.pending_xp_rewards(&tree).is_empty());

    // 炽隙目标触发全服播报，二次调用幂等为空。
    let rift = prog.record(&tree, AdvEvent::VisitedDim("base:cinder_rift"), 300);
    assert_eq!(rift, vec!["base:enter_cinder_rift"]);
    assert_eq!(
        prog.take_announcements(&tree),
        vec!["base:enter_cinder_rift"]
    );
    assert!(prog.take_announcements(&tree).is_empty());
}

#[test]
fn advancement_codec_round_trips_and_rejects_malformed_input() {
    let tree = default_advancements();
    let mut prog = AdvProgress::default();
    assert!(prog.encode_bytes().unwrap().is_empty());
    assert_eq!(AdvProgress::decode_bytes(&[]).unwrap(), prog);
    prog.record(&tree, AdvEvent::Broke("log"), 1000);
    prog.mark_rewarded("base:first_log");
    prog.reward_rev = 1;
    let raw = prog.encode_bytes().unwrap();
    assert_eq!(AdvProgress::decode_bytes(&raw).unwrap(), prog);
    assert!(AdvProgress::decode_bytes(b"BAD!").is_err());
    assert!(AdvProgress::decode_bytes(&vec![0u8; MAX_ADV_BYTES + 1]).is_err());
    let mut bad_ver = raw.clone();
    bad_ver[4] = 99;
    assert!(AdvProgress::decode_bytes(&bad_ver).is_err());
    // 超限非空账本必须返回 Err，严禁静默编码为空字节。
    let mut huge = AdvProgress::default();
    for i in 0..3000u64 {
        huge.counts.insert(format!("base:{i:0>100}"), i);
    }
    assert!(huge.encode_bytes().is_err());
}

#[test]
fn player_stats_saturates_normalizes_and_formats() {
    let mut st = PlayerStats::default();
    st.add_play_time_ms(u64::MAX - 5);
    st.add_play_time_ms(100);
    assert_eq!(st.general.play_time_ms, u64::MAX);

    st.add_move_mm(MoveKind::Walk, 12_340);
    st.add_move_mm(MoveKind::Glide, 1_250_000);
    st.add_bed_sleep(1);
    st.add_straw_bed_sleep(2);
    st.add_trade(3);
    st.add_jump(7);
    st.add_death(1);
    st.add_block_mined("base:log", 4);
    st.add_block_placed("torch", 6);
    st.add_block_crafted("workbench", 1);
    st.add_block_used("wooden_hoe", 3);
    st.add_mob_killed("base:wanderer", 2);
    st.add_mob_killed_by("wanderer", 1);
    // 含引号或反斜杠的键名被忽略，防止 JSON 转义膨胀。
    st.add_block_mined("bad\"key", 1);
    st.add_block_mined("bad\\key", 1);
    assert!(!st.blocks.contains_key("bad\"key"));
    assert!(!st.blocks.contains_key("bad\\key"));

    assert_eq!(st.blocks["log"].mined, 4);
    assert_eq!(st.mobs["wanderer"].killed, 2);
    assert_eq!(st.mobs["wanderer"].killed_by, 1);
    assert_eq!(format_duration_ms(3_723_000), "01:02:03");
    assert_eq!(format_distance_mm(12_340), "12.34 m");
    assert_eq!(format_distance_mm(1_250_000), "1.25 km");

    let raw = st.encode_bytes().unwrap();
    assert_eq!(PlayerStats::decode_bytes(&raw).unwrap(), st);
    assert!(PlayerStats::decode_bytes(b"NOPE0000").is_err());
    assert!(PlayerStats::decode_bytes(&vec![0u8; MAX_STATS_BYTES + 1]).is_err());
}
