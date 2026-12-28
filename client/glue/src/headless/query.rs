//! 向服务端要窗口内容，以及直接布景。窗口的回话由 `receive` 收下。
use super::Headless;
use mw_network::authority::Scene;
use mw_world::Coord;

impl Headless {
    /// 直接在服务端世界里布景：摆方块、看方块、走拍，不看距离、权限和背包。
    pub fn stage<R: Send + 'static>(
        &self,
        work: impl FnOnce(&mut Scene<'_>) -> R + Send + 'static,
    ) -> Result<R, String> {
        let done = self.auth.stage(move |scene| Ok(work(scene)));
        done.map_err(|e| format!("{e:#}"))
    }

    /// 和游戏里的自动存档走同一条路：模拟线程取状态，写盘在后台。调用返回时状态已取完。
    /// 返回的闭包在写完后给出结果，没写完给 `None`；整个返回值为 `None` 表示这一拍不能存。
    #[allow(clippy::type_complexity)]
    pub fn save_behind(
        &self,
        dir: &std::path::Path,
    ) -> Result<Option<Box<dyn Fn() -> Option<Result<(), String>>>>, String> {
        use std::sync::mpsc::TryRecvError;
        let started = self.auth.save_behind(dir).map_err(|e| format!("{e:#}"))?;
        Ok(started.map(|rx| {
            Box::new(move || match rx.try_recv() {
                Ok(done) => Some(done.map_err(|e| format!("{e:#}"))),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err("存档线程没有回话".into())),
            }) as Box<dyn Fn() -> Option<Result<(), String>>>
        }))
    }

    /// 本会话按消息种类累计的收发字节；还没连上时为 `None`。
    pub fn traffic(&self) -> Option<std::sync::Arc<mw_net::Traffic>> {
        self.session.traffic()
    }

    /// 给进程内服务换上连锁挖掘规则；画面那边用 `VoxelGame::set_chain_rules` 设同一份。
    pub fn set_chain_rules(&self, rules: mw_play::ChainRules) -> Result<(), String> {
        let set = self.auth.set_chain_rules(rules);
        set.map_err(|e| format!("{e:#}"))
    }

    /// 向服务端要一次机器内容。
    pub fn query_machine(&mut self, pos: [Coord; 3]) {
        self.machine = None;
        self.replaced.retain(|(p, _)| *p != pos);
        self.machine_failed.remove(&pos);
        self.session.query_machine(pos);
    }

    /// 向服务端要一次容器内容。
    pub fn query_chest(&mut self, pos: [Coord; 3]) {
        self.chest = None;
        if !self.chest_asked.contains(&pos) {
            self.chest_asked.push(pos);
        }
        self.chest_wait = self.chest_asked.len() as u32;
        self.session.query_chest(pos);
    }

    /// 会话把排着队的同一格查询并成一次，只回一份，所以按格子销账。
    pub(super) fn chest_answered(&mut self, pos: [Coord; 3]) {
        self.chest_asked.retain(|p| *p != pos);
        self.chest_wait = self.chest_asked.len() as u32;
    }

    /// 取走服务端记下的洒出液体（拆掉有液体的储罐或断掉的流体管退不回去的部分）。
    pub fn take_spilled_fluids(&self) -> Result<Vec<mw_network::authority::SpilledFluid>, String> {
        self.auth
            .take_spilled_fluids()
            .map_err(|e| format!("{e:#}"))
    }

    /// 触发会话后台立即拉取一轮 `MWM2` 底座主线只读快照（结果经 [`Self::receive`] 写入游戏状态）。
    pub fn request_mainline(&self) {
        self.session.refresh_mainline();
    }

    /// 只读读取当前底座四幕主线 HUD 状态（供自动代玩与代理检查）。
    pub fn mainline_view<'a>(&self, game: &'a mw_play::VoxelGame) -> &'a mw_play::MainlineHudState {
        game.mainline_hud()
    }

    /// 本机玩家（所在队）各任务完成过几轮，按 `ids` 的顺序给。会让服务端世界走一拍。
    pub fn quest_rounds(&self, ids: &[&str]) -> Result<Vec<u32>, String> {
        let rx = self.auth.quest_snapshot(super::TICKET);
        let rx = rx.map_err(|e| format!("{e:#}"))?;
        self.tick()?;
        let snapshot = rx.blocking_recv().map_err(|e| e.to_string())?;
        let progress = snapshot.map_err(|e| format!("{e:#}"))?.progress;
        Ok(ids.iter().map(|id| progress.rounds(id)).collect())
    }
}

/// 虚拟时钟下隔多少游戏毫秒取一次画面，和会话在一倍速下的同步间隔相同。
const VIEW_EVERY_MS: u64 = 250;

impl Headless {
    /// 虚拟时钟下按游戏时间取生物和背包等画面。会话自己按墙钟每 250 毫秒取一次，世界跑得比
    /// 墙钟快时，看到的会是好几秒前的：对着早已没了的怪挥剑，背包也是旧的。
    pub(super) fn sync_views(&self) {
        let now = self.session.virtual_clock_ms().unwrap_or(0);
        if now % VIEW_EVERY_MS < self.virtual_tick_ms {
            let done = self.session.sync_wildlife_now();
            // 丢了回话也不能把代玩卡死。
            let _ = done.recv_timeout(std::time::Duration::from_secs(5));
        }
    }
}
