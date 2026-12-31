//! 炽隙传送门账本、以物易物、浮翼孵化与气泡/间歇泉物流接线集成测试。

use std::collections::BTreeMap;

use mw_world::cinder_barter::*;
use mw_world::cinder_portal_net::*;
use mw_world::cinder_travel::{scale_portal_horizontal, TravelDimension};
use mw_world::*;

const fn pos(x: Coord, y: Coord, z: Coord) -> BlockPos {
    BlockPos::new(x, y, z)
}

const fn frm(origin: BlockPos, axis: PortalAxis, w: Coord, h: Coord) -> PortalFrame {
    PortalFrame {
        origin,
        axis,
        outer_width: w,
        outer_height: h,
    }
}

fn is_corner(f: PortalFrame, p: BlockPos) -> bool {
    let (u, v) = (f.outer_width - 1, f.outer_height - 1);
    [(0, 0), (u, 0), (0, v), (u, v)]
        .into_iter()
        .any(|(a, b)| f.checked_block_at(a, b) == Some(p))
}

#[derive(Default)]
struct MapWorld(BTreeMap<BlockPos, BlockId>);

impl BlockAccess for MapWorld {
    fn block(&self, p: BlockPos) -> Option<BlockId> {
        Some(self.0.get(&p).copied().unwrap_or(AIR))
    }
}

fn solid(name: &str) -> BlockDef {
    BlockDef {
        name: name.to_string(),
        solid: true,
        opaque: true,
        visible: true,
        textures: [0; 6],
        liquid: false,
        break_ms: 1000,
        usable: false,
        translucent: false,
        waving: false,
        emission: 0,
        emission_color: WHITE,
        link_groups: 0,
        light_filter: 0,
        fluid: None,
        shape: Shape::Full,
        state: None,
        falling: false,
        needs_support: false,
        stacks: false,
        finish: Default::default(),
        body: None,
        hull: None,
        harvest: None,
    }
}

fn fspec(name: &str, texture: u32, class: FluidClass, max_flow: u8, emission: u8) -> FluidSpec {
    let w = class == FluidClass::Water;
    FluidSpec {
        name: name.to_string(),
        texture,
        class,
        max_flow,
        tick_interval: 5,
        infinite: w,
        translucent: w,
        emission,
        light_filter: u8::from(w),
    }
}

#[test]
fn portal_ledger_rebind_contention_and_disconnect() {
    use PortalAxis::{X, Z};
    use PortalFrameError::{CoordOverflow, InvalidSize};
    use TravelDimension::{CinderRift as Cr, Other, Overworld as Ow};
    let mut led = PortalLedger::new();
    assert!(led.is_empty());
    assert!(led.register(Ow, frm(pos(0, 64, 0), X, 4, 4)) == Err(InvalidSize(4, 4)));
    assert!(led.register(Ow, frm(pos(0, Coord::MAX - 2, 0), X, 4, 5)) == Err(CoordOverflow));
    assert!(led.register(Ow, frm(pos(0, 64, Coord::MAX - 1), Z, 4, 5)) == Err(CoordOverflow));

    // 两座主世界门竞争同一座炽隙门，确定性顺序下较小锚点配对成功
    let ow_lo = led.register(Ow, frm(pos(10, 64, 0), X, 5, 6)).unwrap();
    let ow_hi = led.register(Ow, frm(pos(40, 64, 0), Z, 4, 5)).unwrap();
    let cr = led.register(Cr, frm(pos(1, 64, 0), X, 4, 5)).unwrap();
    let other = led.register(Other(3), frm(pos(0, 64, 0), X, 4, 5)).unwrap();
    let link = |l: &PortalLedger, ep| l.get(ep).unwrap().linked;

    // find_nearest 无副作用，不写入 linked 缓存
    assert_eq!(led.find_nearest(Ow, ow_lo.anchor, Cr), Ok(Some(cr)));
    assert_eq!((link(&led, ow_lo), link(&led, cr)), (None, None));
    assert_eq!(led.rebuild_links(), 1);
    assert_eq!((link(&led, ow_lo), link(&led, cr)), (Some(cr), Some(ow_lo)));
    assert_eq!((link(&led, ow_hi), link(&led, other)), (None, None));

    // 同锚点重登记覆盖旧条目并清除对端悬挂引用
    assert_eq!(led.register(Ow, frm(pos(10, 64, 0), X, 5, 6)), Ok(ow_lo));
    assert_eq!(link(&led, cr), None);

    // resolve_pair 命中后将旧对端解绑并建立新双向配对
    assert_eq!(led.resolve_pair(ow_hi, Cr), Ok(Some(cr)));
    assert_eq!(link(&led, cr), Some(ow_hi));
    assert_eq!(led.resolve_pair(ow_lo, Cr), Ok(Some(cr)));
    assert_eq!((link(&led, ow_hi), link(&led, cr)), (None, Some(ow_lo)));

    led.invalidate_all_links();
    assert_eq!((link(&led, ow_lo), link(&led, cr)), (None, None));
}

#[test]
fn portal_frame_z_axis_and_far_coord_boundaries() {
    use TravelDimension::{CinderRift as Cr, Overworld as Ow};
    let min_o = pos(Coord::MIN, Coord::MIN, Coord::MIN);
    let min_f = frm(
        min_o,
        PortalAxis::Z,
        PORTAL_MIN_OUTER_WIDTH,
        PORTAL_MIN_OUTER_HEIGHT,
    );
    assert!(min_f.checked_anchor().is_some());
    assert!(min_f.contains_interior(pos(Coord::MIN, Coord::MIN + 1, Coord::MIN + 1)));
    assert!(validate_portal_frame(min_f, |p| !is_corner(min_f, p), |_| true) == Ok(min_f));

    let bad_f = frm(pos(0, 0, 0), PortalAxis::Z, 2, 5);
    assert!(!bad_f.contains_interior(pos(0, 1, 1)) && bad_f.checked_anchor().is_none());

    let base: Coord = 10_000_000_000_000;
    let ow = (base * 8, -base * 8);
    let cr = scale_portal_horizontal(Ow, Cr, ow.0, ow.1).unwrap();
    assert_eq!(cr, (base, -base));
    assert_eq!(scale_portal_horizontal(Cr, Ow, cr.0, cr.1), Ok(ow));
}

#[test]
fn barter_armor_slots_custom_table_and_conservation() {
    for idx in 0..4 {
        let s = ArmorSlots {
            head_gold: idx == 0,
            chest_gold: idx == 1,
            legs_gold: idx == 2,
            feet_gold: idx == 3,
        };
        assert!(
            s.any_gold() && is_barter_clan_neutral(s, false) && !is_barter_clan_neutral(s, true)
        );
    }
    let ent = |item, weight, min_count, max_count| BarterEntry {
        item,
        weight,
        min_count,
        max_count,
    };
    let custom = [
        ent(BarterItem::Thread, 0, 1, 1),
        ent(BarterItem::QuartzShard, 5, 6, 2),
    ];
    assert_eq!(barter_total_weight(&custom), 5);
    let (mut gold_in, mut items_out) = (0u64, 0u64);
    for roll in 0..64u64 {
        let r = draw_from_table(&custom, 0x51A7, roll).unwrap();
        assert!(r.item == BarterItem::QuartzShard && (2..=6).contains(&r.count));
        gold_in += 1;
        items_out += u64::from(r.count);
    }
    assert!(gold_in == 64 && (128..=384).contains(&items_out));

    let a: Vec<_> = (0..16).map(|i| draw_barter_reward(101, i)).collect();
    let b: Vec<_> = (0..16).map(|i| draw_barter_reward(202, i)).collect();
    assert!(a != b && barter_total_weight(BARTER_TABLE) == 120);
}

#[test]
fn floatwing_multi_cycle_boundaries_and_saturation() {
    use FloatwingStage::{Cracking, Damp, Dry, Hatched};
    use FloatwingStepOutcome::{AlreadyHatched, Hatched as Done, StageChanged, Unchanged};
    let sc = |from, to| StageChanged { from, to };
    let d = FLOATWING_STAGE_DURATION_TICKS;
    let mut s = FloatwingHatchState::new();
    assert!(s.step(false, 0) == Unchanged && s.total_ticks() == 0);
    assert!(s.step(true, d - 1) == Unchanged && s.stage() == Dry);
    assert_eq!(s.step(true, 1), sc(Dry, Damp));
    assert!(s.step(true, d - 1) == Unchanged && s.stage() == Damp);
    assert_eq!(s.step(true, 1), sc(Damp, Cracking));
    assert_eq!(s.step(false, 1), sc(Cracking, Damp));
    assert!(s.step(false, u64::MAX) == sc(Damp, Dry) && s.total_ticks() == 0);

    let (mut fine, mut coarse) = (FloatwingHatchState::new(), FloatwingHatchState::new());
    for (wet, dt) in [(true, 5_000u64), (false, 1_500), (true, 8_499)] {
        coarse.step(wet, dt);
        (0..dt).for_each(|_| {
            fine.step(wet, 1);
        });
    }
    let total = FLOATWING_TOTAL_HATCH_TICKS;
    assert!(fine == coarse && fine.total_ticks() == total - 1 && fine.stage() == Cracking);
    assert!(
        fine.step(true, u64::MAX) == Done && fine.total_ticks() == total && fine.stage() == Hatched
    );
    assert_eq!(fine.step(false, u64::MAX), AlreadyHatched);
}

#[test]
fn bubble_logistics_geyser_boundaries_and_step_determinism() {
    let mut reg = Registry::new();
    let water = reg
        .register_fluid(fspec(WATER_BLOCK, 1, FluidClass::Water, 7, 0))
        .unwrap();
    let lava = reg
        .register_fluid(fspec("base:lava", 2, FluidClass::Lava, 4, 15))
        .unwrap();
    let (wsrc, wflow) = (
        reg.fluid_block(water, 8).unwrap(),
        reg.fluid_block(water, 3).unwrap(),
    );
    let lsrc = reg.fluid_block(lava, 8).unwrap();
    let soul = reg.register(solid(SOUL_BASE_BLOCKS[0])).unwrap();
    let magma = reg.register(solid(MAGMA_BLOCK)).unwrap();
    let sulfur = reg.register(solid(DENSE_SULFUR_BLOCK)).unwrap();
    let stone = reg.register(solid("base:stone")).unwrap();

    let mut w = MapWorld::default();
    let far = pos(Coord::MAX, 64, Coord::MIN);
    w.0.extend([
        (far, stone),
        (pos(far.x, 65, far.z), wsrc),
        (pos(far.x, 66, far.z), wsrc),
    ]);
    assert!(bubble_column_at(&w, &reg, far).is_none());
    assert!(bubble_column_at(&w, &reg, pos(far.x, 66, far.z)).is_none());

    let sb = pos(far.x - 2, 64, far.z + 2);
    w.0.extend([
        (sb, soul),
        (pos(sb.x, 65, sb.z), wflow),
        (pos(sb.x, 66, sb.z), wsrc),
    ]);
    assert!(bubble_column_at(&w, &reg, pos(sb.x, 66, sb.z)).is_none());

    // 速度推进：非有限输入保护、分片一致与目标值钳位
    let st = bubble_step_velocity;
    assert!(st(1.0, BubbleKind::Up, 0.0) == 1.0 && st(1.0, BubbleKind::Up, -0.5) == 1.0);
    assert!(
        st(f32::NAN, BubbleKind::Up, 0.1).is_nan() && st(1.0, BubbleKind::Up, f32::INFINITY) == 1.0
    );
    let sliced = (0..10).fold(0.0f32, |v, _| st(v, BubbleKind::Up, 0.01));
    let single = st(0.0, BubbleKind::Up, 0.1);
    assert!((sliced - single).abs() < 1e-4 && (single - BUBBLE_VERTICAL_ACCEL * 0.1).abs() < 1e-4);
    assert!(st(BUBBLE_UP_SPEED + 5.0, BubbleKind::Up, 1.0) == BUBBLE_UP_SPEED);
    assert!(st(BUBBLE_DOWN_SPEED - 5.0, BubbleKind::Down, 1.0) == BUBBLE_DOWN_SPEED);
    assert!(bubble_contact_effect(BubbleKind::Down, false).burn_damage == MAGMA_BURN_DAMAGE);

    // 间歇泉：无热源、零水深、流动水截断、周期窗口与极端坐标
    assert!(geyser_state_at(&w, &reg, far, 0).is_none());
    let g = pos(Coord::MIN, 50, Coord::MAX);
    w.0.extend([(g, sulfur), (pos(g.x, 49, g.z), magma)]);
    let dry = geyser_state_at(&w, &reg, g, 0).unwrap();
    assert!(
        dry.mode == GeyserMode::Periodic
            && !dry.erupting
            && dry.lift_height == 0
            && !dry.emits_toxic_gas
    );

    w.0.extend([
        (pos(g.x, 51, g.z), wsrc),
        (pos(g.x, 52, g.z), wflow),
        (pos(g.x, 53, g.z), wsrc),
    ]);
    let cut = geyser_state_at(&w, &reg, g, GEYSER_ERUPT_DURATION_MS - 1).unwrap();
    assert!(cut.water_depth == 1 && cut.erupting && cut.lift_height == geyser_lift_height(1));
    let paused = geyser_state_at(&w, &reg, g, GEYSER_PERIOD_MS - 1).unwrap();
    assert!(!paused.erupting && paused.lift_height == 0);

    w.0.insert(pos(g.x, 49, g.z), lsrc);
    for dy in 1..=(GEYSER_MAX_WATER_DEPTH as Coord + 1) {
        w.0.insert(pos(g.x, 50 + dy, g.z), wsrc);
    }
    let cont = geyser_state_at(&w, &reg, g, GEYSER_PERIOD_MS - 1).unwrap();
    assert!(cont.mode == GeyserMode::Continuous && cont.water_depth == GEYSER_MAX_WATER_DEPTH);
    assert!(cont.lift_height == GEYSER_MAX_LIFT_HEIGHT);
}
