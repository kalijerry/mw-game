use super::*;
use mw_play::disk_for;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_ui::Screen;
use mw_world::{BlockRegistry, Coord};

fn game() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::open(None, 2026, cfg).unwrap();
    for _ in 0..300 {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    g
}

fn count(vui: &mut VoxelUi, key: u32) -> u32 {
    vui.ui.with_survival(|s| s.inv.inv.count(ItemId(key)))
}

#[test]
fn terminal_page_takes_to_the_bag_and_stores_the_held_stack_back() {
    let mut g = game();
    let f = g.player().body.pos;
    let base = BlockPos::new(f.x as Coord + 3, f.y as Coord + 6, f.z as Coord);
    for (dx, name) in [
        (0, "base:vault_rack"),
        (1, "base:vault_line_light"),
        (2, "base:vault_term"),
    ] {
        let b = g.registry().lookup(name).unwrap();
        g.set_block(base.offset([dx, 0, 0]), b);
    }
    g.frame(&FrameInput::default(), 0.016);
    let term = base.offset([2, 0, 0]);
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.open_terminal(&mut g, term);
    assert!(!matches!(vui.ui.ui.screen, Screen::Vault(_)) || vui.terminal.is_some());
    g.vault()
        .unwrap()
        .racks()
        .insert(base, 0, disk_for("vault_disk_1").unwrap())
        .unwrap();
    let key = g.items().id("vault_resonite_dust").unwrap().0;
    assert_eq!(g.vault_put_item(term, key, 200), 200);

    vui.open_terminal(&mut g, term);
    assert!(matches!(vui.ui.ui.screen, Screen::Vault(_)));
    vui.ui
        .with_survival(|s| *s.inv = mw_items::PlayerInv::new());
    let before = count(&mut vui, key);
    let take = UiAction::VaultTake {
        fluid: false,
        key,
        amount: 64,
    };
    vui.vault_action(&mut g, &take);
    assert_eq!(count(&mut vui, key), before + 64, "一组进了背包");
    let Screen::Vault(s) = &vui.ui.ui.screen else {
        panic!("终端页应当还开着")
    };
    assert_eq!(s.rows()[0].count, 136, "页面显示取后的数量");

    vui.ui
        .with_survival(|s| s.inv.inv.set(20, Some(ItemStack::new(ItemId(key), 10))));
    vui.vault_action(&mut g, &UiAction::VaultPut { slot: 20 });
    let Screen::Vault(s) = &vui.ui.ui.screen else {
        panic!()
    };
    assert_eq!(s.rows()[0].count, 146);
    assert_eq!(
        vui.ui.with_survival(|s| s.inv.inv.get(20)),
        None,
        "背包里那一组存走了"
    );
    vui.ui
        .with_survival(|s| s.inv.cursor.0 = Some(ItemStack::new(ItemId(key), 5)));
    vui.vault_action(&mut g, &UiAction::VaultPutCursor { one: true });
    let held = vui.ui.with_survival(|s| s.inv.cursor.0).unwrap();
    assert_eq!(held.count, 4, "右键只存一件");
    vui.vault_action(&mut g, &UiAction::VaultPutCursor { one: false });
    assert_eq!(vui.ui.with_survival(|s| s.inv.cursor.0), None);
    assert_eq!(g.vault_disk_use(term).used, 151);
}

#[test]
fn terminal_page_takes_fluid_into_empty_bucket_with_conservation() {
    let mut g = game();
    let f = g.player().body.pos;
    let base = BlockPos::new(f.x as Coord + 3, f.y as Coord + 6, f.z as Coord);
    for (dx, name) in [
        (0, "base:vault_rack"),
        (1, "base:vault_line_light"),
        (2, "base:vault_term"),
    ] {
        let b = g.registry().lookup(name).unwrap();
        g.set_block(base.offset([dx, 0, 0]), b);
    }
    g.frame(&FrameInput::default(), 0.016);
    let term = base.offset([2, 0, 0]);
    g.vault()
        .unwrap()
        .racks()
        .insert(base, 0, disk_for("vault_disk_fluid_1").unwrap())
        .unwrap();
    let water = (0..256)
        .find(|&k| g.vault_fluid_key(k).as_deref() == Some("water"))
        .expect("water id");
    assert_eq!(g.vault_put_fluid(term, water, 2_500), 2_500);
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.open_terminal(&mut g, term);
    let empty_id = g.items().id(mw_play::EMPTY_BUCKET).unwrap().0;
    let filled_id = g.items().id("bucket_water").unwrap().0;
    let take = |amount| UiAction::VaultTake {
        fluid: true,
        key: water,
        amount,
    };
    // 没空桶时拒绝，液体不动。
    vui.ui
        .with_survival(|s| *s.inv = mw_items::PlayerInv::new());
    vui.vault_action(&mut g, &take(1_000));
    assert!(vui.take_vault_notice().is_some());
    assert_eq!(count(&mut vui, filled_id), 0);
    // 满背包仅留 1 个空桶时，原位替换成满桶且守恒。
    let filler = g.items().id("plank").unwrap();
    vui.ui.with_survival(|s| {
        for slot in 0..s.inv.inv.len() {
            s.inv.inv.set(slot, Some(ItemStack::new(filler, 1)));
        }
        s.inv.selected = 0;
        s.inv.inv.set(0, Some(ItemStack::new(ItemId(empty_id), 1)));
    });
    vui.vault_action(&mut g, &take(500));
    assert!(vui.take_vault_notice().is_some(), "不足一桶应提示");
    vui.vault_action(&mut g, &take(1_000));
    assert_eq!(count(&mut vui, empty_id), 0);
    assert_eq!(count(&mut vui, filled_id), 1);
    let Screen::Vault(s) = &vui.ui.ui.screen else {
        panic!("终端页应当还开着")
    };
    let row = s.rows().iter().find(|r| r.fluid && r.key == water).unwrap();
    assert_eq!(row.count, 1_500);
}
