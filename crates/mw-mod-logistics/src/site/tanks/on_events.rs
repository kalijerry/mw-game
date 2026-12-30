//! 从 `tanks` 拆出：`on_events`、`fits`、`pour` 等。

use super::*;

impl Tanks {
    /// 方块变化：储罐被拆掉或换成别的方块时，里面的液体掉出，一毫升不丢。
    pub fn on_events(&mut self, world: &World, events: &[WorldEvent]) -> Vec<Dropped> {
        let mut drops = Vec::new();
        for event in events {
            let WorldEvent::BlockChanged { pos, old, new } = *event else {
                continue;
            };
            if self.legacy_t1_positions.contains(&pos) {
                if self.legacy_t1_block == Some(new) && (old == mw_world::AIR || old == new) {
                    continue;
                }
                self.legacy_t1_positions.remove(&pos);
            } else if self.is_tank(world, pos) {
                continue;
            }
            let Some(t) = self.tanks.remove(&pos) else {
                continue;
            };
            let held = t.read().unwrap_or_else(|e| e.into_inner()).contents();
            if let Some(f) = held {
                drops.push(Dropped {
                    pos,
                    items: Vec::new(),
                    fluids: vec![f],
                });
            }
        }
        drops
    }

    /// 从对接口 `from` 往对接口 `to` 最多能送多少毫升，不超过 `most`。液体不同就一点也不能送。
    pub fn fits(&self, from: BlockPos, to: BlockPos, most: u32) -> u32 {
        if self.legacy_t1_positions.contains(&from) || self.legacy_t1_positions.contains(&to) {
            return 0;
        }
        let read = |p| {
            Some(
                self.tanks
                    .get(&p)?
                    .read()
                    .unwrap_or_else(|e| e.into_inner()),
            )
        };
        let Some((fluid, held)) = read(from).and_then(|t| t.contents()) else {
            return 0;
        };
        let room = read(to).map_or(PORT_ML, |t| match t.contents() {
            Some((other, _)) if other != fluid => 0,
            _ => t.space(),
        });
        most.min(held).min(room)
    }

    /// 从对接口 `from` 往对接口 `to` 送 `ml` 毫升，装不下的留在原处。
    pub fn pour(&mut self, from: BlockPos, to: BlockPos, ml: u32) {
        let ml = self.fits(from, to, ml);
        let Some(source) = self.tanks.get(&from).filter(|_| ml > 0).cloned() else {
            return;
        };
        let target = self.tanks.entry(to).or_insert_with(|| {
            let fresh = Tank::new(PORT_ML);
            Arc::new(RwLock::new(fresh))
        });
        let taken = source.write().unwrap_or_else(|e| e.into_inner()).drain(ml);
        if let Some((fluid, ml)) = taken {
            let mut target = target.write().unwrap_or_else(|e| e.into_inner());
            let filled = target.fill(fluid, ml);
            debug_assert_eq!(filled, Ok(ml), "事先量过装得下");
        }
    }

    /// 储罐搬家：`from` 的液体换到 `to`，等那里放上同样的罐时接着用。
    ///
    /// 旧罐倒空，还握着它的管线再注入也不会凭空多出来；管线随后按方块变化重接。
    pub fn haul(&mut self, from: BlockPos, to: BlockPos) {
        let Some(old) = self.tanks.remove(&from) else {
            return;
        };
        self.legacy_t1_positions.remove(&from);
        let mut old = old.write().unwrap_or_else(|e| e.into_inner());
        let mut tank = Tank::new(old.capacity());
        tank.restore(old.contents());
        old.drain(u32::MAX);
        self.restore(to, tank);
    }

    /// 记着液体的位置，搬走停放着的也算。
    pub fn positions(&self) -> impl Iterator<Item = BlockPos> + '_ {
        self.tanks.keys().copied()
    }

    /// 这一格记没记着液体。
    pub fn holds(&self, pos: BlockPos) -> bool {
        self.tanks.contains_key(&pos)
    }

    /// 停放在 `pos` 的罐不要了，液体一起倒掉。
    pub fn discard(&mut self, pos: BlockPos) {
        self.legacy_t1_positions.remove(&pos);
        self.tanks.remove(&pos);
    }

    /// 已经建出来的罐数（没被用到过的罐不算）。
    pub fn built(&self) -> usize {
        self.tanks.len()
    }

    pub(crate) fn all(&self) -> &BTreeMap<BlockPos, Shared<Tank>> {
        &self.tanks
    }

    pub(crate) fn restore(&mut self, pos: BlockPos, tank: Tank) {
        if tank.capacity() == super::legacy_t1::CAPACITY {
            self.legacy_t1_positions.insert(pos);
        } else {
            self.legacy_t1_positions.remove(&pos);
        }
        self.tanks.insert(pos, Arc::new(RwLock::new(tank)));
    }
}
