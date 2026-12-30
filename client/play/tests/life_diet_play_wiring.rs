//! `mw-play` 生命、饮食与床铺接线集成测试：强度预设/营养视图、体征与状态效果同步及异常拒收、
//! 远坐标 64 位 `Coord` 联机进食与床铺重生、低饱食告警及步长无关确定性。

mod kit;

use mw_diet::{Category, Intensity};
use mw_items::{ItemRegistry, ItemStack, PlayerInv};
use mw_mod_diet::PlayerDiet;
use mw_play::{
    default_items, level_key, level_of, DamageSource, Mode, PackConfig, RemoteCmd, Survival,
    VoxelGame, EAT_MS,
};
use mw_player::FrameInput;
use mw_scene::voxel::models::Models;
use mw_vitals::StatusKind;
use mw_world::walk::walk_boxes;
use mw_world::{
    coord, BlockPos, BlockRegistry, Chunk, ChunkPos, ChunkSource, Coord, LocalPos, World,
};
use std::sync::Arc;

const FAR_X: Coord = coord(1_000_000_000);
const FAR_Z: Coord = coord(-1_000_000_000);
const FAR_Y: Coord = coord(16);

struct Pending;
impl ChunkSource for Pending {
    fn generate(&self, _: ChunkPos) -> Chunk {
        panic!("test installs remote chunks directly")
    }
    fn try_generate(&self, _: ChunkPos) -> Option<Chunk> {
        None
    }
    fn deferred(&self) -> bool {
        true
    }
}

fn open_far_remote() -> VoxelGame {
    let src = Arc::new(Pending);
    let mut g = VoxelGame::open_remote(
        &Models::default(),
        src,
        glam::Vec3::ZERO,
        kit::cfg_single(),
        PackConfig::default(),
    )
    .expect("open_remote");
    let (sx, sz) = ((FAR_X + 2) as f64 + 0.5, (FAR_Z + 4) as f64 + 0.5);
    g.apply_remote_spawn([sx, FAR_Y as f64, sz]);
    let stone = g.registry().lookup("base:stone").unwrap();
    let o = BlockPos::new(FAR_X, FAR_Y, FAR_Z).chunk();
    for (dx, dz) in (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, z))) {
        let mut floor = Chunk::default();
        for i in 0..256u16 {
            floor.set(LocalPos::new((i % 16) as u8, 15, (i / 16) as u8), stone);
        }
        g.apply_remote_chunk(ChunkPos::new(o.x + dx, 0, o.z + dz), floor);
        g.apply_remote_chunk(ChunkPos::new(o.x + dx, 1, o.z + dz), Chunk::default());
    }
    let _ = g.frame(&FrameInput::default(), 0.05);
    assert!(g.remote_ready());
    g
}

fn aim(g: &mut VoxelGame, p: BlockPos) {
    let c = glam::DVec3::new(p.x as f64 + 0.5, p.y as f64 + 0.5, p.z as f64 + 0.5);
    let to = (c - g.player().camera().eye).as_vec3();
    g.player_mut().look.yaw = to.x.atan2(-to.z);
    g.player_mut().look.pitch = to.y.atan2(to.x.hypot(to.z));
}

fn pick_food(items: &ItemRegistry) -> mw_items::ItemId {
    items
        .id("bread")
        .or_else(|| items.ids().find(|&id| items.get(id).food.is_some()))
        .expect("catalog food")
}

fn use_hold() -> FrameInput {
    FrameInput {
        use_held: true,
        ..Default::default()
    }
}

fn eat_count(g: &mut VoxelGame) -> usize {
    g.remote_use_cmds()
        .iter()
        .filter(|c| matches!(c, RemoteCmd::Eat { slot: 0 }))
        .count()
}

fn hold_food_steps(steps: &[f32]) -> (usize, f32, u8, u32) {
    let (mut g, (items, _)) = (open_far_remote(), default_items().unwrap());
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv.set(0, Some(ItemStack::new(pick_food(&items), 4)));
    let (mut s, hold) = (surv(&mut inv, &items, Mode::Survival), use_hold());
    let eats = steps
        .iter()
        .map(|&dt| {
            let _ = g.frame_with(&hold, dt, &mut s);
            eat_count(&mut g)
        })
        .sum();
    let hv = g.hunger_view();
    (eats, hv.eating, hv.bar, hv.saturation)
}

fn surv<'a>(inv: &'a mut PlayerInv, items: &'a ItemRegistry, mode: Mode) -> Survival<'a> {
    Survival { inv, items, mode }
}

#[test]
fn diet_intensity_nutrition_vitals_and_corrupt_status_rejection() {
    let mut g = kit::blank_remote(&Models::default());
    assert_eq!(g.diet(), Intensity::Standard);
    assert_eq!(
        level_of(level_key(Intensity::Standard)),
        Some(Intensity::Standard)
    );
    assert_eq!(level_of("unknown_level"), None);
    assert!(!g.set_diet(Intensity::Strict, false));
    assert_eq!(
        (g.diet(), g.hunger_view().bar, g.hunger_view().max),
        (Intensity::Standard, 20, 20)
    );
    assert_eq!(g.vitals_text(), "20 15000");

    let mut diet = PlayerDiet::fresh();
    assert!(diet.eat_food("base:bread", 4, 2_000, true, &[Category::Grain]));
    assert!(diet.eat_food("base:berry", 2, 1_000, true, &[Category::Produce]));
    assert!(diet.eat_food("base:potion_swift", 0, 0, true, &[]));
    let sc = StatusKind::Speed.code();
    let dt = diet.text();
    let st = format!(
        "16 9000\n{dt}\neffect {sc} 1 4000\neffect 250 0 1000\neffect {sc} 0 0\neffect {sc} 0 1000 x"
    );
    g.apply_remote_status(&st);
    assert_eq!((g.vitals_view().health, g.vitals_view().air_ms), (16, 9000));
    let nut = g.nutrition();
    assert!(
        nut.bar == diet.bar() && nut.variety >= 2 && (nut.nutrients[0] > 0 || nut.nutrients[1] > 0)
    );
    let eff = &g.status_effects_view();
    assert_eq!(eff.len(), 1);
    assert_eq!(
        (eff[0].code, eff[0].amplifier, eff[0].remaining_ms),
        (sc, 1, 4000)
    );

    let (prev_v, prev_bar) = (g.vitals_text(), g.hunger_view().bar);
    for bad in ["", "   ", "nonsense", "0 5"] {
        g.restore_vitals(bad);
        assert_eq!(g.vitals_text(), prev_v, "{bad}");
    }
    g.apply_remote_status("");
    g.apply_remote_status("nonsense\nnot_a_diet");
    assert_eq!((g.vitals_text(), g.hunger_view().bar), (prev_v, prev_bar));
    assert!(g.apply_damage(DamageSource::Command, 6).is_some());
    assert_eq!((g.vitals_view().health, g.heal(3)), (10, 3));
    assert_eq!(g.vitals_text(), "13 9000");
}

#[test]
fn remote_eating_rejects_non_food_creative_stuffed_and_cancelled_hold() {
    let mut g = open_far_remote();
    let (items, _) = default_items().unwrap();
    let (food, stone) = (pick_food(&items), items.id("stone").expect("stone"));
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let (hold, steps) = (use_hold(), (EAT_MS / 50) + 4);
    let mut s = surv(&mut inv, &items, Mode::Survival);

    s.inv.inv.set(0, Some(ItemStack::new(stone, 2)));
    for _ in 0..steps {
        let _ = g.frame_with(&hold, 0.05, &mut s);
        assert!(g.remote_use_cmds().is_empty());
    }
    s.inv.inv.set(0, Some(ItemStack::new(food, 2)));
    s.mode = Mode::Creative;
    for _ in 0..steps {
        let _ = g.frame_with(&hold, 0.05, &mut s);
        assert!(g.remote_use_cmds().is_empty());
    }
    s.mode = Mode::Survival;
    let mut full = PlayerDiet::fresh();
    assert!(full.eat_food("base:bread", 4, 20_000, false, &[Category::Grain]));
    g.apply_remote_status(&format!("20 15000\n{}", full.text()));
    for _ in 0..steps {
        let _ = g.frame_with(&hold, 0.05, &mut s);
        assert!(g.remote_use_cmds().is_empty());
    }
    assert_eq!(g.hunger_view().eating, 0.0);

    g.apply_remote_status("20 15000\nstandard 10");
    let _ = g.frame_with(&hold, 0.05, &mut s);
    assert!(g.hunger_view().eating > 0.0);
    let _ = g.frame_with(&FrameInput::default(), 0.05, &mut s);
    assert_eq!(g.hunger_view().eating, 0.0);
    let emitted: usize = (0..steps)
        .map(|_| {
            let _ = g.frame_with(&hold, 0.05, &mut s);
            eat_count(&mut g)
        })
        .sum();
    assert!(emitted >= 1, "持续按住食物应发出 Eat");
}

#[test]
fn bed_sleep_and_respawn_binding_preserve_64bit_far_coord() {
    let mut g = open_far_remote();
    let bed = g.registry().lookup(mw_sandbox::bed::BED_BLOCK).unwrap();
    let stone = g.registry().lookup("base:stone").unwrap();
    let bed_pos = BlockPos::new(FAR_X + 2, FAR_Y, FAR_Z + 2);
    let stone_pos = BlockPos::new(FAR_X + 3, FAR_Y, FAR_Z + 2);
    assert!(g.set_block(bed_pos, bed).is_some() && g.set_block(stone_pos, stone).is_some());

    let btn = FrameInput {
        use_pressed: true,
        ..Default::default()
    };
    aim(&mut g, stone_pos);
    let _ = g.frame(&btn, 0.05);
    assert!(g.remote_use_cmds().is_empty());
    aim(&mut g, bed_pos);
    let _ = g.frame(&btn, 0.05);
    let at = [bed_pos.x, bed_pos.y, bed_pos.z];
    assert_eq!(g.remote_use_cmds(), [RemoteCmd::Sleep { bed: at }]);

    g.bind_bed_respawn(bed_pos);
    let expect = glam::DVec3::new(at[0] as f64 + 0.5, at[1] as f64 + 1.0, at[2] as f64 + 0.5);
    assert_eq!(
        (g.respawn_bed(), g.respawn_point()),
        (Some(bed_pos), expect)
    );
    assert!(!g.respawn());
    let hit = g.apply_damage(DamageSource::Command, 999).unwrap();
    assert!(hit.died && g.vitals_view().dead && g.respawn());
    assert!(!g.vitals_view().dead && g.vitals_view().health == g.vitals_view().max_health);
    assert_eq!(g.respawn_bed(), Some(bed_pos));

    assert!(g.set_block(bed_pos, stone).is_some());
    assert!(g.apply_damage(DamageSource::Command, 999).is_some() && g.respawn());
    assert_eq!(g.respawn_bed(), None);
}

#[test]
fn low_hunger_warnings_step_determinism_and_bed_geometry_isolation() {
    let mut g = open_far_remote();
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = surv(&mut inv, &items, Mode::Survival);
    let sprint = FrameInput {
        sprint_pressed: true,
        ..Default::default()
    };
    g.apply_remote_status("20 15000\nstandard 6");
    let low = mw_play::i18n::tr("play.hunger.low_no_sprint");
    assert!(g.frame_with(&sprint, 0.05, &mut s).notices.contains(&low));
    assert!(!g
        .frame_with(&FrameInput::default(), 0.05, &mut s)
        .notices
        .contains(&low));
    g.apply_remote_status("20 15000\nstandard 0");
    let starve = mw_play::i18n::tr("play.hunger.starving");
    assert!(g
        .frame_with(&FrameInput::default(), 0.05, &mut s)
        .notices
        .contains(&starve));

    let (a, b) = (hold_food_steps(&[0.05; 24]), hold_food_steps(&[0.10; 12]));
    assert_eq!((a.0, a.2, a.3), (b.0, b.2, b.3));
    assert!((a.1 - b.1).abs() < 1e-5, "{a:?} vs {b:?}");

    let reg = g.registry();
    let mut world = World::new();
    let pos_a = BlockPos::new(1_000_000_000_000, 64, -2_000_000_000_000);
    let pos_b = BlockPos::new(pos_a.x + 2, 64, pos_a.z);
    for p in [pos_a, pos_b] {
        world.insert_chunk(p.chunk(), Chunk::default());
        world.set_block(p, reg.lookup(mw_sandbox::bed::BED_BLOCK).unwrap());
        let top = walk_boxes(&world, reg, p)
            .unwrap()
            .iter()
            .map(|bx| bx.max[1])
            .max();
        assert_eq!(top, Some(mw_sandbox::bed::BED_HEIGHT));
    }
    assert_ne!(pos_a, pos_b);
}
