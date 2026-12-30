//! 已安装区块按固定批次复查访问权。清理缓存、未完成分页和主线程显示走同一条事件队列。
use super::polls::Polled;
use super::{SessionEvent, Worker};
use mw_network::authority::WildlifeClient;
use mw_world::ChunkPos;
use std::collections::BTreeSet;
use std::future::Future;
use std::time::{Duration, Instant};

impl Worker {
    pub(super) fn invalidate_scene(&mut self, pos: ChunkPos) {
        self.invalidate_scenes(&[pos]);
    }

    pub(super) fn invalidate_scenes(&mut self, positions: &[ChunkPos]) {
        self.stop_fetching(positions);
        let mut revoked = false;
        for &pos in positions {
            self.pending_installs.remove(&pos);
            self.wildlife.forget(pos);
            self.polls.forgotten.push(pos);
            let cached = self.source.remove_cached(pos);
            if self.views.remove(&pos).is_some() || cached {
                self.emit(SessionEvent::ChunkRevoked { pos });
                revoked = true;
            }
        }
        if revoked {
            self.drops.poke();
        }
    }

    pub(super) fn reset_scenes(&mut self) {
        self.polls.restart();
        self.drops.reset();
        // Clear 已经撤掉整窗，新落点的第一份清单无需再与旧窗逐块求差。
        self.loaded.clear();
        self.refresh_start = 0;
        self.pending_installs.clear();
        self.wildlife = Default::default();
        self.decks = Default::default();
        self.source.clear_cache();
        self.barriers.clear();
        // 首次入场前没有旧场景的下载任务，保留已经排队的区块需求。
        let has_entered = self.presence.spawn_serial != 0;
        if let Some(fetcher) = self.fetcher.as_mut().filter(|_| has_entered) {
            let _ = fetcher.ask.send(super::fetcher::Ask::Clear);
            // 已经交回、还没装的是旧场景的。装进来的若是“没有变化”，这一块就再也不会报给主线程。
            while fetcher.done.try_recv().is_ok() {}
        }
        if !self.views.is_empty() {
            self.emit(SessionEvent::SceneClearing);
        }
        for pos in std::mem::take(&mut self.views).into_keys() {
            self.emit(SessionEvent::ChunkRevoked { pos });
        }
    }

    /// 立刻做一次生物同步并应用。
    #[cfg(test)]
    pub(super) async fn sync_wildlife(&mut self) {
        let polled = self.wildlife_job().await;
        self.apply_polled(polled).await;
    }

    /// 镜像借给后台任务，回来时由 [`Self::apply_wildlife`] 还上。
    pub(super) fn wildlife_job(&mut self) -> impl Future<Output = Polled> + Send + 'static {
        let mut mirror = std::mem::take(&mut self.wildlife);
        // 自己改过的区块正在重取，暂时不在 `views` 里；里面的生物还在，不能跟着消失。
        let redone = self.loaded.iter().filter(|p| mirror.holds(**p));
        let interest: BTreeSet<_> = self.views.keys().chain(redone).copied().collect();
        mirror.retain(&interest);
        self.polls.forgotten.clear();
        let center = self.player_chunk();
        let list = self
            .wild_rota
            .pick(interest, center, |p| mirror.occupied(p));
        let (client, mode) = (self.client.clone(), self.cfg.mode);
        async move {
            let asked_at = Instant::now();
            // 即使初次入场时还没有地形，也先取环境基线。
            let denied = match client.fetch_wildlife(mode, &mut mirror, &list).await {
                Ok(denied) => denied,
                Err(e) => {
                    return Polled::Wildlife {
                        mirror: Box::new(mirror),
                        result: Err(e),
                        village: None,
                        deaths: Vec::new(),
                        took: Duration::MAX,
                    }
                }
            };
            let took = asked_at.elapsed();
            let villagers = mirror
                .view()
                .is_some_and(|v| v.actors.iter().any(|a| a.kind == "base:villager"));
            // 村庄记录取不到就等下一轮，连接问题由生物同步处理。
            let village = if villagers {
                client.fetch_village(mode).await.ok()
            } else {
                None
            };
            // 近期击杀记录取不到（例如旧服务端）时退回本地预测行为，不中断同步。
            let deaths = client.fetch_deaths(mode).await.ok().unwrap_or_default();
            Polled::Wildlife {
                mirror: Box::new(mirror),
                result: Ok(denied),
                village,
                deaths,
                took,
            }
        }
    }

    pub(super) async fn apply_wildlife(
        &mut self,
        mirror: WildlifeClient,
        result: anyhow::Result<Vec<ChunkPos>>,
        village: Option<Vec<u8>>,
        deaths: Vec<(u64, u64)>,
    ) {
        self.wildlife = mirror;
        for pos in std::mem::take(&mut self.polls.forgotten) {
            self.wildlife.forget(pos);
        }
        match result {
            Ok(denied) => {
                self.invalidate_scenes(&denied);
                // 先送死亡序号，确保客户端在移除生物前拿到最后渲染位姿。
                if !deaths.is_empty() {
                    self.emit(SessionEvent::ActorDeaths(deaths));
                }
                if let Some(view) = self.wildlife.view() {
                    self.emit(SessionEvent::Wildlife(view));
                }
                if let Some(data) = village {
                    self.emit(SessionEvent::Village(data));
                }
            }
            Err(e) => {
                let code = mw_network::RequestError::of(&e);
                if !self.recover_dimension(code).await
                    && !matches!(
                        code,
                        Some(mw_network::RequestError::Busy | mw_network::RequestError::Timeout)
                    )
                {
                    self.enter_reconnect(e.to_string());
                }
            }
        }
    }

    /// 立刻请求一轮生物与环境同步；若已有旧查询在途，等其落地后再补发一轮。
    pub(super) fn request_wildlife_sync(&mut self, reply: std::sync::mpsc::Sender<()>) {
        if !self.connected {
            let _ = reply.send(());
            return;
        }
        self.polls.wildlife_waiters.push(reply);
        // 背包、死讯和改动过的区块也别等墙钟间隔：虚拟时钟下游戏时间走得比墙钟快得多。
        let past = std::time::Instant::now() - super::SYNC_INTERVAL.max(super::INV_INTERVAL);
        (self.last_sync_at, self.last_inv_at, self.last_death_at) = (past, past, past);
        if self.polls.idle(super::polls::Kind::Wildlife) {
            let job = self.wildlife_job();
            self.polls.start(super::polls::Kind::Wildlife, job);
        } else {
            self.polls.wildlife_refresh_pending = true;
        }
    }

    /// 一轮生物与环境查询落地后：若需要补刷则再发一轮，否则唤醒等待方。
    pub(super) fn on_wildlife_landed(&mut self) {
        if self.connected && self.polls.wildlife_refresh_pending {
            self.polls.wildlife_refresh_pending = false;
            let job = self.wildlife_job();
            self.polls.start(super::polls::Kind::Wildlife, job);
            return;
        }
        self.polls.flush_wildlife_waiters();
    }
}

impl super::polls::Polls {
    pub(super) fn flush_wildlife_waiters(&mut self) {
        for tx in self.wildlife_waiters.drain(..) {
            let _ = tx.send(());
        }
    }
}
