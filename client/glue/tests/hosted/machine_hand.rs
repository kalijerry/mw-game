//! 手持工具和机器对着机器的右键：切面、复制设置、原地换档。
use super::machine_kit::{click, order, place, window, CONFIGURE, INSERT};
use super::world;

/// 手里拿流向扳手、没复制过设置时，右键点到的面换一种进出；潜行复制后右键粘到别处。
#[test]
fn the_flow_wrench_turns_the_clicked_face_and_copies_it() {
    let mut w = world(7);
    let b = &mut w.bench;
    let at = place(b, [1, 0, -1], "base:crusher");
    b.hold("flow_tool", 1).unwrap();
    // 从斜上方点顶面（面号 2）。
    b.aim([1.5, 0.99, -0.5]);
    assert_eq!(click(b, false), None, "扳手切面时不开窗口");
    assert_eq!(window(b, at).faces, 1 << 4);
    b.beats_until("画面读得到改过的面", 100, |b| {
        let shown = b.game.face_marks();
        let shown: Vec<_> = shown.iter().map(|m| (m.cell, m.faces)).collect();
        shown == [([at.x, at.y, at.z], 1 << 4)]
    })
    .unwrap();
    click(b, true);
    order(b, at, CONFIGURE, "faces:0", 1);
    assert_eq!(window(b, at).faces, 0);
    click(b, false);
    assert_eq!(window(b, at).faces, 1 << 4, "粘贴带回各面设置");
}

/// 手持更高档的同种机器右键旧机器：原地换上，料和面设置都在，旧机器回背包。
#[test]
fn a_higher_tier_in_hand_replaces_the_machine_and_keeps_its_contents() {
    let mut w = world(7);
    let b = &mut w.bench;
    let at = place(b, [1, 0, -1], "base:crusher");
    b.hold("copper_ore", 3).unwrap();
    order(b, at, INSERT, "copper_ore", 3);
    order(b, at, CONFIGURE, "faces:16", 1);
    b.hold("crusher_t2", 1).unwrap();
    b.aim([1.5, 0.99, -0.5]);
    assert_eq!(click(b, false), None);
    let t2 = b.block_id("base:crusher_t2");
    b.until("换上高一档", |b| b.game.block(at) == Some(t2))
        .unwrap();
    let kept = window(b, at);
    let ore: u32 = kept
        .inputs
        .iter()
        .filter(|(k, _)| k == "copper_ore")
        .map(|(_, n)| *n)
        .sum();
    assert_eq!((ore, kept.faces), (3, 1 << 4));
    b.until("旧机器回背包", |b| {
        (b.count("crusher"), b.count("crusher_t2")) == (1, 0)
    })
    .unwrap();
}
