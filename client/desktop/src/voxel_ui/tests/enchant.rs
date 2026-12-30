//! 铭刻附魔界面接本地服务：开窗、铭刻、祛魔都经服务端结算。拒绝原因与整套结算见
//! `client/glue/tests/hosted/survival/enchant.rs`。

use super::*;
use mw_play::EnchantStation;
use mw_ui::enchant_screen::{EnchantCmd, ReforgeMode};
use mw_world::{BlockPos, AIR};

/// 挖天然矿石攒历练，直到至少 `want` 点。
fn earn(b: &mut Stepper, want: u64) {
    b.hold("iron_pick", 1).unwrap();
    let at = b.at(1, -1, 0);
    for _ in 0..40 {
        if b.game.player_progress().xp >= want {
            return;
        }
        b.set([1, -1, 0], "base:ore_iron").unwrap();
        for _ in 0..10 {
            b.frame(FrameInput::default());
        }
        b.aim([1.5, -0.02, 0.5]);
        for _ in 0..2000 {
            if b.game.block(at) == Some(AIR) {
                break;
            }
            b.frame(FrameInput {
                attack_held: true,
                ..Default::default()
            });
        }
        b.settle().unwrap();
        b.beats(5).unwrap();
    }
    panic!("攒不到 {want} 点历练");
}

/// 桌面端每帧把服务端背包装进界面；这里照做。
fn mirror(b: &Stepper, vui: &mut VoxelUi) {
    vui.ui.player_mut().inv = b.inv.inv.clone();
}

fn slot_of(b: &Stepper, key: &str) -> usize {
    let item = b.items.id(key).unwrap();
    (0..36)
        .find(|&i| b.inv.inv.get(i).is_some_and(|s| s.item == item))
        .unwrap()
}

fn entries(b: &Stepper, slot: usize) -> Vec<String> {
    let stack = b.inv.inv.get(slot).unwrap();
    let data = b.items.enchant_data(stack).unwrap();
    data.map(|e| e.entries.iter().map(|e| e.id.clone()).collect())
        .unwrap_or_default()
}

#[test]
fn enchant_ui_opens_inscribes_and_cleanses_through_the_server() {
    let dir = tempfile::tempdir().unwrap();
    let mut b = bench(dir.path());
    earn(&mut b, 40);
    for catalyst in ["fiber", "quartz", "coal", "copper_ingot"] {
        b.hold(catalyst, 8).unwrap();
    }
    b.set([2, 0, 0], "base:inscription_table").unwrap();
    b.beats(10).unwrap();
    let pos: BlockPos = b.at(2, 0, 0);
    let pick = slot_of(&b, "iron_pick");

    let mut vui = VoxelUi::new(&b.game).unwrap();
    vui.local.online = true;
    mirror(&b, &mut vui);
    vui.ui.player_mut().select(pick);
    vui.open_enchant(&b.game, pos, EnchantStation::InscriptionTable);
    assert!(vui.ui.ui.enchant_open());
    let xp = b.game.player_progress().xp;

    vui.apply_enchant(
        &mut b.game,
        EnchantCmd::Inscribe {
            slot: pick as u16,
            route_index: 0,
        },
    );
    b.until("铭刻结算", |b| !entries(b, pick).is_empty())
        .unwrap();
    b.until("扣历练", |b| b.game.player_progress().xp < xp)
        .unwrap();

    // 换成解刻台，净洗掉刚得到的词条。
    let first = entries(&b, pick)[0].clone();
    b.set([2, 0, 0], "base:disenchant_basin").unwrap();
    b.beats(10).unwrap();
    mirror(&b, &mut vui);
    vui.open_enchant(&b.game, pos, EnchantStation::DisenchantBasin);
    vui.apply_enchant(
        &mut b.game,
        EnchantCmd::Cleanse {
            slot: pick as u16,
            entry_id: first.clone(),
        },
    );
    b.until("祛魔结算", |b| !entries(b, pick).contains(&first))
        .unwrap();
}

#[test]
fn online_frame_opens_enchant_station() {
    let dir = tempfile::tempdir().unwrap();
    let mut b = bench(dir.path());
    b.set([2, 0, 0], "base:inscription_table").unwrap();
    b.beats(10).unwrap();
    let pos: BlockPos = b.at(2, 0, 0);

    let mut vui = VoxelUi::new(&b.game).unwrap();
    vui.local.online = true;
    let mut out = b.game.frame(&FrameInput::default(), 0.0);
    out.enchant = Some((pos, EnchantStation::InscriptionTable));
    vui.finish_frame(&mut b.game, out, &FrameInput::default(), 0.0);
    assert!(vui.ui.ui.enchant_open(), "联机时右键铭刻台应正常打开界面");
}

#[test]
fn reforge_pool_mode_shows_live_pool_ranges_and_toggles_locks() {
    let dir = tempfile::tempdir().unwrap();
    let mut b = bench(dir.path());
    b.hold("iron_pick", 1).unwrap();
    let pick = slot_of(&b, "iron_pick");
    let stack = b.inv.inv.get(pick).unwrap();
    let seeded = mw_items::enchant::EnchantData {
        entries: vec![mw_items::enchant::EnchantEntry::new("quick_hand", 1)],
        ..Default::default()
    };
    let enchanted = b.items.with_enchant(stack, Some(&seeded)).unwrap();
    b.inv.inv.set(pick, Some(enchanted));

    b.set([2, 0, 0], "base:fusion_forge").unwrap();
    b.beats(10).unwrap();
    let pos: BlockPos = b.at(2, 0, 0);

    let mut vui = VoxelUi::new(&b.game).unwrap();
    mirror(&b, &mut vui);
    vui.ui.player_mut().select(pick);
    vui.open_enchant(&b.game, pos, EnchantStation::FusionForge);
    vui.apply_enchant(&mut b.game, EnchantCmd::SetReforgeMode(ReforgeMode::Pool));
    vui.apply_enchant(
        &mut b.game,
        EnchantCmd::ToggleReforgeLock("quick_hand".into()),
    );

    let open = vui.enchant.as_ref().unwrap();
    let view = super::super::enchant_view::build_enchant_view(
        &b.game,
        open,
        vui.ui.items(),
        vui.ui.player(),
        vui.ui.mode(),
    );
    assert_eq!(view.locked_affixes, vec!["quick_hand"]);
    let prev = view.reforge_pool_preview.expect("应返回重铸池预览");
    assert_eq!(prev.locked_affixes.len(), 1);
    assert_eq!(prev.locked_affixes[0].id, "quick_hand");
    assert!(!prev.pool.is_empty());
    assert_eq!(prev.pool.first().unwrap().range_start_permille, 0);
    assert_eq!(prev.pool.last().unwrap().range_end_permille, 1000);
    let mut cursor = 0u16;
    for e in &prev.pool {
        assert_eq!(e.range_start_permille, cursor);
        cursor = e.range_end_permille;
    }
    assert_eq!(cursor, 1000);
}
