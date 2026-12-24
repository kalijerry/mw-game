//! 从 `magic_misc_later` 拆出：`generator_two_burns_six_heat_a_second_at_four_energy_each`、`labeled_tank_locks_one_essence_until_emptied`、`linked_tanks_share_256_among_at_most_four` 等。

use super::*;

#[test]
fn generator_two_burns_six_heat_a_second_at_four_energy_each() {
    assert_eq!(Generator2::max_output(), 24);
    let mut g = Generator2::with_heat(100);
    // 10 秒请求 100 能量每秒：被限制到 24，得 240 能量即 240,000 毫能，烧 60 炽。
    assert_eq!(g.draw(100, 10_000), 240_000);
    assert_eq!(g.heat, 40);
    // 长步短步总量一致。
    let mut h = Generator2::with_heat(100);
    let sum: u64 = (0..100).map(|_| h.draw(100, 100)).sum();
    assert_eq!((sum, h.heat), (240_000, 40));
    // 燃料耗尽：只剩 2 炽 = 8 能量。
    let mut low = Generator2::with_heat(2);
    assert_eq!(low.draw(24, 10_000), 8_000);
}

#[test]
fn labeled_tank_locks_one_essence_until_emptied() {
    let mut t = LabeledTank::default();
    assert!(t.label(RIGID));
    assert_eq!(t.fill(FLOW, 10, 100), 0, "误灌被拒");
    assert_eq!(t.fill(RIGID, 10, 100), 10);
    assert!(!t.peel(), "有存量不能撕");
    assert!(!t.label(FLOW));
}

#[test]
fn linked_tanks_share_256_among_at_most_four() {
    let mut g = LinkedTanks::default();
    for id in 1..=4 {
        assert!(g.join(id));
    }
    assert!(!g.join(5), "第 5 罐不能加入");
    assert!(g.join(3), "已在组内");
    assert_eq!(g.fill(RIGID, 200), 200);
    assert_eq!(g.fill(FLOW, 100), 56, "总容量 256");
    assert_eq!(g.total(), 256);
    assert_eq!(g.take(RIGID, 500), 200);
    assert_eq!(
        g.fill(FLOW, 100),
        100,
        "取走后腾出空间，但流已存 56，共 156"
    );
}

#[test]
fn mirrors_reader_tuners_and_template() {
    assert!(mirrors_link(true, 32));
    assert!(!mirrors_link(true, 33));
    assert!(!mirrors_link(false, 1), "不跨区");
    assert_eq!(mirror_moved(1_000, 100), 10);
    assert_eq!(mirror_moved(500, 100), 5);
    assert_eq!(mirror_moved(1_000, 3), 3);
    assert_eq!(reader_signal(27, 27), 15);
    assert_eq!(reader_signal(9, 27), 5);
    let cap = tuned_zone(1_000, 10, Tuner::Capacity);
    assert_eq!((cap.cap, cap.regen_per_s), (1_800, 11));
    let reg = tuned_zone(1_000, 10, Tuner::Regen);
    assert_eq!((reg.cap, reg.regen_per_s), (1_200, 16));
    let t = Template {
        target: "base:x".into(),
    };
    let spec = Spectrum::new(&[(Essence::Rigid, 3), (Essence::Flow, 1)]);
    assert_eq!(
        t.cost(&spec),
        Spectrum::new(&[(Essence::Rigid, 6), (Essence::Flow, 2)])
    );
    let mut chests = SharedChests::default();
    chests.open(7).insert("stone", 10, 64);
    assert_eq!(chests.open(7).count("stone"), 10, "同频码共用");
    assert_eq!(chests.open(8).count("stone"), 0);
}

#[test]
fn swim_platform_and_foci_costs() {
    let mut s = Swim::default();
    s.enable();
    let mut bal = 3;
    assert_eq!(s.step(1_000, true, &mut bal), 1_500);
    assert_eq!(bal, 2);
    assert_eq!(s.step(500, true, &mut bal), 1_500);
    assert_eq!(s.step(500, true, &mut bal), 1_500);
    assert_eq!(bal, 1);
    assert_eq!(s.step(1_000, false, &mut bal), 1_000, "上岸停止且不扣费");
    assert_eq!(bal, 1);
    assert_eq!(s.step(1_000, true, &mut bal), 1_000, "已停止，需重新启用");
    let mut p = Platform::default();
    assert!(!p.step(59_999));
    assert!(p.step(1));
    assert_eq!(swap_focus(12, 100), (9, 2));
    assert_eq!(swap_focus(5, 3), (3, 2));
    assert_eq!(fill_focus(100), (9, 3));
    assert_eq!(fill_focus(4), (4, 3));
    assert_eq!(num("base:temp_platform", "lifetime_ms"), 60_000);
}
