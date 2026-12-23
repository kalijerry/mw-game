//! 按区域加速机器。区域由宿主每步给出；区域或机器数变了才重新标记，不每步扫全厂。

use super::Workshop;
use mw_world::BlockPos;
use std::collections::BTreeMap;

/// 一块加速区域：中心周围 `radius` 格的立方体，新批次快 `pct`%。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HasteZone {
    /// 中心格。
    pub center: BlockPos,
    /// 半径（格，按立方体量）。
    pub radius: u32,
    /// 加速百分比。
    pub pct: u32,
}

#[derive(Default)]
pub(super) struct Haste {
    zones: Vec<HasteZone>,
    /// 上次标记时的下一个机器编号；有新机器放下它就会变。
    next_id: usize,
    marked: BTreeMap<BlockPos, usize>,
}

impl HasteZone {
    fn covers(&self, p: BlockPos) -> bool {
        let near = |a, b| (i64::from(a) - i64::from(b)).unsigned_abs() <= u64::from(self.radius);
        near(p.x, self.center.x) && near(p.y, self.center.y) && near(p.z, self.center.z)
    }
}

impl Workshop {
    /// 换一组加速区域，空列表表示全部恢复。重叠处取最快的一个，不叠加。
    pub fn set_haste(&mut self, zones: &[HasteZone]) {
        if zones.is_empty() && self.haste.zones.is_empty() {
            return;
        }
        let next_id = self.factory.plant.next_machine_id();
        if zones == self.haste.zones && next_id == self.haste.next_id {
            return;
        }
        let mut marked = BTreeMap::new();
        if !zones.is_empty() {
            for pos in self.factory.machines.positions() {
                let pct = zones.iter().filter(|z| z.covers(pos)).map(|z| z.pct).max();
                if let (Some(pct), Some(id)) = (pct, self.factory.machines.machine_at(pos)) {
                    marked.insert(pos, (id, pct));
                }
            }
        }
        for (&pos, &id) in &self.haste.marked {
            // 拆掉的机器已经不在表里，不能再去改。
            if !marked.contains_key(&pos) && self.factory.machines.machine_at(pos) == Some(id) {
                self.factory.plant.machine_mut(id).set_haste(0);
            }
        }
        for &(id, pct) in marked.values() {
            self.factory.plant.machine_mut(id).set_haste(pct);
        }
        self.haste = Haste {
            zones: zones.to_vec(),
            next_id,
            marked: marked.into_iter().map(|(p, (id, _))| (p, id)).collect(),
        };
    }
}
