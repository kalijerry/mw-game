//! 拖数字时只在样板人当帧的盒子上预演。松开再校验整套，拖动中不打断配饰动作。
use super::Editor;
use glam::Vec3;
use mw_scene::voxel::ChunkMesh;
use serde_json::json;

#[derive(Clone, Copy)]
pub(super) struct Bounds {
    pub lo: [f64; 3],
    pub hi: [f64; 3],
}

impl Editor {
    fn current(&self) -> Bounds {
        let point = |key: &str| std::array::from_fn(|i| self.part()[key][i].as_f64().unwrap());
        Bounds {
            lo: point("from"),
            hi: point("to"),
        }
    }

    pub fn bounds(&self) -> Bounds {
        self.drag.unwrap_or_else(|| self.current())
    }

    pub fn finish_drag(&mut self) {
        if let Some(bounds) = self.drag.take() {
            let mut part = self.part().clone();
            part["from"] = json!(bounds.lo);
            part["to"] = json!(bounds.hi);
            self.change(part);
        }
    }

    pub fn preview_drag(&self, meshes: &mut [ChunkMesh]) {
        let (Some(next), [chunk]) = (self.drag, meshes) else {
            return;
        };
        // 与拾取使用相同的盒子顺序。样板人只有不透明盒子，每面四个顶点。
        let vertices = &mut chunk.opaque.vertices;
        let Some(start) = vertices
            .len()
            .checked_sub(24 * (self.parts().len() - self.index))
        else {
            return;
        };
        let part = &mut vertices[start..start + 24];
        let before = self.current();
        for axis in 0..3 {
            let lower = (next.lo[axis] - before.lo[axis]) as f32 / 40.;
            let upper = (next.hi[axis] - before.hi[axis]) as f32 / 40.;
            if lower == 0. && upper == 0. {
                continue;
            }
            // 成对的正负面中心给出当前动作下的局部轴。只沿该轴挪对应一侧的顶点。
            let center = |i: usize| (Vec3::from(part[i].pos) + Vec3::from(part[i + 2].pos)) * 0.5;
            let (a, b) = (center(axis * 8), center(axis * 8 + 4));
            let mid = (a + b) * 0.5;
            let dir = (a - b).normalize_or_zero();
            for v in part.iter_mut() {
                let p = Vec3::from(v.pos);
                let offset = if (p - mid).dot(dir) > 0. {
                    upper
                } else {
                    lower
                };
                v.pos = (p + dir * offset).to_array();
            }
        }
    }
}
