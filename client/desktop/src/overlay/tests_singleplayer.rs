//! 旧单机在本机执行指令、推世界的测试，仍开旧单机。这些代码（`exec*.rs` 和本机模拟）随旧单机
//! 删除（#3352），本文件整个一起删。帮手 [`rig`] 另给三处模块内测试用：地图生物、远处补图、暂停时钟。

use super::tests::say;
use super::Overlay;
use crate::{gameui::GameUi, survival::Mode};
use mw_chat::Submitted;
use mw_play::{DamageSource, FurnaceStack, VoxelGame, FURNACE_FUEL_SLOT};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_ui::Settings;
use mw_world::{BlockPos, BlockRegistry, Coord};

mod edit;

pub(super) fn rig() -> (Overlay, VoxelGame, GameUi) {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let game = VoxelGame::new(7, cfg).unwrap();
    let ui = GameUi::new(Settings::default()).unwrap();
    (Overlay::new(None), game, ui)
}

fn advance_to_ms(game: &mut mw_play::VoxelGame, target_ms: u64) {
    while game.base_snapshot().now_ms < target_ms {
        let left = target_ms - game.base_snapshot().now_ms;
        let dt = if left >= 500 {
            0.5
        } else if left >= 100 {
            0.1
        } else {
            0.001
        };
        game.frame(&FrameInput::default(), dt);
    }
}

#[test]
fn tp_home_waypoints_speed_time_and_info() {
    let (mut o, mut g, mut u) = rig();
    assert!(say(&mut o, &mut g, &mut u, "/home").contains("/sethome"));
    say(&mut o, &mut g, &mut u, "/sethome");
    assert!(o.waypoints.home.is_some());
    for line in [
        "/tp 10 70 20",
        "/time set midnight",
        "/speed 3",
        "/weather rain",
    ] {
        assert!(
            say(&mut o, &mut g, &mut u, line).contains("/cheats on"),
            "{line}"
        );
    }
    assert!(!g.teleporting() && g.speed_scale() == 1.0);
    let help = say(&mut o, &mut g, &mut u, "/help");
    assert!(help.contains("/pos") && !help.contains("/gamemode") && !help.contains("/tp"));
    assert!(say(&mut o, &mut g, &mut u, "/help tp").contains("没有命令"));
    o.chat.restrict_privileged = true;
    o.chat.open("/ti");
    assert!(o.chat.key(mw_chat::ChatKey::Tab).is_none());
    assert_eq!(o.chat.line.text(), "/ti", "受限时补全不列出 /time");
    o.chat.restrict_privileged = false;
    say(&mut o, &mut g, &mut u, "/cheats on");
    say(&mut o, &mut g, &mut u, "/tp 10 70 20");
    assert!(g.teleporting());
    say(&mut o, &mut g, &mut u, "/waypoint add Iron Cave");
    assert!(o.waypoints.find("iron cave").is_some());
    assert!(say(&mut o, &mut g, &mut u, "/wp list").contains("Iron Cave"));
    assert!(say(&mut o, &mut g, &mut u, "/tp nowhere").contains("没有"));
    say(&mut o, &mut g, &mut u, "/tp Iron Cave");
    assert!(say(&mut o, &mut g, &mut u, "/waypoint remove iron cave").contains("已删除"));
    say(&mut o, &mut g, &mut u, "/speed 3");
    assert_eq!(g.speed_scale(), 3.0);
    say(&mut o, &mut g, &mut u, "/time set midnight");
    assert_eq!(o.clock.text(), "00:00");
    assert!(say(&mut o, &mut g, &mut u, "/time query").contains("夜晚"));
    assert!(say(&mut o, &mut g, &mut u, "/seed").contains('7'));
    assert!(say(&mut o, &mut g, &mut u, "/pos").contains("位置"));
    assert!(say(&mut o, &mut g, &mut u, "/spawn").contains("已传送"));
    assert!(say(&mut o, &mut g, &mut u, "/bogus").contains("未知命令"));
    assert!(say(&mut o, &mut g, &mut u, "/help tp").contains("/tp"));
    o.submit(Submitted::Say("hi".into()), &mut g, &mut u);
    assert!(o.chat.log.recent(1, 0)[0].text.contains("hi"));
    say(&mut o, &mut g, &mut u, "/clearchat");
    assert!(o.chat.log.is_empty());
}

#[test]
fn seed_reports_version_and_copies_the_number() {
    let (mut o, mut g, mut u) = rig();
    let reply = say(&mut o, &mut g, &mut u, "/seed");
    assert!(reply.contains('7'), "{reply}");
    assert!(reply.contains(&format!("生成器版本 {}", g.generator().0)));
    assert!(reply.contains("预设：standard"), "{reply}");
    assert_eq!(o.clipboard.as_deref(), Some("7"));
}

#[test]
fn time_set_day_at_305s_keeps_simulation_and_furnace_unchanged() {
    let (mut o, mut g, mut u) = rig();
    for _ in 0..300 {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let f = g.player().body.pos;
    let at = BlockPos::new(
        f.x.floor() as Coord + 2,
        f.y.floor() as Coord + 3,
        f.z.floor() as Coord,
    );
    let stone = g.registry().lookup("base:stone").unwrap();
    let furnace_block = g.registry().lookup("base:furnace").unwrap();
    g.set_block(at.offset([0, -1, 0]), stone);
    g.set_block(at, furnace_block);
    let ore = g.items().id("copper_ore").unwrap().0;
    let coal = g.items().id("coal").unwrap().0;
    // 在 291s 装料，305s 时刚好烧了 14s（4 锭完成、第 5 锭 2000/3000ms、燃料余 18000ms）。
    advance_to_ms(&mut g, 291_000);
    let furnace = g.furnace_at(at).unwrap();
    {
        let mut guard = furnace.write().unwrap();
        guard.set_slot(0, Some(FurnaceStack::new(mw_items::ItemId(ore), 64)), 64);
        guard.set_slot(
            FURNACE_FUEL_SLOT,
            Some(FurnaceStack::new(mw_items::ItemId(coal), 4)),
            64,
        );
    }
    advance_to_ms(&mut g, 305_000);
    let now_before = g.base_snapshot().now_ms;
    let furnace_before = furnace.read().unwrap().clone();
    #[cfg(feature = "factory")]
    let prod_before = g.production_snapshot();
    assert_eq!(now_before, 305_000);
    assert_eq!(
        (furnace_before.progress_ms, furnace_before.fuel_left_ms),
        (2_000, 18_000)
    );
    assert_eq!(furnace_before.output.map(|s| s.count), Some(4));
    say(&mut o, &mut g, &mut u, "/cheats on");
    say(&mut o, &mut g, &mut u, "/time set day");
    assert_eq!(g.base_snapshot().now_ms, now_before);
    assert_eq!(*furnace.read().unwrap(), furnace_before);
    #[cfg(feature = "factory")]
    assert_eq!(g.production_snapshot(), prod_before);
}

#[test]
fn gamemode_separates_inventories_and_protects_creative_mode() {
    let (mut o, mut g, mut u) = rig();
    say(&mut o, &mut g, &mut u, "/cheats on");
    say(&mut o, &mut g, &mut u, "/give stone 7");
    let stone_id = g.items().id("stone").unwrap();
    assert_eq!(u.player().inv.count(stone_id), 7);
    g.restore_hunger("standard 3");

    say(&mut o, &mut g, &mut u, "/gamemode creative");
    assert_eq!(u.mode(), Mode::Creative);
    assert_eq!(
        u.player().inv.count(stone_id),
        0,
        "切到创造应切换到独立背包"
    );
    say(&mut o, &mut g, &mut u, "/clear");
    u.with_survival(|s| {
        g.frame_with(&FrameInput::default(), 0.016, s);
    });
    assert!(g.apply_damage(DamageSource::Fall, 50).is_none());
    assert_eq!(g.vitals_view().health, g.vitals_view().max_health);
    assert_eq!(g.hunger_view().bar, g.hunger_view().max);

    say(&mut o, &mut g, &mut u, "/cheats off");
    say(&mut o, &mut g, &mut u, "/gamemode survival");
    assert_eq!(u.mode(), Mode::Survival);
    assert_eq!(u.player().inv.count(stone_id), 7, "切回生存应恢复生存背包");
    assert!(!g.player().body.can_fly);
    assert!(say(&mut o, &mut g, &mut u, "/gamemode creative").contains("/cheats on"));
}
