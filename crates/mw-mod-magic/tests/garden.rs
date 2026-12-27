//! 苗床的邻格、隔离、产物回收、时间分段和读档验收。
use mw_mod_magic::garden::Garden;
use mw_runtime::sites::{world_link::Stocked, Site};

fn put(g: &mut Garden, item: &str) {
    g.edit("store", &[item, "1"]).unwrap();
}
fn next(g: &mut Garden) {
    g.edit("next", &[]).unwrap();
}

#[test]
fn propagation_stops_at_walls_and_repair_recovers_the_bed() {
    let mut g = Garden::default();
    put(&mut g, "crop_seed_decay");
    next(&mut g);
    put(&mut g, "harmony_wood_planks");
    put(&mut g, "harmony_wood_sapling");
    next(&mut g);
    put(&mut g, "crop_seed_flow");
    let mut split = g.clone();
    split.advance(0, 59_999, 0);
    assert_eq!(split.beds().map(|b| b.2), [true, false, false, false]);
    let mut split = Garden::decode(&split.encode()).unwrap();
    split.advance(59_999, 60_000, 0);
    assert_eq!(split.beds().map(|b| b.2), [true, false, false, true]);
    split.advance(60_000, 120_000, 0);
    g.advance(0, 120_000, 0);
    assert_eq!(g, split);
    assert_eq!(g.beds().map(|b| b.2), [true, false, true, true]);
    assert_eq!(g.accepts("harmony_fertilizer"), 0);
    put(&mut g, "cleansing_cloth");
    g.edit("unload", &["repair_paste_infused", "1"]).unwrap();
    assert!(g.edit("unload", &["repair_paste_infused", "1"]).is_err());
    next(&mut g);
    put(&mut g, "repair_paste_infused");
    g.advance(120_000, 600_000, 0);
    assert_eq!(
        g.stock(),
        vec![
            ("harmony_wood_log".into(), 3),
            ("glass".into(), 1),
            ("sulfur".into(), 1),
            ("organic_waste".into(), 5)
        ]
    );
    assert!(Garden::decode(&g.encode()[..54]).is_err());
}

#[test]
fn total_decay_pauses_until_a_plot_is_recovered() {
    let mut g = Garden::default();
    put(&mut g, "crop_seed_decay");
    g.advance(0, u64::MAX, 0);
    assert_eq!(g.beds()[0].1, 480);
    assert_eq!(g.delay_ms(0), None);
    put(&mut g, "harmony_wood_planks");
    put(&mut g, "organic_waste");
    put(&mut g, "harmony_fertilizer");
    assert_eq!(g.beds()[0].1, 360);
    g.advance(0, 360_000, 0);
    assert_eq!(g.stock()[0], ("sulfur".into(), 1));
}

#[test]
fn full_compost_output_retains_one_harvest_until_space_returns() {
    let mut g = Garden::default();
    for _ in 0..33 {
        put(&mut g, "crop_seed_rigid");
        g.advance(0, 600_000, 0);
    }
    assert_eq!(g.accepts("crop_seed_blaze"), 0);
    assert_eq!(g.stock()[0].1, 32);
    g.edit("unload", &["organic_waste", "2"]).unwrap();
    assert_eq!(g.stock()[0].1, 33);
    assert_eq!(g.stock()[1].1, 64);
    put(&mut g, "crop_seed_blaze");
    g.edit("unload", &["organic_waste", "2"]).unwrap();
    g.advance(0, 600_000, 0);
    assert!(g.stock().contains(&("coal".into(), 1)));
}
