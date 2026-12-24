//! 从 `web_console` 拆出：`run_orders`、`set_claims`、`tick` 等。

use super::*;

impl WebConsole {
    /// 游戏线程每帧调用：执行网页排进来的请求桌订单。
    pub fn run_orders(&self, game: &mut VoxelGame) {
        self.orders.run(game);
        for account in self.board.wanted() {
            #[cfg(feature = "vault")]
            let terminals = game.order_web_views();
            #[cfg(not(feature = "vault"))]
            let terminals = Vec::new();
            self.board.publish(account, terminals);
        }
    }

    /// 刷新网页地图可见领地图层。
    #[cfg(any(test, feature = "claims"))]
    pub(in super::super) fn set_claims(&self, claims: Vec<(Coord, Coord, i32, i32, String)>) {
        if let Ok(mut l) = self.layers.lock() {
            l.claims = claims;
        }
    }

    /// 每帧调用。自己限速：约每 100 毫秒发布几列，每 2 秒重新列一遍已加载区块。
    pub fn tick(&mut self, game: &VoxelGame, waypoints: &PlayerView) {
        if self.last_tick.elapsed() < TICK_EVERY {
            return;
        }
        self.last_tick = Instant::now();
        #[cfg(feature = "factory")]
        {
            if !std::mem::replace(&mut self.named, true) {
                self.cameras.name_blocks(game);
            }
            self.cameras.publish(game);
        }
        if self.last_scan.is_none_or(|t| t.elapsed() >= RESCAN_EVERY) && self.todo.is_empty() {
            self.last_scan = Some(Instant::now());
            let cols: BTreeSet<(Coord, Coord)> = game
                .loaded_chunks()
                .into_iter()
                .map(|ChunkPos { x, z, .. }| (x, z))
                .collect();
            self.todo = cols.into_iter().collect();
            if let Ok(mut l) = self.layers.lock() {
                l.waypoints = waypoints
                    .list()
                    .iter()
                    .map(|w| (w.name.clone(), w.pos[0], w.pos[2]))
                    .collect();
            }
        }
        let near_y = game.player().body.pos.y.floor() as i32;
        let blocks = Blocks::new(game);
        for _ in 0..PER_TICK {
            let Some((cx, cz)) = self.todo.pop() else {
                break;
            };
            if self.store.publish(&blocks, cx, cz, near_y) {
                self.map.invalidate_chunk(DIM, cx, cz);
                self.dirty = true;
            }
        }
        if self.dirty && self.last_save.elapsed() >= SAVE_EVERY {
            self.save();
        }
    }
}

impl WebConsole {
    pub(super) fn save(&mut self) {
        self.last_save = Instant::now();
        let Some(file) = &self.file else { return };
        if !self.dirty {
            return;
        }
        let tmp = file.with_extension("bin.tmp");
        if let Err(e) =
            std::fs::write(&tmp, self.store.encode()).and_then(|_| std::fs::rename(&tmp, file))
        {
            eprintln!("网页地图存档失败：{e}");
        } else {
            self.dirty = false;
        }
    }
}
