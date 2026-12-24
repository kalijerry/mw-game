//! 用 60 Hz `mw_player::Player` 在 `GridView` 上录制的联机移动场景验收与反例测试。
//!
//! 覆盖 70 / 120 / 200 / 300 ms 采样间隔、潜行矮缝（1.5 格体高）、穿墙/瞬移/飞升反例及拒绝计数。
use super::*;
use crate::authority::TerrainModule;
use crate::dimension::DimScope;
use glam::Vec3;
use mw_coord::Coord;
use mw_player::testing::GridView;
use mw_player::{FrameInput, MoveInput, Player, PlayerConfig};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_wire::PathStep;
use mw_world::{BlockId, Chunk, ChunkPos, NameTable};
use std::sync::Arc;
mod player_60hz_scenarios_pass_at_all_sampling_intervals_ops;

pub(super) const TICKET: [u8; 32] = [33; 32];
pub(super) const ME: PlayerId = PlayerId(1);
const DT: f32 = 1.0 / 60.0;
const INTERVALS_MS: [u32; 4] = [70, 120, 200, 300];

pub(super) struct Rig {
    pub(super) st: AuthorityState,
    pub(super) lease: u64,
    seq: u64,
    turn: u32,
}

pub(super) fn rig_from_blocks(blocks: &[[Coord; 3]], start: [f64; 3]) -> Result<Rig> {
    let mut chunks: BTreeMap<ChunkPos, Chunk> = BTreeMap::new();
    for &[x, y, z] in blocks {
        let p = mw_world::BlockPos::new(x, y, z);
        chunks
            .entry(p.chunk())
            .or_default()
            .set(p.local(), BlockId(1));
    }
    // 确保起止可能扫过的区块存在。
    for cx in -1..=1 {
        for cz in -1..=1 {
            chunks.entry(ChunkPos::new(cx, 0, cz)).or_default();
        }
    }
    let names = Arc::new(NameTable::from_names(
        ["base:air", "base:stone"].map(String::from).to_vec(),
    ));
    let mut modules = ModuleSet::new();
    modules.add(TerrainModule::new((*names).clone(), chunks.clone()));
    let world = modules.build(WorldConfig::default()).unwrap();
    let mut st = AuthorityState::for_test(
        world,
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    );
    for &cp in chunks.keys() {
        st.grants.grant(hash_ticket(&TICKET), ME, 1, cp)?;
    }
    let join = st.update_presence(&TICKET, &DimScope::main(), PlayerMove::default())?;
    st.presence.0.get_mut(&ME).unwrap().pose.feet = start;
    Ok(Rig {
        st,
        lease: join.lease,
        seq: 0,
        turn: 0,
    })
}

impl Rig {
    pub(super) fn wait(&mut self, ms: u64) {
        let end = self.st.world.now_ms() + ms;
        while self.st.world.now_ms() < end {
            self.st.step_world().unwrap();
        }
    }

    fn send_one(&mut self, pose: PlayerPose, age_ms: u32) -> Presence {
        self.seq += 1;
        let path = PlayerPath {
            lease: self.lease,
            turn: self.turn,
            unsettled: false,
            steps: vec![PathStep {
                sequence: self.seq,
                age_ms,
                pose,
            }],
        };
        self.st
            .follow_path(&TICKET, &DimScope::main(), &path)
            .unwrap()
    }
}

fn grid_from_blocks(blocks: &[[Coord; 3]]) -> GridView {
    let mut grid = GridView {
        floor_y: -64,
        ..Default::default()
    };
    for &[x, y, z] in blocks {
        grid.block(x, y, z);
    }
    grid
}

/// 在 `GridView` 上以 60 Hz 推进 `Player`，返回每帧 `(elapsed_ms, feet, crouching)`。
fn record(
    blocks: &[[Coord; 3]],
    start: Vec3,
    yaw: f32,
    frames: usize,
    mut control: impl FnMut(usize) -> MoveInput,
) -> Vec<(u32, [f64; 3], bool)> {
    let grid = grid_from_blocks(blocks);
    let mut player = Player::new(start, PlayerConfig::default());
    player.look.yaw = yaw;
    let mut out = Vec::with_capacity(frames + 1);
    out.push((
        0,
        mw_wire::wire_feet(player.body.pos.to_array()),
        player.body.crouching,
    ));
    for i in 1..=frames {
        let input = FrameInput {
            movement: control(i),
            ..Default::default()
        };
        let _ = player.update(&grid, &input, DT);
        let ms = (i as f32 * DT * 1000.0).round() as u32;
        out.push((
            ms,
            mw_wire::wire_feet(player.body.pos.to_array()),
            player.body.crouching,
        ));
    }
    out
}

fn flat(x0: Coord, x1: Coord, y: Coord, z0: Coord, z1: Coord) -> Vec<[Coord; 3]> {
    (x0..=x1)
        .flat_map(|x| (z0..=z1).flat_map(move |z| [[x, y, z]]))
        .collect()
}

fn check_sampled(name: &str, blocks: &[[Coord; 3]], trace: &[(u32, [f64; 3], bool)]) {
    for gap_ms in INTERVALS_MS {
        let start = trace[0].1;
        let mut rig = rig_from_blocks(blocks, start).unwrap();
        rig.wait(500);
        let mut last_ms = trace[0].0;
        for &(ms, feet, crouching) in &trace[1..] {
            if ms.saturating_sub(last_ms) < gap_ms && ms != trace.last().unwrap().0 {
                continue;
            }
            let wait = u64::from(ms.saturating_sub(last_ms));
            rig.wait(wait);
            let pose = PlayerPose {
                feet,
                crouching,
                ..Default::default()
            };
            let reply = rig.send_one(pose, 0);
            assert_eq!(
                (reply.turn, reply.pose.feet),
                (0, feet),
                "{name} @ {gap_ms}ms failed at {ms}ms -> {feet:?}, rejects={:?}",
                rig.st.presence.reject_counts()
            );
            last_ms = ms;
        }
        assert_eq!(
            rig.st.presence.reject_counts().total(),
            0,
            "{name} @ {gap_ms}ms"
        );
    }
}
