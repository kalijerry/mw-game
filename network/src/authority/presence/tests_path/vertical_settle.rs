//! 回归测试（Issue #5116）：身体被方块压住或贴着侧壁容差边缘时，竖直下落 33–53mm 不应被反复拉回悬空。

use super::*;
use mw_player::collide::sweep;
use mw_player::testing::GridView;
use mw_player::{Aabb, PlayerConfig};
use mw_wire::{wire_feet, PullRule};
use mw_world::{BlockPos, Coord};

/// 用多区块夹具支撑更高 y 坐标（例如 57、72）。
fn tall_rig(extra: &[[Coord; 3]], start: [f64; 3]) -> Result<Rig> {
    let mut blocks: Vec<[Coord; 3]> = (-1..=12)
        .flat_map(|x| (-1..=3).map(move |z| [x, 0, z]))
        .collect();
    blocks.extend_from_slice(extra);
    let mut chunks: std::collections::BTreeMap<ChunkPos, Chunk> = Default::default();
    for [x, y, z] in blocks {
        let p = BlockPos::new(x, y, z);
        chunks
            .entry(p.chunk())
            .or_default()
            .set(p.local(), BlockId(1));
    }
    let names = Arc::new(NameTable::from_names(
        ["base:air", "base:stone"].map(String::from).to_vec(),
    ));
    let mut modules = ModuleSet::new();
    modules.add(TerrainModule::new((*names).clone(), chunks));
    let world = modules.build(WorldConfig::default()).unwrap();
    let mut st = AuthorityState::for_test(
        world,
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    );
    let origin = ChunkPos::new(
        (start[0].floor() as Coord).div_euclid(16),
        (start[1].floor() as Coord).div_euclid(16),
        (start[2].floor() as Coord).div_euclid(16),
    );
    st.grants.grant(hash_ticket(&TICKET), ME, 1, origin)?;
    let join = st.update_presence(&TICKET, &DimScope::main(), PlayerMove::default())?;
    let mut rig = Rig {
        st,
        lease: join.lease,
        sequence: 0,
        turn: 0,
    };
    rig.st.presence.0.get_mut(&ME).unwrap().pose.feet = start;
    Ok(rig)
}

fn send_feet(rig: &mut Rig, feet: &[[f64; 3]]) -> Presence {
    let steps = rig.steps(feet);
    rig.send(steps, false)
}

#[test]
fn buried_player_settles_33mm_and_50mm_vertically_without_pullback() -> Result<()> {
    // 复现 #5116 两个实测高度：57.033 -> 57.0001 与 72.05 -> 72.0。
    for (floor_y, from_y, to_y) in [(56, 57.033, 57.0001), (71, 72.05, 72.0)] {
        let from = wire_feet([1.5, from_y, 1.5]);
        let to = wire_feet([1.5, to_y, 1.5]);
        let mut rig = tall_rig(&[[1, floor_y, 1], [1, floor_y + 1, 1]], from)?;
        rig.wait(1000);
        let seen = send_feet(&mut rig, &[to]);
        assert_eq!(
            (seen.turn, seen.why, seen.pose.feet),
            (0, None, to),
            "被压住时应允许竖直落回支撑面: {floor_y} {from_y} -> {to_y}"
        );
        // 落地后原地站稳也不应被拉回。
        rig.wait(200);
        let seen = send_feet(&mut rig, &[to]);
        assert_eq!((seen.turn, seen.why, seen.pose.feet), (0, None, to));
        // 但不允许穿透脚下尚未重叠的地板方块继续下坠。
        rig.wait(200);
        let seen = send_feet(&mut rig, &[[1.5, floor_y as f64 + 0.9, 1.5]]);
        assert_eq!(seen.turn, 1);
        assert_eq!(seen.why.map(|w| w.rule), Some(PullRule::Blocked));
    }
    Ok(())
}

#[test]
fn client_sweep_into_buried_floor_matches_server_and_stops_looping() -> Result<()> {
    let mut view = GridView {
        floor_y: 57,
        ..Default::default()
    };
    view.block(1, 57, 1);
    let cfg = PlayerConfig::default();
    let start = [1.5, 57.033, 1.5];
    let body = Aabb::from_feet(start, cfg.radius, cfg.height);
    let dy = sweep(&view, &body, 1, -0.05);
    let landed = wire_feet([1.5, start[1] + dy, 1.5]);
    assert!((landed[1] - 57.0001).abs() < 1e-4, "客户端落点：{landed:?}");
    let mut rig = tall_rig(&[[1, 56, 1], [1, 57, 1]], wire_feet(start))?;
    rig.wait(1000);
    let seen = send_feet(&mut rig, &[landed, landed]);
    assert_eq!((seen.turn, seen.why, seen.pose.feet), (0, None, landed));
    Ok(())
}

#[test]
fn buried_settle_rejects_diagonal_deep_drop_and_new_overlap_and_allows_head_buried() -> Result<()> {
    // 对角向下仍被拒绝，防止贴墙时斜向穿入相邻方块。
    let mut rig = tall_rig(&[[1, 56, 1], [1, 57, 1]], wire_feet([1.5, 57.033, 1.5]))?;
    rig.wait(1000);
    let diag = send_feet(&mut rig, &[wire_feet([1.55, 57.0001, 1.5])]);
    assert_eq!(diag.why.map(|w| w.rule), Some(PullRule::Blocked));

    // 即使下方是空气，一次竖直下落超过一格的脱身也不走 settles_down。
    let mut rig = tall_rig(&[[1, 57, 1]], wire_feet([1.5, 57.033, 1.5]))?;
    rig.wait(1000);
    let far = send_feet(&mut rig, &[wire_feet([1.5, 55.9, 1.5])]);
    assert_eq!(far.why.map(|w| w.rule), Some(PullRule::Blocked));

    // 仅头顶被方块压住（脚下 57.033 悬空，56 为地面）同样可竖直落回 57.0001。
    let mut rig = tall_rig(&[[1, 56, 1], [1, 58, 1]], wire_feet([1.5, 57.033, 1.5]))?;
    rig.wait(1000);
    let to = wire_feet([1.5, 57.0001, 1.5]);
    let seen = send_feet(&mut rig, &[to]);
    assert_eq!((seen.turn, seen.why, seen.pose.feet), (0, None, to));

    // 贴墙一侧（x=2.1 压入 [1,57,1]）仍可落到 [1,56,1] 上方，但不能再压入 [1,56,1]。
    let from = wire_feet([2.1, 57.033, 1.5]);
    let to = wire_feet([2.1, 57.0001, 1.5]);
    let mut rig = tall_rig(&[[1, 56, 1], [1, 57, 1], [2, 56, 1]], from)?;
    rig.wait(1000);
    let seen = send_feet(&mut rig, &[to]);
    assert_eq!((seen.turn, seen.why, seen.pose.feet), (0, None, to));
    rig.wait(200);
    let into_floor = send_feet(&mut rig, &[wire_feet([2.1, 56.9, 1.5])]);
    assert_eq!(into_floor.why.map(|w| w.rule), Some(PullRule::Blocked));
    Ok(())
}

#[test]
fn wire_feet_grazing_side_wall_eps_boundary_does_not_block_vertical_fall() -> Result<()> {
    let r = f64::from(PlayerConfig::default().radius);
    let eps = 1e-4;
    // 客户端贴着 x=10 侧壁 EPS 容差边缘（不重叠），经 wire_feet 量化后曾被旧 HALF_WIDTH=0.2999 误判撞墙。
    for raw_x in [10.0 - r + eps, 10.0 + 1.0 + r - eps] {
        let x = wire_feet([raw_x, 0.0, 0.0])[0];
        let from = wire_feet([x, 57.033, 1.5]);
        let to = wire_feet([x, 57.0001, 1.5]);
        let mut rig = tall_rig(&[[10, 56, 1], [10, 57, 1]], from)?;
        rig.wait(1000);
        let seen = send_feet(&mut rig, &[to]);
        assert_eq!(
            (seen.turn, seen.why, seen.pose.feet),
            (0, None, to),
            "贴边量化后不应误拦竖直下落: raw_x={raw_x} x={x}"
        );
    }
    // 真正压进 [10,57,1] 且从高处落入新块 [10,56,1] 时仍被拒绝。
    let mut rig = tall_rig(&[[10, 56, 1], [10, 57, 1]], wire_feet([9.71, 57.033, 1.5]))?;
    rig.wait(1000);
    let bad = send_feet(&mut rig, &[wire_feet([9.71, 56.9, 1.5])]);
    assert_eq!(bad.why.map(|w| w.rule), Some(PullRule::Blocked));
    Ok(())
}
