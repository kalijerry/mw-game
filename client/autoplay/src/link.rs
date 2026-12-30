//! 接进程内服务玩：收发、服务端世界的推进，和画面这边本来由界面做的事——
//! 开箱开炉后取内容、右键机器后按内容执行。代玩怎么用它见 `server.rs`。

use crate::path::mid;
use mw_local_host::NewWorldSpec;
use mw_net_glue::Headless;
use mw_play::{FrameOutput, LockWindow, QuickReply, VoxelGame};
use mw_stream::StreamConfig;
use mw_world::BlockPos;
use std::path::Path;
use std::time::{Duration, Instant};

mod feed;
pub(crate) use feed::{FeedClick, FeedReceipt};

/// 使用方块的工厂命令编码。
const USE: u8 = 5;
/// 开着的容器隔几帧向服务端要一次内容。
const BOX_EVERY: u32 = 20;
/// 离开着的容器超过这么远就当窗口关了。
const BOX_REACH: f32 = 8.0;

/// 新世界按哪种内容开。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Start {
    /// 默认玩法包的完整版。
    Full,
    /// 轻量版。
    Light,
    /// 空岛版：虚空起始岛。
    Sky,
    /// 纯底座，不带任何可选玩法包。
    Base,
}

/// 接着的服务。
pub(crate) struct Link {
    pub(crate) net: Headless,
    dir: std::path::PathBuf,
    /// 最近打开的箱子或熔炉。
    pub(crate) boxed: Option<BlockPos>,
    pub(crate) since_box: u32,
    /// 右键过、还没回话的机器。
    pub(crate) opening: Option<BlockPos>,
    /// 发出 `opening` 查询时收过的砂床内容次数。
    opening_beds: u64,
    pub(crate) feed_click: Option<FeedClick>,
    /// 还没推进服务端世界的空帧数。
    idle: u32,
    /// 最多按几倍速跑；`None` 能多快就多快。服务端按虚拟时钟核对速度，快慢不影响判定。
    pub(crate) rate: Option<f64>,
    /// 上一帧做完的时刻。
    last: Instant,
}

impl Link {
    /// 建好新世界后交给进程内服务开（默认包含完整玩法包）。
    #[allow(dead_code)]
    pub(crate) fn open(
        dir: &Path,
        seed: i64,
        cfg: StreamConfig,
    ) -> Result<(Self, VoxelGame), String> {
        Self::open_mode(dir, seed, cfg, Start::Full)
    }

    /// 按指定开局建好新世界并交给进程内服务开。
    pub(crate) fn open_mode(
        dir: &Path,
        seed: i64,
        cfg: StreamConfig,
        start: Start,
    ) -> Result<(Self, VoxelGame), String> {
        // 目录里已有世界就接着玩，没有才建。
        if !dir.join("world.txt").exists() {
            let mut spec = NewWorldSpec::new(seed);
            match start {
                Start::Full => {}
                Start::Light => spec.edition = mw_packs::Edition::Light,
                Start::Sky => spec.edition = mw_packs::Edition::Sky,
                Start::Base => spec.packs = Some(Vec::new()),
            }
            mw_local_host::create(dir, &spec)?;
        }
        let (mut net, game) = Headless::open(dir, cfg, false)?;
        net.enable_virtual_clock();
        if start == Start::Base {
            net.request_mainline();
        }
        let link = Self {
            net,
            dir: dir.to_owned(),
            boxed: None,
            since_box: 0,
            opening: None,
            opening_beds: 0,
            feed_click: None,
            idle: 0,
            rate: None,
            last: Instant::now(),
        };
        Ok((link, game))
    }

    /// 一帧之后：接住右键开出的窗口，发出操作，世界走一拍。
    pub(crate) fn after(
        &mut self,
        game: &mut VoxelGame,
        out: &FrameOutput,
        dt: f32,
    ) -> Result<(), String> {
        if let Some(at) = out.chest.or(out.furnace) {
            self.boxed = Some(at);
            self.net.query_chest([at.x, at.y, at.z]);
            self.since_box = 0;
        }
        if let Some(at) = out.opened {
            if let Some(old) = self.opening.replace(at).filter(|&old| old != at) {
                game.remote_quick_failed(old);
            }
            self.opening_beds = self.net.beds;
            self.net.query_machine([at.x, at.y, at.z]);
        }
        self.answer(game)?;
        self.net.send(game, dt);
        // 只等区块的空帧不算时间，但隔一阵也推一拍，免得服务端停着不动。
        self.idle += 1;
        if dt > 0.0 || self.idle >= 25 {
            self.idle = 0;
            self.net.tick()?;
        }
        // 走开了就当窗口关了：离远以后那一格认不出是什么，回话也不能乱装。
        let me = game.player().body.pos.as_vec3();
        if self
            .boxed
            .is_some_and(|at| me.distance(mid(at)) > BOX_REACH)
        {
            self.boxed = None;
        }
        if dt > 0.0 {
            self.since_box += 1;
            if let Some(at) = self.boxed.filter(|_| self.since_box >= BOX_EVERY) {
                if self.net.pending.is_empty() {
                    self.since_box = 0;
                    self.net.query_chest([at.x, at.y, at.z]);
                }
            }
        }
        match self.rate {
            Some(rate) => {
                let frame = Duration::from_secs_f64(f64::from(dt) / rate);
                std::thread::sleep(frame.saturating_sub(self.last.elapsed()));
            }
            None => std::thread::yield_now(),
        }
        self.last = Instant::now();
        self.net.lost.clone().map_or(Ok(()), Err)
    }

    /// 放弃还没回话的机器查询，免得一条丢失的回话一直堵住后面的操作。
    pub(crate) fn abort_opening(&mut self, game: &mut VoxelGame) {
        if let Some(at) = self.opening.take() {
            game.remote_quick_failed(at);
        }
    }

    /// 取出 `pos` 处最新的机器查询回话，并清掉 `replaced` 里同坐标的旧条目。
    pub(crate) fn take_machine_reply(
        &mut self,
        pos: [mw_world::Coord; 3],
    ) -> Option<Option<Vec<u8>>> {
        take_latest_reply(&mut self.net.machine, &mut self.net.replaced, pos)
    }

    /// 取出 `pos` 处的查询失败记录。
    pub(crate) fn take_machine_failed(&mut self, pos: [mw_world::Coord; 3]) -> bool {
        self.net.machine_failed.remove(&pos)
    }

    /// 处理到手的容器和机器内容。
    fn answer(&mut self, game: &mut VoxelGame) -> Result<(), String> {
        if let Some((pos, data)) = self.net.chest.take() {
            let at = BlockPos::new(pos[0], pos[1], pos[2]);
            if self.boxed != Some(at) {
                // 迟到的回话，人已经走了。
            } else if let Err(e) = install(game, at, &data) {
                // 问的时候还是容器，回话到手时本机那格已经不是了（遗物箱取空、被拆）。
                eprintln!("容器内容装不进，当作窗口关了：{e}");
                self.boxed = None;
            }
        }
        let Some(at) = self.opening else {
            return Ok(());
        };
        let pos = [at.x, at.y, at.z];
        if self.take_machine_failed(pos)
            || (self.net.beds != self.opening_beds && game.is_casting_bed(at))
        {
            game.remote_quick_failed(at);
            self.opening = None;
            return Ok(());
        }
        let Some(data) = self.take_machine_reply(pos) else {
            return Ok(());
        };
        self.opening = None;
        self.note_feed_reply(at, data.is_some());
        // 和桌面端一样：先看右键时记下的快速操作，不是机器就改发一次“使用方块”。
        match game.remote_quick(at, data.as_deref()) {
            QuickReply::Done { cmds, .. } => {
                for c in cmds {
                    let id = self.net.factory(pos, c.kind, &c.item, c.count);
                    self.note_feed_command(at, &c, id);
                }
            }
            QuickReply::Open if data.is_none() => {
                self.net.factory(pos, USE, "use", 1);
            }
            QuickReply::Open => {}
            QuickReply::Container { .. } => {}
        }
        Ok(())
    }

    /// 写盘。
    pub(crate) fn save(&self) -> Result<(), String> {
        self.net.save(&self.dir)
    }
}

/// 把服务端回的箱子或熔炉内容装进本机那一格。
fn install(game: &mut VoxelGame, at: BlockPos, data: &[u8]) -> Result<(), String> {
    if game.is_furnace_block(at) {
        return game.install_remote_furnace(at, data);
    }
    let (_, data) = LockWindow::window(data)?;
    game.install_remote_chest(at, data)
}

/// 从 `machine` 或 `replaced` 取出 `pos` 处最新的一份回话，并清掉 `replaced` 中同坐标全部旧条目。
fn take_latest_reply(
    machine: &mut Option<([mw_world::Coord; 3], Option<Vec<u8>>)>,
    replaced: &mut Vec<([mw_world::Coord; 3], Option<Vec<u8>>)>,
    pos: [mw_world::Coord; 3],
) -> Option<Option<Vec<u8>>> {
    if let Some((_, data)) = machine.take_if(|(p, _)| *p == pos) {
        replaced.retain(|(p, _)| *p != pos);
        return Some(data);
    }
    let idx = replaced.iter().rposition(|(p, _)| *p == pos)?;
    let data = replaced.remove(idx).1;
    replaced.retain(|(p, _)| *p != pos);
    Some(data)
}

#[cfg(test)]
mod tests {
    use super::take_latest_reply;

    #[test]
    fn take_latest_reply_returns_newest_replaced_and_purges_stale_same_pos() {
        let target = [1, 2, 3];
        let other = [4, 5, 6];
        let mut machine = Some((other, Some(vec![9])));
        let mut replaced = vec![
            (target, Some(vec![1])),
            (other, Some(vec![8])),
            (target, Some(vec![2])),
        ];
        assert_eq!(
            take_latest_reply(&mut machine, &mut replaced, target),
            Some(Some(vec![2]))
        );
        assert_eq!(machine, Some((other, Some(vec![9]))));
        assert_eq!(replaced, vec![(other, Some(vec![8]))]);
    }

    #[test]
    fn take_latest_reply_prefers_machine_and_purges_replaced_for_same_pos() {
        let target = [1, 2, 3];
        let other = [4, 5, 6];
        let mut machine = Some((target, Some(vec![3])));
        let mut replaced = vec![
            (target, Some(vec![1])),
            (other, Some(vec![8])),
            (target, Some(vec![2])),
        ];
        assert_eq!(
            take_latest_reply(&mut machine, &mut replaced, target),
            Some(Some(vec![3]))
        );
        assert!(machine.is_none());
        assert_eq!(replaced, vec![(other, Some(vec![8]))]);
    }
}
