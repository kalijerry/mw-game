use glam::Vec3;
use mw_scene::voxel::{parts::PartFrame, MeshPart};
use std::collections::BTreeMap;

/// 以区块合并部件包围盒，限制逐像素检查量。超限时整帧回退。
const MAX_BOXES: usize = 128;
pub(in crate::voxel) const BYTES: u64 = (1 + MAX_BOXES as u64 * 2) * 16;

#[derive(Clone, Copy)]
struct Bounds {
    low: Vec3,
    high: Vec3,
}

impl Bounds {
    fn include(&mut self, point: Vec3) {
        self.low = self.low.min(point);
        self.high = self.high.max(point);
    }
}

#[derive(Default)]
pub(in crate::voxel) struct Parts {
    shapes: Vec<Option<Bounds>>,
    pose: PartFrame,
    origin: [i64; 2],
    words: Vec<[f32; 4]>,
    pub revision: u64,
}

impl Parts {
    pub fn set_shapes(&mut self, meshes: &[MeshPart]) {
        self.shapes = meshes
            .iter()
            .map(|mesh| {
                let mut points = mesh.vertices.iter().map(|v| Vec3::from(v.pos));
                let mut bounds = points.next().map(|p| Bounds { low: p, high: p })?;
                for point in points {
                    bounds.include(point);
                }
                Some(bounds)
            })
            .collect();
        self.clear();
    }

    pub fn clear(&mut self) {
        if !self.pose.is_empty() {
            self.revision = self.revision.wrapping_add(1);
        }
        self.pose.clear();
        self.words.clear();
    }

    pub fn set_pose(&mut self, frame: &PartFrame, origin: [i64; 2]) {
        if self.origin == origin
            && self.pose.runs == frame.runs
            && self.pose.instances == frame.instances
        {
            return;
        }
        self.origin = origin;
        self.pose.clone_from(frame);
        self.revision = self.revision.wrapping_add(1);
        self.words.clear();
        let mut tiles: BTreeMap<[i32; 3], Bounds> = BTreeMap::new();
        for run in &frame.runs {
            let Some(Some(bounds)) = self.shapes.get(run.shape as usize) else {
                continue;
            };
            let Some(instances) = frame
                .instances
                .get(run.first as usize..(run.first as usize + run.count as usize))
            else {
                return;
            };
            for instance in instances {
                let rows: [[f32; 4]; 3] = std::array::from_fn(|axis| {
                    let mut row = instance.rows[axis];
                    if axis != 1 {
                        row[3] -= origin[axis / 2] as f64;
                    }
                    row.map(|value| value as f32)
                });
                let center = (bounds.low + bounds.high) * 0.5;
                let half = (bounds.high - bounds.low) * 0.5;
                let at =
                    Vec3::from(rows.map(|r| Vec3::from([r[0], r[1], r[2]]).dot(center) + r[3]));
                let spread =
                    Vec3::from(rows.map(|r| Vec3::from([r[0], r[1], r[2]]).abs().dot(half)));
                if !at.is_finite() || !spread.is_finite() {
                    return;
                }
                let low = at - spread;
                let high = at + spread;
                let key = (at / 16.).floor().as_ivec3().to_array();
                let tile = tiles.entry(key).or_insert(Bounds { low, high });
                tile.include(low);
                tile.include(high);
                if tiles.len() > MAX_BOXES {
                    return;
                }
            }
        }
        self.words.push([tiles.len() as f32, 0., 0., 0.]);
        for bounds in tiles.into_values() {
            self.words.push(bounds.low.extend(0.).to_array());
            self.words.push(bounds.high.extend(0.).to_array());
        }
    }

    pub fn words(&self) -> Option<&[[f32; 4]]> {
        static EMPTY: [[f32; 4]; 1] = [[0.; 4]];
        if self.pose.is_empty() {
            return Some(&EMPTY);
        }
        (!self.words.is_empty()).then_some(&self.words)
    }
}
