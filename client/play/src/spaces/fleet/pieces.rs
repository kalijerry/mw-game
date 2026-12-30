//! 会转的部件怎么画：车轮跟着物理走，桨按出力转。
use super::Yard;
use crate::game::VoxelGame;
use glam::{DQuat, DVec3, Quat};
use mw_fleet::{Gear, PROPELLER, ROTOR, WHEEL};
use mw_scene::voxel::rig::craft::{Kind, Piece, Pieces, Tiles};
use mw_scene::voxel::ChunkMesh;
use mw_space_store::SpaceKey;
use mw_world::{BlockId, BlockRegistry, Registry};
use std::collections::BTreeMap;

/// 桨出满力时每秒转多少弧度。
const BLADE_SPEED: f32 = 22.0;

/// 各辆的桨转到哪了：推进桨、升力桨。
#[derive(Default)]
pub(super) struct Blades {
    turned: BTreeMap<SpaceKey, [f32; 2]>,
    at_ms: u64,
}

impl Yard {
    /// 按游戏时间把桨往前转。
    pub(super) fn turn_blades(&mut self, now_ms: u64) {
        let dt = now_ms.saturating_sub(self.blades.at_ms).min(100) as f32 / 1000.0;
        self.blades.at_ms = now_ms;
        let fleet = &self.fleet;
        self.blades.turned.retain(|k, _| fleet.pose(*k).is_some());
        for key in fleet.keys() {
            let angles = self.blades.turned.entry(key).or_default();
            let mut power = [0.0; 2];
            for m in fleet.moving(key) {
                match m.gear {
                    Gear::Wheel => {}
                    Gear::Propeller => power[0] = m.power,
                    Gear::Rotor => power[1] = m.power,
                }
            }
            for (a, p) in angles.iter_mut().zip(power) {
                *a = (*a + p * BLADE_SPEED * dt) % std::f32::consts::TAU;
            }
        }
    }
}

impl VoxelGame {
    /// 全部载具的车轮、桨、舰炮轨迹和海战爆发特效，和掉落物一样每帧重传。
    pub fn vehicle_pieces(&self, revision: u64) -> Vec<ChunkMesh> {
        let base = mw_scene::voxel::actor_mesh::merge_dynamic(
            self.moving_pieces(revision),
            self.gun_meshes(revision),
        );
        mw_scene::voxel::actor_mesh::merge_dynamic(base, self.naval_fx_meshes(revision))
    }

    fn moving_pieces(&self, revision: u64) -> Vec<ChunkMesh> {
        let host = &self.dim.spaces;
        let Some(yard) = host.yard.as_ref().filter(|y| !y.fleet.is_empty()) else {
            return Vec::new();
        };
        let blocks = self
            .block_tiles
            .get_or_init(|| self.tile_blocks().into_iter().collect());
        let look = yard.look.get_or_init(|| {
            let tile = |name: &str, face: usize| blocks.get(name).map_or(0, |t| t[face]);
            let tiles = Tiles {
                tyre: tile(WHEEL, 0),
                hub: tile("base:iron_block", 0),
                blade: tile(PROPELLER, 0),
                brass: tile(PROPELLER, 5),
            };
            Pieces::new(tiles, yard.fleet.wheel_radius())
        });
        let mut pieces = Vec::new();
        for key in yard.fleet.keys().filter(|k| !host.asleep(*k)) {
            let Some(pose) = yard.fleet.shown(key) else {
                continue;
            };
            let light = host.light_of(key);
            let [ahead, up] = yard.blades.turned.get(&key).copied().unwrap_or_default();
            for m in yard.fleet.moving(key) {
                let p = pose.carry(&m.pose);
                let turn = DQuat::from_array(p.turn.0).normalize().as_quat();
                let (kind, spin) = match m.gear {
                    Gear::Wheel => (Kind::Wheel, Quat::from_rotation_x(-m.roll)),
                    Gear::Propeller => (Kind::Propeller, Quat::from_rotation_z(ahead)),
                    Gear::Rotor => (Kind::Rotor, Quat::from_rotation_y(up)),
                };
                pieces.push(Piece {
                    kind,
                    at: DVec3::from(p.at),
                    turn: turn * spin,
                    light,
                });
            }
        }
        look.meshes(&pieces, revision)
    }
}

/// 会转的部件，连同朝向变体。
pub(super) fn turning(registry: &Registry) -> Vec<BlockId> {
    [WHEEL, PROPELLER, ROTOR]
        .into_iter()
        .filter_map(|n| registry.lookup(n))
        .flat_map(|id| {
            let turns = registry.state(id).map_or(1, |s| s.kind.variants());
            (0..turns).map(move |i| registry.variant(id, i).unwrap_or(id))
        })
        .collect()
}
