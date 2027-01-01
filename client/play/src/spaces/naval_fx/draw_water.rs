//! 海战水柱、涌水与舱室进水指示的动态网格构建（从 `draw.rs` 拆分以控制单文件规模）。

use super::armor::FloodVisual;
use super::draw::{hash_unit, Draw, Tiles};
use super::Burst;
use crate::VoxelGame;
use glam::{DVec3, Quat, Vec3};
use mw_player::{cell_at, Medium, VoxelView, WorldView};
use mw_scene::voxel::{held, ChunkMesh};
use std::collections::BTreeMap;
use std::f32::consts::TAU;

impl Draw {
    pub(super) fn water_column(&mut self, b: &Burst, u: f32) {
        let origin = DVec3::from(b.at);
        let scale = if b.heavy { 1.48 } else { 1.0 };
        let arc = 4.0 * u * (1.0 - u);
        let peak = 5.2 * scale;
        // 中央垂直冲起的高大水柱，底部加宽成水裙。
        for layer in 0..9u64 {
            let frac = layer as f32 / 8.0;
            let h = peak * arc * (0.18 + 0.82 * frac);
            let skirt = if layer < 2 {
                0.35 * (1.0 - frac * 2.0)
            } else {
                0.0
            };
            let r = (0.86 - 0.42 * frac + skirt) * (0.88 + 0.4 * u) * scale;
            let pos = origin + DVec3::new(0.0, h as f64, 0.0);
            let tile = if layer >= 6 || layer % 2 == 0 {
                self.t.foam
            } else {
                self.t.water
            };
            self.block(
                pos,
                Vec3::new(r, 0.92 * scale * (1.0 - u * 0.45), r),
                Quat::from_rotation_y(frac * 1.1),
                tile,
                false,
            );
        }
        // 向四周甩出的水冠液滴与切向衔接的展开白沫环。
        for i in 0..16u64 {
            let ang = (i as f32 / 16.0) * TAU;
            let (sx, sz) = ang.sin_cos();
            let ring_r = (0.55 + u * 2.6) * scale;
            let foam_pos = origin + DVec3::new((sx * ring_r) as f64, 0.08, (sz * ring_r) as f64);
            let fw_tan = (TAU * ring_r / 16.0) * 1.25 * (1.0 - u * 0.35);
            let fw_rad = (0.48 + 0.25 * u) * (1.0 - u * 0.65) * scale;
            self.block(
                foam_pos,
                Vec3::new(fw_tan, 0.16, fw_rad),
                Quat::from_rotation_y(ang),
                self.t.foam,
                false,
            );
            let drop_r = (0.28 + u * 2.15) * scale * (0.8 + 0.3 * hash_unit(b.seed, i));
            let drop_y = (3.4 * scale) * arc * (0.65 + 0.35 * hash_unit(b.seed, i + 31));
            let drop_pos =
                origin + DVec3::new((sx * drop_r) as f64, drop_y as f64, (sz * drop_r) as f64);
            let ds = 0.26 * (1.0 - u * 0.72) * scale;
            let tile = if i % 2 == 0 {
                self.t.water
            } else {
                self.t.foam
            };
            self.block(
                drop_pos,
                Vec3::new(ds, ds * 2.1, ds),
                Quat::IDENTITY,
                tile,
                false,
            );
        }
    }

    pub(super) fn flood_rush(&mut self, b: &Burst, u: f32) {
        let origin = DVec3::from(b.at);
        let arc = 4.0 * u * (1.0 - u);
        for i in 0..10u64 {
            let ang = (i as f32 / 10.0) * TAU;
            let rad = 0.4 + u * 1.65;
            let y = 0.2 + arc * (1.4 + 0.4 * hash_unit(b.seed, i));
            let pos =
                origin + DVec3::new((ang.cos() * rad) as f64, y as f64, (ang.sin() * rad) as f64);
            let sz = 0.24 * (1.0 - u * 0.7);
            let tile = if i % 2 == 0 {
                self.t.water
            } else {
                self.t.foam
            };
            self.block(pos, Vec3::splat(sz), Quat::IDENTITY, tile, false);
        }
    }

    /// 舱里的水面。`wet` 说明主世界那一点本来就是水，沉到水下的舱不用再画一层。
    pub(super) fn flood_visual(
        &mut self,
        v: &FloodVisual,
        clock: f32,
        wet: &dyn Fn(DVec3) -> bool,
    ) {
        let turn = v.place.turn;
        // 翻扣或侧躺的船，跟着船身转的水面只会露馅。
        if (turn * DVec3::Y).y < 0.7 {
            return;
        }
        let tilt = turn.as_quat();
        for t in &v.water {
            let [x, y, z] = t.cell;
            let phase = (x * 3 + z * 5) as f32 * 0.6;
            let ripple = (clock * 2.1 + phase).sin() * 0.025;
            let local = DVec3::new(
                f64::from(x) + 0.5,
                f64::from(y) + f64::from(t.height + ripple),
                f64::from(z) + 0.5,
            );
            let at = v.place.at + turn * local;
            if wet(at) {
                continue;
            }
            self.block(at, Vec3::new(1.0, 0.06, 1.0), tilt, self.t.water, false);
            let seed = u64::from(v.seed);
            let which = (x as u64).wrapping_mul(31).wrapping_add(z as u64);
            if t.wall && hash_unit(seed, which) < 0.15 + v.pct * 0.25 {
                let off = DVec3::new(
                    f64::from(hash_unit(seed, which + 1) - 0.5) * 0.6,
                    0.04,
                    f64::from(hash_unit(seed, which + 2) - 0.5) * 0.6,
                );
                let size = Vec3::new(0.26, 0.03, 0.18);
                self.block(at + turn * off, size, tilt, self.t.foam, false);
            }
        }
    }
}

impl VoxelGame {
    /// 生成这一帧全部海战特效（炮口火光与烟、装甲火花/焦烟/断缝爆裂、碎片、水柱、进水）的动态网格。
    pub(in crate::spaces) fn naval_fx_meshes(&self, revision: u64) -> Vec<ChunkMesh> {
        let fx = &self.dim.spaces.naval_fx;
        if fx.bursts.is_empty() && fx.flood_visuals.is_empty() {
            return Vec::new();
        }
        let blocks = self
            .block_tiles
            .get_or_init(|| self.tile_blocks().into_iter().collect());
        let tile = |key: &str, fb: &str| {
            blocks
                .get(key)
                .or_else(|| blocks.get(fb))
                .or_else(|| blocks.get("base:iron_block"))
                .map_or(0, |t| t[0])
        };
        let t = Tiles {
            fire: tile("base:lava", "base:iron_block"),
            foam: tile("base:cloth_white", "base:iron_block"),
            water: tile("base:water", "base:iron_block"),
            smoke: tile("base:cobble", "base:iron_block"),
            scorch: tile("base:coal_block", "base:gun_barrel"),
            steel: tile("base:iron_block", "base:gun_barrel"),
            wood: tile("base:planks", "base:cobble"),
        };
        let mut draw = Draw {
            revision,
            chunks: BTreeMap::new(),
            cube: held::cube(),
            t,
        };
        for b in &fx.bursts {
            draw.burst(b);
        }
        let world = WorldView::new(self.dim.streamer.world(), &*self.registry);
        let wet = |p: DVec3| world.medium(cell_at(p)) == Medium::Liquid;
        for v in &fx.flood_visuals {
            draw.flood_visual(v, fx.clock, &wet);
        }
        draw.chunks.into_values().collect()
    }
}
