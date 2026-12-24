//! 从 `site_host` 拆出：`apply`、`take_dismantled`、`restore_dismantled` 等。

use super::*;

impl SiteHost {
    /// 喂世界事件：绑定的方块放下时建站点，被拆或被换掉时拆站点；区块载入时补建
    /// 还没有站点的绑定方块（旧档或预置世界里已经放好的）。已有站点的格子建站会被拒绝，属正常。
    pub fn apply(&mut self, world: &World, events: &[WorldEvent]) {
        if self.blocked.is_some() {
            return;
        }
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, old, new }
                    if old != new && !self.same_family(old, new) =>
                {
                    if let Some(b) = self.binding(old) {
                        self.spill(pos);
                        match self.command(b.target, "dismantle", pos, "") {
                            Ok(receipt) => self.dismantled.push(Dismantled {
                                target: b.target,
                                pos,
                                receipt,
                            }),
                            Err(e) => eprintln!("拆除站点失败：{e}"),
                        }
                    }
                    if let Some(b) = self.binding(new) {
                        let args = self.place_args(new, &b);
                        if let Err(e) = self.command(b.target, "place", pos, &args) {
                            eprintln!("建立站点失败：{e}");
                        }
                    }
                }
                WorldEvent::ChunkLoaded(c)
                    if mw_world::chunk_may_have(world, c, |b| self.binding(b).is_some()) =>
                {
                    for x in 0..CHUNK_SIZE {
                        for y in 0..CHUNK_SIZE {
                            for z in 0..CHUNK_SIZE {
                                let p = c.origin().offset([x, y, z]);
                                let Some((id, b)) =
                                    world.block(p).and_then(|id| Some((id, self.binding(id)?)))
                                else {
                                    continue;
                                };
                                // 已有站点时被拒绝，不报错。
                                let args = self.place_args(id, &b);
                                let _ = self.command(b.target, "place", p, &args);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        self.pump_watched(world);
    }

    /// 取走自上次以来被拆除的站点回执，按发生顺序。
    pub fn take_dismantled(&mut self) -> Vec<Dismantled> {
        std::mem::take(&mut self.dismantled)
    }

    /// 把不属于调用者的回执放回队首，保持原有顺序。
    pub fn restore_dismantled(&mut self, mut back: Vec<Dismantled>) {
        back.append(&mut self.dismantled);
        self.dismantled = back;
    }

    /// 按游戏毫秒推进全部站点。
    pub fn advance(&mut self, ms: u64) -> Result<(), String> {
        if self.blocked.is_some() {
            return Ok(());
        }
        self.sim
            .advance(ms)
            .map(drop)
            .map_err(|e| format!("站点推进失败：{e:?}"))
    }

    /// 站点运行时世界的只读访问，供页面描述函数读快照。
    pub fn sim(&self) -> &Sim {
        &self.sim
    }

    /// 站点世界的游戏时钟，毫秒。
    pub fn now_ms(&self) -> u64 {
        self.sim.now_ms()
    }

    /// 读某个站点系统的快照类型，例如各站点的视图表。
    pub fn snapshot<S: Send + Sync + 'static>(&self) -> Option<&S> {
        self.sim.snapshot::<S>().map(|(_, s)| s)
    }
}
