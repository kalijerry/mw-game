//! 一盏灯六面共用的投影区块。选出的同一份清单也用来判断旧灯影能否沿用。
use super::super::{chunk_table::ChunkTable, select};
use glam::Vec3;
use mw_scene::voxel::{lamps::Lamp, Frustum};

struct Caster {
    key: [i32; 3],
    revision: u64,
    slot: u32,
    low: [f32; 3],
    high: [f32; 3],
}

#[derive(Default)]
pub(super) struct Casters {
    /// 上次查看的区块表版本。
    checked: Option<u64>,
    /// 投影区块上次有变动时的表版本。只挪了槽位不必重画。
    changed: u64,
    near: Vec<Caster>,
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
    /// 每份清单只跟一盏灯，换灯时随它一起丢掉。
    pub fn update(&mut self, table: &ChunkTable, lamp: &Lamp) -> u64 {
        if self.checked == Some(table.version()) {
            return self.changed;
        }
        self.checked = Some(table.version());
        let at = Vec3::from(lamp.at);
        let reach = f32::from(lamp.level) + 1.;
        let mut count = 0;
        let check = |slot| {
            let chunk = table.chunk(slot);
            if chunk.opaque.is_none() {
                return;
            }
            let [x, y, z, _] = table.origins()[slot as usize];
            let (low, high) = select::mesh_box([x, y, z]);
            if at.clamp(low.into(), high.into()).distance(at) > reach {
                return;
            }
            let key = table.keys()[slot as usize];
            let revision = chunk.revision;
            let current = Caster {
                key,
                revision,
                slot,
                low,
                high,
            };
            if let Some(old) = self.near.get_mut(count) {
                if (old.key, old.revision) != (key, revision) {
                    self.changed = table.version();
                }
                *old = current;
            } else {
                self.near.push(current);
                self.changed = table.version();
            }
            count += 1;
        };
        // 极高处单精度已分不清一格，改用原点表逐项判断，仍然只扫一次。
        if at.abs().max_element() >= 8_388_608. {
            (0..table.len() as u32).for_each(check);
        } else {
            keys(at, reach)
                .filter_map(|key| table.slot(&key))
                .for_each(check);
        }
        if self.near.len() > count {
            self.near.truncate(count);
            self.changed = table.version();
        }
        self.changed
    }

    pub fn visible<'a>(&'a self, sees: &'a Frustum) -> impl Iterator<Item = u32> + 'a {
        self.near
            .iter()
            .filter(|c| sees.intersects_aabb(c.low, c.high))
            .map(|c| c.slot)
    }
}

#[cfg(test)]
mod tests;
