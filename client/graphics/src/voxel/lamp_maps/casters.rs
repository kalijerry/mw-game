//! 缓存单盏灯的球盒候选及其六面覆盖，区块变化时只置脏受影响的面。
use super::super::{chunk_table::ChunkTable, select};
use glam::{Mat4, Vec3};
use mw_scene::voxel::{lamps::Lamp, Frustum};

pub(super) const ALL_FACES: u8 = 0b11_1111;

struct Caster {
    key: [i32; 3],
    slot: Option<u32>,
    faces: u8,
    revision: Option<u64>,
}

#[derive(Default)]
pub(super) struct Casters {
    checked: Option<u64>,
    layout: Option<u64>,
    near: Vec<Caster>,
    /// 等待重画期间的所有改动。移除区块时留下旧面的置脏位，以便清图。
    pub dirty: u8,
}

/// 网格可以伸出区块，两端刚好接触也算。最小角在灯左边整整一块的区块还可能够到灯。
fn keys(at: Vec3, reach: f32) -> impl Iterator<Item = [i32; 3]> {
    // 多留一点舍入余量，最终按原来的单精度球盒距离筛。
    let pad = (reach + select::OVERHANG).next_up();
    let [x, y, z] = at.to_array().map(|p| {
        let first = ((p - pad) / 16.).ceil() as i32 - 1;
        first..=((p + pad) / 16.).floor() as i32
    });
    x.flat_map(move |x| {
        let z = z.clone();
        y.clone()
            .flat_map(move |y| z.clone().map(move |z| [x, y, z]))
    })
}

impl Casters {
    /// 同位置、同半径的灯一直共用这套候选。一盏灯的其他属性不改变深度图。
    pub fn update(&mut self, table: &ChunkTable, lamp: &Lamp, projections: &[Mat4; 6]) {
        if self.checked == Some(table.version()) {
            return;
        }
        let layout_changed = self.layout != Some(table.layout());
        let at = Vec3::from(lamp.at);
        // 极高处单精度已分不清一格，沿用逐区块判断。槽位不变时也能复用面掩码。
        let wide_coords = at.abs().max_element() >= 8_388_608.;
        if self.checked.is_none() || (wide_coords && layout_changed) {
            self.build_candidates(
                table,
                at,
                f32::from(lamp.level) + 1.,
                projections,
                wide_coords,
            );
        }
        self.checked = Some(table.version());
        self.layout = Some(table.layout());
        let keys = table.keys();
        for c in &mut self.near {
            // 只为新增、挪动或暂时缺席的区块查坐标表。
            if layout_changed
                && !wide_coords
                && c.slot.and_then(|s| keys.get(s as usize)) != Some(&c.key)
            {
                c.slot = table.slot(&c.key);
            }
            let revision = c.slot.and_then(|slot| {
                let chunk = table.chunk(slot);
                chunk.opaque.map(|_| chunk.revision)
            });
            if c.revision != revision {
                c.revision = revision;
                self.dirty |= c.faces;
            }
        }
    }

    fn build_candidates(
        &mut self,
        table: &ChunkTable,
        at: Vec3,
        reach: f32,
        projections: &[Mat4; 6],
        wide_coords: bool,
    ) {
        let view = Mat4::from_translation(-at);
        let frusta = projections.map(|projection| Frustum::from_view_proj(projection * view));
        let caster = |key, slot, origin| {
            let (low, high) = select::mesh_box(origin);
            if at.clamp(low.into(), high.into()).distance(at) > reach {
                return None;
            }
            let mut faces = 0;
            for (face, frustum) in frusta.iter().enumerate() {
                if frustum.intersects_aabb(low, high) {
                    faces |= 1 << face;
                }
            }
            (faces != 0).then_some(Caster {
                key,
                slot,
                faces,
                revision: None,
            })
        };
        if !wide_coords {
            // 先记下所有可能出现的区块，之后区块流入也沿用这些面掩码。
            self.near.extend(keys(at, reach).filter_map(|key| {
                let origin = key.map(|v| (i64::from(v) * 16) as f32);
                caster(key, None, origin)
            }));
            return;
        }
        let mut next: Vec<_> = table
            .keys()
            .iter()
            .copied()
            .zip(table.origins())
            .enumerate()
            .filter_map(|(slot, (key, &[x, y, z, _]))| caster(key, Some(slot as u32), [x, y, z]))
            .collect();
        next.sort_unstable_by_key(|c| c.key);
        for c in &mut next {
            if let Ok(i) = self.near.binary_search_by_key(&c.key, |old| old.key) {
                c.revision = self.near[i].revision.take();
            }
        }
        for c in self.near.iter().filter(|c| c.revision.is_some()) {
            self.dirty |= c.faces;
        }
        self.near = next;
    }

    pub fn visible(&self, face: usize) -> impl Iterator<Item = u32> + '_ {
        self.near.iter().filter_map(move |c| {
            if c.faces & (1 << face) != 0 && c.revision.is_some() {
                c.slot
            } else {
                None
            }
        })
    }
}

#[cfg(test)]
mod sequence;
#[cfg(test)]
mod tests;
