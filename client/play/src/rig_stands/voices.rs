//! 耳边有哪些机器在干活：每一类动静只挑最近的一台，给声音用。
//!
//! 不看画面有没有画到：背后的机器一样听得见。

use crate::game::VoxelGame;
use mw_scene::voxel::rig::{Look, Voice};
use mw_world::{BlockPos, ChunkPos, CHUNK_SIZE};

impl VoxelGame {
    /// `ear` 周围 `radius` 格内在干活的机器，每类声音给最近那台的机身中点。
    /// 「看得见的生产」总开关关着时为空。
    pub fn machine_voices(&self, ear: [f64; 3], radius: f32) -> Vec<(Voice, [f64; 3])> {
        #[cfg(feature = "factory")]
        if !self.visible_production() {
            return Vec::new();
        }
        let radius = f64::from(radius);
        let size = CHUNK_SIZE as f64;
        // 区块到耳朵最近的一点超出听距就整块跳过。
        let close = |at: &ChunkPos| {
            let o = at.origin();
            let low = [o.x, o.y, o.z].map(|v| v as f64);
            let gap = |i: usize| (low[i] - ear[i]).max(ear[i] - low[i] - size).max(0.);
            (0..3).map(|i| gap(i) * gap(i)).sum::<f64>() <= radius * radius
        };
        let mut near: Vec<(f64, Voice, BlockPos, [f64; 3])> = Vec::new();
        for (_, spots) in self.dim.rigs.chunks.iter().filter(|(at, _)| close(at)) {
            for (pos, spot) in spots {
                let corner = pos.offset(spot.kind.corner);
                let [w, d] = spot.kind.span.map(f64::from);
                let mid = [
                    corner.x as f64 + w / 2.,
                    corner.y as f64 + f64::from(spot.kind.high) / 2.,
                    corner.z as f64 + d / 2.,
                ];
                let away: f64 = (0..3).map(|i| (mid[i] - ear[i]).powi(2)).sum();
                if away <= radius * radius {
                    near.push((away, spot.kind.voice, *pos, mid));
                }
            }
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut out: Vec<(Voice, [f64; 3])> = Vec::new();
        for (_, voice, pos, mid) in near {
            let heard = out.iter().any(|(v, _)| *v == voice);
            if !heard && self.machine_look(pos) == Look::Run {
                out.push((voice, mid));
            }
        }
        out
    }
}
