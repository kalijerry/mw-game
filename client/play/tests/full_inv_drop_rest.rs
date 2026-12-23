//! 满背包站在掉落物吸附范围内时，普通世界与大环上的掉落物不被拉起悬停抖动 (#3232)。
mod actions_kit;
mod kit;

use actions_kit::Rig;
use kit::open_seeded as open;
use mw_items::{ItemStack, PlayerInv};
use mw_mod_drops::{DropLocation, DEFAULT_DIM};
use mw_play::{default_items, Mode, RingPlan, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry, Coord, AIR};

const DT: f32 = 1.0 / 60.0;

fn run(game: &mut VoxelGame, s: &mut Survival, input: &FrameInput, frames: u32) {
    for _ in 0..frames {
        game.frame_with(input, DT, s);
    }
}

fn fill_inv_with_stone(inv: &mut PlayerInv, items: &mw_items::ItemRegistry) {
    let stone = items.id("stone").unwrap();
    let max = items.max_stack(stone);
    for slot in 0..inv.inv.slots().len() {
        inv.inv.set(slot, Some(ItemStack::new(stone, max)));
    }
}

fn setup_legacy_ring(
    tag: &str,
) -> (
    std::path::PathBuf,
    VoxelGame,
    mw_space_store::SpaceKey,
    mw_items::ItemRegistry,
    PlayerInv,
) {
    let dir = std::env::temp_dir().join(format!("mw-full-inv-drop-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    fill_inv_with_stone(&mut inv, &items);
    let mut game = open(&dir);
    let dirt = game.registry().lookup("base:dirt").unwrap();
    let rock = game.registry().lookup("base:stone").unwrap();
    let plan = RingPlan {
        center: [0.5, 400.0, 0.5],
        heading: 0.0,
        lap_seconds: 15.0,
        skin: [dirt, dirt, rock],
    };
    let key = game.spawn_legacy_ring(&plan).unwrap();
    game.set_ring_vacuum(key, true).unwrap();
    (dir, game, key, items, inv)
}

#[test]
fn overworld_full_inventory_does_not_hover_nearby_drop() {
    let mut rig = Rig::new(Mode::Survival);
    fill_inv_with_stone(&mut rig.inv, &rig.items);
    let floor_y = (rig.floor.y + 1) as f64;
    let body = rig.game.player().body.pos - glam::DVec3::Y * 0.7;
    let drop_pos = [
        rig.floor.x as f64 + 1.5,
        floor_y + 0.5,
        rig.floor.z as f64 + 0.5,
    ];
    let dist = (glam::DVec3::from_array(drop_pos) - body).length();
    assert!(
        dist > 0.5 && dist < 1.8,
        "掉落物应位于吸附区间 (0.5, 1.8) 内，实测 {dist}"
    );
    rig.game.drop_item(drop_pos, rig.stack("dirt", 1), 64, 0.0);

    // 先等待 1 秒让掉落物落地稳定，再采样后续 2 秒内每帧的位置与速度。
    rig.run(1.0, DT, Mode::Survival);
    let mut ys = Vec::new();
    for _ in 0..120 {
        rig.run(DT, DT, Mode::Survival);
        let d = rig.game.loose_items().next().expect("满背包掉落物不应消失");
        ys.push((d.pos, d.vel));
    }
    let y_min = ys.iter().map(|(p, _)| p[1]).fold(f64::INFINITY, f64::min);
    let y_max = ys
        .iter()
        .map(|(p, _)| p[1])
        .fold(f64::NEG_INFINITY, f64::max);
    let p_last = ys.last().unwrap().0;
    let v_last = ys.last().unwrap().1;
    let dist_last = (glam::DVec3::from_array(p_last) - body).length();
    assert!(
        dist_last > 0.5 && dist_last < 1.8,
        "掉落物仍应处于玩家吸附范围内，实测 {dist_last}"
    );
    assert!(
        (p_last[1] - (floor_y + 0.125)).abs() < 0.03,
        "掉落物应稳停地面 y={}，实测 {}",
        floor_y + 0.125,
        p_last[1]
    );
    assert!(
        y_max - y_min < 0.01,
        "满背包时不应悬停抖动，2 秒 y 区间=[{y_min}, {y_max}]"
    );
    assert!(
        v_last[0].abs() < 0.05 && v_last[1].abs() < 0.05 && v_last[2].abs() < 0.05,
        "掉落物末速度应接近 0，实测 {v_last:?}"
    );
}

#[test]
fn ring_full_inventory_at_pit_edge_does_not_hover_drop() {
    let (dir, mut game, key, items, mut inv) = setup_legacy_ring("pit-edge");
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let idle = FrameInput::default();
    let dirt = game.registry().lookup("base:dirt").unwrap();

    game.return_to_ring_entrance(key).unwrap();
    run(&mut game, &mut s, &idle, 60);
    let (on, feet) = game.on_space().expect("应位于大环内甲板");
    assert_eq!(on, key);

    let below = BlockPos::new(feet.x.floor() as Coord, -1, feet.z.floor() as Coord);
    assert_eq!(game.space_block(key, below), Some(dirt));
    let down = FrameInput {
        mouse_delta: glam::Vec2::new(0.0, 1e5),
        ..idle
    };
    run(&mut game, &mut s, &down, 1);
    let dig = FrameInput {
        attack_held: true,
        ..idle
    };
    for _ in 0..600 {
        run(&mut game, &mut s, &dig, 1);
        if game.space_block(key, below) == Some(AIR) {
            break;
        }
    }
    assert_eq!(game.space_block(key, below), Some(AIR));

    // 不走开，直接站在坑边（距坑底掉落物 < 1.8 格）。
    run(&mut game, &mut s, &idle, 60);
    let (_, inner_now) = game.on_space().expect("应仍位于大环内");
    let eye = inner_now.as_vec3() + glam::Vec3::Y * game.player().body.eye_height;
    let body = eye - glam::Vec3::Y * 0.7;

    let mut samples = Vec::new();
    for _ in 0..120 {
        run(&mut game, &mut s, &idle, 1);
        let d = game.loose_items().next().expect("满背包掉落物不应消失");
        samples.push((d.pos, d.vel));
    }
    let y_min = samples
        .iter()
        .map(|(p, _)| p[1])
        .fold(f64::INFINITY, f64::min);
    let y_max = samples
        .iter()
        .map(|(p, _)| p[1])
        .fold(f64::NEG_INFINITY, f64::max);
    let p_last = samples.last().unwrap().0;
    let v_last = samples.last().unwrap().1;
    let dist_last = (glam::DVec3::from_array(p_last) - body.as_dvec3()).length();
    assert!(
        dist_last < 1.8,
        "测试须保持站在吸附范围内 (< 1.8 格)，实测 {dist_last}"
    );
    assert!(
        (p_last[1] - (-0.875)).abs() < 0.03,
        "大环坑底掉落物应稳停 y=-0.875，实测 {}",
        p_last[1]
    );
    assert!(
        y_max - y_min < 0.01,
        "满背包站坑边不应悬停抖动，2 秒 y 区间=[{y_min}, {y_max}]"
    );
    assert!(
        v_last[0].abs() < 0.05 && v_last[1].abs() < 0.05 && v_last[2].abs() < 0.05,
        "掉落物末速度应接近 0，实测 {v_last:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn partial_room_still_attracts_and_collect_in_space_respects_full_bag() {
    // 普通世界：留 1 个同种半满堆时仍能吸附并拾取。
    let mut rig = Rig::new(Mode::Survival);
    fill_inv_with_stone(&mut rig.inv, &rig.items);
    let dirt_id = rig.id("dirt");
    let max = rig.items.max_stack(dirt_id);
    rig.inv.inv.set(0, Some(rig.stack("dirt", max - 1)));
    let floor_y = (rig.floor.y + 1) as f64;
    let drop_pos = [
        rig.floor.x as f64 + 1.5,
        floor_y + 0.125,
        rig.floor.z as f64 + 0.5,
    ];
    rig.game.drop_item(drop_pos, rig.stack("dirt", 1), 64, 0.0);
    rig.run(1.0, DT, Mode::Survival);
    assert_eq!(rig.count("dirt"), max, "有空余同种容量时应正常吸附并拾取");
    assert_eq!(rig.game.loose_items().count(), 0);

    // 大环：collect_in_space 在满背包时不应拉动 1.0 格外的掉落物；留出空位后应拉动并拾取。
    let (dir, mut game, key, items, mut inv) = setup_legacy_ring("collect-api");
    let loc = DropLocation::in_space(DEFAULT_DIM, key.0);
    let dirt = items.id("dirt").unwrap();
    game.drop_item_in(
        loc.clone(),
        [1.5, 0.125, 0.5],
        ItemStack::new(dirt, 1),
        64,
        0.0,
    );
    let before = game.loose_items_in(&loc).next().unwrap().pos;
    {
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        let got = game.collect_in_space(key, [0.5, 0.125, 0.5], 0.05, &mut s);
        assert!(got.is_empty());
    }
    let after_full = game.loose_items_in(&loc).next().unwrap().pos;
    assert_eq!(
        after_full, before,
        "满背包时 collect_in_space 不应拉动掉落物"
    );

    inv.inv
        .set(0, Some(ItemStack::new(dirt, items.max_stack(dirt) - 1)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let got = game.collect_in_space(key, [0.5, 0.125, 0.5], 0.05, &mut s);
    assert!(got.is_empty(), "距玩家 1.0 格尚未进入拾取半径");
    let after_room = game.loose_items_in(&loc).next().unwrap().pos;
    assert!(
        after_room[0] < before[0],
        "留出容量后 collect_in_space 应正常拉近掉落物：{before:?} -> {after_room:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
