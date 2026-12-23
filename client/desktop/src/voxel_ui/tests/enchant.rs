//! 铭刻附魔桌面适配层单机集成测试。

use super::*;
use mw_items::ItemStack;
use mw_play::EnchantStation;
use mw_ui::enchant_screen::EnchantCmd;
use mw_world::{BlockPos, BlockRegistry, Coord};

#[test]
fn enchant_ui_opens_previews_inscribes_cleanses_and_reports_rejections() {
    let mut game = game();
    let mut vui = VoxelUi::new(&game).unwrap();
    let body = game.player().body.pos;
    let pos = BlockPos::new(
        body.x.floor() as Coord + 1,
        body.y.floor() as Coord,
        body.z.floor() as Coord,
    );
    let table = game.registry().lookup("base:inscription_table").unwrap();
    let basin = game.registry().lookup("base:disenchant_basin").unwrap();
    assert!(game.set_block(pos, table).is_some());
    game.award_player_xp(200);

    let pick = vui.ui.items().id("iron_pick").unwrap();
    let fiber = vui.ui.items().id("fiber").unwrap();
    let quartz = vui.ui.items().id("quartz").unwrap();
    let coal = vui.ui.items().id("coal").unwrap();
    let copper = vui.ui.items().id("copper_ingot").unwrap();
    vui.ui
        .player_mut()
        .inv
        .set(0, Some(ItemStack::new(pick, 1)));
    vui.ui
        .player_mut()
        .inv
        .set(1, Some(ItemStack::new(fiber, 8)));
    vui.ui
        .player_mut()
        .inv
        .set(2, Some(ItemStack::new(quartz, 8)));
    vui.ui
        .player_mut()
        .inv
        .set(3, Some(ItemStack::new(coal, 8)));
    vui.ui
        .player_mut()
        .inv
        .set(4, Some(ItemStack::new(copper, 8)));
    vui.ui.player_mut().select(0);

    vui.open_enchant(&game, pos, EnchantStation::InscriptionTable);
    assert!(vui.ui.ui.enchant_open());
    let xp_before = game.player_progress().xp;

    vui.apply_enchant(
        &mut game,
        EnchantCmd::Inscribe {
            slot: 0,
            route_index: 0,
        },
    );
    assert!(game.player_progress().xp < xp_before, "铭刻应原子扣除历练");
    let stack = vui.ui.player().inv.get(0).unwrap();
    let ench = vui.ui.items().enchant_data(stack).unwrap().unwrap();
    assert!(!ench.entries.is_empty(), "装备应写入铭刻词条");

    // 在铭刻台上调用祛魔应被原子拒绝且展示拒绝原因。
    let first_id = ench.entries[0].id.clone();
    vui.apply_enchant(
        &mut game,
        EnchantCmd::Cleanse {
            slot: 0,
            entry_id: first_id.clone(),
        },
    );
    assert!(matches!(
        vui.enchant.as_ref().and_then(|o| o.feedback.as_ref()),
        Some((false, _))
    ));

    // 切换至祛魔解刻台方块后，净洗常规词条应原子返还历练并移除词条。
    assert!(game.set_block(pos, basin).is_some());
    vui.open_enchant(&game, pos, EnchantStation::DisenchantBasin);
    vui.apply_enchant(
        &mut game,
        EnchantCmd::Cleanse {
            slot: 0,
            entry_id: first_id,
        },
    );
    assert!(matches!(
        vui.enchant.as_ref().and_then(|o| o.feedback.as_ref()),
        Some((true, _))
    ));
}
