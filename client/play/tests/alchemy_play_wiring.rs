//! 炼金与注谐在 `mw-play` 层的接线集成测试：
//! 覆盖来源书与 `infusion_needs`、HUD 失稳/通关状态同步、注谐台与仪式祭台拒收、
//! 步长无关确定性及远坐标 64 位 `Coord` 确定性。
#![cfg(feature = "factory")]

use mw_mod_magic::{
    evaluate_magic_victory, AltarView, MagicVictoryInput, MagicVictoryState, TableView, WarpGuard,
    ALTAR_ID, GROW_MIN_FIELD_PCT, INFUSION_RECIPES, TABLE_ID, VICTORY_HIGH_RITUAL_COUNT,
    VICTORY_LIFE_CORE_TIER, VICTORY_MIN_MILESTONES, VICTORY_MIN_SURVEYED_ZONES, WARP_STOP_AT,
    WARP_WARN_AT,
};
use mw_play::magic_hud::{MagicHudState, MagicWarpSeverity};
use mw_runtime::{sites::SiteViews, BlockPos, CommandError, RawCmd, Receipt, World, WorldConfig};
use mw_world::{coord, Coord};

const FAR_X: Coord = coord(1_000_000_000);
const FAR_Y: Coord = coord(64);
const FAR_Z: Coord = coord(-1_000_000_000);

fn build_world() -> World {
    mw_packs::pack_sites()
        .modules
        .build(WorldConfig::default())
        .unwrap()
}

fn send(
    world: &mut World,
    target: &str,
    player: u64,
    op: u64,
    text: &str,
) -> Result<Receipt, CommandError> {
    let expected_revision = world.revision(target).unwrap();
    world.submit(RawCmd {
        player,
        op,
        expected_revision,
        target: target.into(),
        payload: text.as_bytes().to_vec(),
    })
}

fn cmd_at(op: &str, pos: [Coord; 3], args: &str) -> String {
    if args.is_empty() {
        format!("{op} {} {} {}", pos[0], pos[1], pos[2])
    } else {
        format!("{op} {} {} {} {args}", pos[0], pos[1], pos[2])
    }
}

fn run_infusion(steps: &[u64]) -> TableView {
    let mut world = build_world();
    let pos = [FAR_X, FAR_Y, FAR_Z];
    let mut op = 1u64;
    let mut exec = |w: &mut World, player: u64, verb: &str, args: &str| {
        let out = send(w, TABLE_ID, player, op, &cmd_at(verb, pos, args)).unwrap();
        op += 1;
        out
    };
    exec(&mut world, 1, "place", "2");
    exec(&mut world, 1, "store", "quartz 1");
    exec(&mut world, 2, "store", "glass 2");
    exec(&mut world, 1, "infuse", "resonance_crystal");
    exec(&mut world, 2, "fill", "tough 10");
    for &dt in steps {
        world.advance(dt).unwrap();
    }
    exec(&mut world, 2, "fill", "cast 10");
    for &dt in steps {
        world.advance(dt).unwrap();
    }
    let (_, views) = world.snapshot::<SiteViews<TableView>>().unwrap();
    views
        .get(&BlockPos::new(pos[0], pos[1], pos[2]))
        .unwrap()
        .as_ref()
        .clone()
}

fn run_altar(steps: &[u64]) -> AltarView {
    let mut world = build_world();
    let pos = [FAR_X + 20, FAR_Y, FAR_Z - 15];
    let mut op = 1u64;
    let mut exec = |w: &mut World, player: u64, verb: &str, args: &str| {
        let out = send(w, ALTAR_ID, player, op, &cmd_at(verb, pos, args)).unwrap();
        op += 1;
        out
    };
    exec(&mut world, 1, "place", "");
    exec(&mut world, 1, "plants", "4 10");
    exec(&mut world, 1, "offer", "base:quartz 2");
    for &dt in steps {
        world.advance(dt).unwrap();
    }
    exec(
        &mut world,
        1,
        "preview",
        "base:ritual_growth 20 base:quartz 1",
    );
    exec(
        &mut world,
        2,
        "launch",
        "base:ritual_growth 3 2 20 base:quartz 1",
    );
    let (_, views) = world.snapshot::<SiteViews<AltarView>>().unwrap();
    views
        .get(&BlockPos::new(pos[0], pos[1], pos[2]))
        .unwrap()
        .as_ref()
        .clone()
}

#[test]
fn infusion_needs_and_source_book_wire_all_recipes() {
    let (items, recipes) = mw_play::default_items().unwrap();
    let book = mw_play::source_book(&items, &recipes);
    assert!(!INFUSION_RECIPES.is_empty());
    for r in INFUSION_RECIPES {
        let ways = book.of(r.id);
        assert!(
            ways.iter().any(|w| w.note == "ui.source.infusion"),
            "{}",
            r.id
        );
    }
    // 未知配方返回 None，缺料或主材/副材不符时返回配方要求。
    assert_eq!(mw_play::infusion_needs("no_such_recipe", &[]), None);
    let empty = mw_play::infusion_needs("resonance_crystal", &[]);
    assert_eq!(empty, Some(("quartz", &[("glass", 2)][..])));
    let wrong_main = vec!["glass".into(), "quartz".into(), "glass".into()];
    assert!(mw_play::infusion_needs("resonance_crystal", &wrong_main).is_some());
    let matched = vec!["quartz".into(), "glass".into(), "glass".into()];
    assert_eq!(mw_play::infusion_needs("resonance_crystal", &matched), None);
    // 副材顺序无关。
    let alloy_ok = vec![
        "ingot_steel".into(),
        "glass".into(),
        "resonance_crystal".into(),
        "glass".into(),
        "resonance_crystal".into(),
    ];
    assert_eq!(
        mw_play::infusion_needs("harmony_alloy_ingot", &alloy_ok),
        None
    );
}

#[test]
fn magic_hud_mirrors_warp_recovery_and_single_victory_popup() {
    let mut hud = MagicHudState::default();
    assert!(!hud.active());
    hud.apply_field_pct(GROW_MIN_FIELD_PCT.saturating_sub(1).min(100) as u8);
    assert!(hud.active() && hud.field_low());
    hud.apply_field_pct(GROW_MIN_FIELD_PCT.min(100) as u8);
    assert!(!hud.field_low());

    let mut guard = WarpGuard::new();
    hud.apply_warp_view(&guard.view());
    assert_eq!(hud.warp_severity, MagicWarpSeverity::Normal);
    guard.finish_started(WARP_WARN_AT, true, 0).unwrap();
    hud.apply_warp_view(&guard.view());
    assert_eq!(hud.warp_severity, MagicWarpSeverity::Warn);
    assert!(hud.warp_can_start);
    guard
        .finish_started(WARP_STOP_AT - WARP_WARN_AT, true, 0)
        .unwrap();
    hud.apply_warp_view(&guard.view());
    assert_eq!(hud.warp_severity, MagicWarpSeverity::Stop);
    assert!(!hud.warp_can_start);
    guard.stabilize();
    hud.apply_warp_view(&guard.view());
    assert_eq!(hud.warp_severity, MagicWarpSeverity::Normal);
    assert!(hud.warp_can_start);

    let input = MagicVictoryInput {
        core_research_done: 7,
        core_research_total: 7,
        surveyed_zones: VICTORY_MIN_SURVEYED_ZONES,
        crystal_infused: true,
        life_core_tier: VICTORY_LIFE_CORE_TIER,
        high_rituals_done: VICTORY_HIGH_RITUAL_COUNT,
        stable_run_done: true,
        milestones_done: VICTORY_MIN_MILESTONES,
    };
    let report = evaluate_magic_victory(&input);
    let mut vstate = MagicVictoryState::default();
    let _ = vstate.observe(&report, 42_000);
    let snap = vstate.snapshot(report);
    assert!(hud.apply_victory_snapshot(&snap, &input));
    assert_eq!(hud.take_victory_popup().unwrap().settled_at_ms, 42_000);
    assert_eq!(hud.take_victory_popup(), None);
    assert!(!hud.apply_victory_snapshot(&snap, &input));

    let mut seeded = MagicHudState::default();
    seeded.seed_victory_shown(true);
    assert!(!seeded.apply_victory_snapshot(&snap, &input));
    assert_eq!(seeded.take_victory_popup(), None);
}

#[test]
fn infusion_table_rejects_invalid_ops_and_matches_across_steps_at_far_coord() {
    let mut world = build_world();
    let pos = [FAR_X + 3, FAR_Y, FAR_Z - 5];
    let mut op = 1u64;
    let mut exec = |verb: &str, args: &str| {
        let r = send(&mut world, TABLE_ID, 1, op, &cmd_at(verb, pos, args));
        op += 1;
        r
    };
    assert!(exec("place", "4").is_err());
    exec("place", "1").unwrap();
    // 未知物品、超槽位、未知配方、缺料启动、非法谐质与提前收取均须拒收。
    for (verb, args) in [
        ("store", "not_magic_item 1"),
        ("store", "quartz 10"),
        ("infuse", "unknown_recipe"),
        ("infuse", "resonance_crystal"),
        ("fill", "unknown_essence 5"),
        ("collect", ""),
    ] {
        assert!(exec(verb, args).is_err(), "{verb} {args}");
    }

    let single = run_infusion(&[4_000]);
    let split = run_infusion(&[1_000, 1_500, 1_500]);
    assert_eq!(single, split);
    assert_eq!(single.out, vec![("resonance_crystal".to_owned(), 1)]);
    assert!(single.missing.is_none() && single.items.is_empty());
}

#[test]
fn ritual_altar_rejects_bad_input_and_preserves_state_deterministically() {
    let mut world = build_world();
    let pos = [FAR_X + 22, FAR_Y, FAR_Z - 11];
    let mut op = 1u64;
    let mut exec = |verb: &str, args: &str| {
        let r = send(&mut world, ALTAR_ID, 1, op, &cmd_at(verb, pos, args));
        op += 1;
        r
    };
    assert!(exec("place", "extra").is_err());
    exec("place", "").unwrap();
    for (verb, args) in [("store", "ritual_trigger 2"), ("offer", "base:quartz 0")] {
        assert!(exec(verb, args).is_err(), "{verb} {args}");
    }
    // 缺环境储量与供奉物时启动失败且不改动已有库存。
    exec("offer", "base:quartz 1").unwrap();
    assert!(exec("launch", "base:ritual_growth 3 2 20 base:quartz 2").is_err());
    let (_, views) = world.snapshot::<SiteViews<AltarView>>().unwrap();
    let view = views.get(&BlockPos::new(pos[0], pos[1], pos[2])).unwrap();
    assert_eq!(view.launched, 0);
    assert_eq!(view.offerings.get("base:quartz"), Some(&1));

    let single = run_altar(&[10_000]);
    let split = run_altar(&[2_500, 3_500, 4_000]);
    assert_eq!(single, split);
    assert_eq!(single.launched, 1);
    assert_eq!(single.offerings.get("base:quartz"), Some(&1));
}

#[test]
fn warp_guard_codec_and_output_protection_behave_deterministically() {
    let mut guard = WarpGuard::new();
    assert!(guard.on_craft(WARP_STOP_AT, false, 0).is_err());
    assert_eq!(guard.counter(), 0);
    guard.on_craft(WARP_STOP_AT, true, 0).unwrap();
    assert!(!guard.can_start());
    assert!(guard.on_craft(1, true, 0).is_err());
    assert!(guard.finish_started(1, true, 0).is_ok());
    let raw = guard.encode();
    assert_eq!(WarpGuard::decode(&raw).unwrap(), guard);
    assert!(WarpGuard::decode(&raw[..raw.len() - 1]).is_err());
    assert!(WarpGuard::decode(&[0, 0, 0, 0, 0]).is_err());
}
