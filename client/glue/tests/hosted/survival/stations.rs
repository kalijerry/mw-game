//! 右键开站点窗口：工作台请求三乘三合成窗口，铭刻设施请求铭刻界面。
use crate::{feet, look_down, world};
use mw_play::{EnchantStation, Survival};
use mw_player::FrameInput;

#[test]
fn right_clicking_a_workbench_asks_for_the_crafting_window() {
    let mut w = world(2026);
    let b = &mut w.bench;
    let below = feet(b).offset([0, -1, 0]);
    let [x, y, z] = [below.x, below.y, below.z];
    let id = b.block_id("base:workbench");
    let line = format!("/setblock {x} {y} {z} base:workbench");
    b.command(line, |b| b.game.block(below) == Some(id))
        .unwrap();
    look_down(b);
    let click = FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    };
    let mut survival = Survival {
        inv: &mut b.inv,
        items: &b.items,
        mode: b.mode,
    };
    let out = b.game.frame_with(&click, 0.05, &mut survival);
    assert!(out.bench, "右键工作台应请求合成窗口");
    assert!(out.opened.is_none());
}

#[test]
fn right_clicking_enchant_stations_asks_for_their_window() {
    for (key, station) in [
        ("base:inscription_table", EnchantStation::InscriptionTable),
        ("base:fusion_forge", EnchantStation::FusionForge),
        ("base:disenchant_basin", EnchantStation::DisenchantBasin),
    ] {
        let mut w = world(2026);
        let b = &mut w.bench;
        let below = feet(b).offset([0, -1, 0]);
        let [x, y, z] = [below.x, below.y, below.z];
        let id = b.block_id(key);
        b.command(format!("/setblock {x} {y} {z} {key}"), |b| {
            b.game.block(below) == Some(id)
        })
        .unwrap();
        look_down(b);
        let click = FrameInput {
            use_pressed: true,
            ..FrameInput::default()
        };
        let mut survival = Survival {
            inv: &mut b.inv,
            items: &b.items,
            mode: b.mode,
        };
        let out = b.game.frame_with(&click, 0.05, &mut survival);
        assert_eq!(out.enchant, Some((below, station)), "右键 {key}");
        assert!(out.opened.is_none() && !out.bench);
    }
}
