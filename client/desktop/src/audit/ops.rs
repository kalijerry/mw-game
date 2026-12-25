//! 自查里摆场景和等回话的操作：全部走服务端指令，和玩家在单机里打指令一样。

use super::Audit;
use mw_player::FrameInput;
use mw_world::{BlockId, BlockPos, BlockRegistry, Body, AIR};
use std::time::{Duration, Instant};

/// 服务端两拍多一点。
const TWO_TICKS: Duration = Duration::from_millis(120);
/// 等服务端回话最多这么久。
const PATIENCE: Duration = Duration::from_secs(60);
impl Audit {
    /// 走帧直到 `done`。
    fn until(&mut self, what: &str, done: impl Fn(&Self) -> bool) -> Result<(), String> {
        let deadline = Instant::now() + PATIENCE;
        while !done(self) {
            if Instant::now() > deadline {
                return Err(format!("迟迟等不到：{what}"));
            }
            self.idle(1);
        }
        Ok(())
    }

    /// 走帧走满这么久（墙钟）。
    pub(crate) fn wait_secs(&mut self, secs: f32) {
        let start = Instant::now();
        while start.elapsed().as_secs_f32() < secs {
            self.idle(1);
        }
    }

    /// 走完一次往返：服务端至少过了两拍，发出的命令都有了结论。
    /// 返回这段时间里要显示的提示。
    pub(crate) fn sync(&mut self) -> Vec<String> {
        let start = Instant::now();
        let mut notices = Vec::new();
        while start.elapsed() < TWO_TICKS
            || (!self.link.inv.settled() && start.elapsed() < PATIENCE)
        {
            notices.extend(self.frame(&FrameInput::default()).notices);
            std::thread::sleep(Duration::from_millis(2));
        }
        notices
    }

    /// 发一行斜杠指令，等服务端回话；被拒绝时报错。
    pub(crate) fn command(&mut self, line: &str) -> Result<(), String> {
        let seen = self.link.replies.len();
        self.link.session.send_server_command(line.to_owned());
        self.until(line, |a| a.link.replies.len() > seen)?;
        match &self.link.replies[seen] {
            (false, why) => Err(format!("{line}: {why}")),
            _ => Ok(()),
        }
    }

    /// 让服务端把 `at` 换成 `id`，等画面收到。
    pub(crate) fn put(&mut self, at: BlockPos, id: BlockId) -> Result<(), String> {
        self.until("区块装好", |a| a.game.block(at).is_some())?;
        if self.game.block(at) == Some(id) {
            return Ok(());
        }
        let prev = self.game.block(at);
        let name = match self.game.registry().def(id) {
            Some(def) if id != AIR => def.name.clone(),
            _ => "base:air".into(),
        };
        let set = format!("/setblock {} {} {} {name}", at.x, at.y, at.z);
        match self.command(&set) {
            // 指令不盖装着东西的箱子：照玩家的做法把它打掉，再放。
            Err(why) if why.contains("请先拆除") => {
                self.smash(at)?;
                if id != AIR {
                    self.command(&set)?;
                }
            }
            done => done?,
        }
        let from = Instant::now();
        while self.game.block(at) != Some(id) {
            // 没通电的亮灯之类，服务端放下后马上按规则改回去：格子里有东西就算放下了。
            let settled = self.game.block(at).is_some_and(|b| b != AIR);
            if settled && from.elapsed() > Duration::from_secs(2) {
                break;
            }
            if from.elapsed() > Duration::from_secs(60) {
                return Err(format!("迟迟等不到：放下 {name}"));
            }
            self.idle(1);
        }
        if id != AIR {
            self.wait_body(at, id)?;
        } else if let Some(old) = prev {
            self.wait_cleared(at, old)?;
        }
        Ok(())
    }

    /// 等已载入区块里的整机占位格同步过来。
    pub(crate) fn wait_body(&mut self, at: BlockPos, id: BlockId) -> Result<(), String> {
        let cells = self.body_cells(at, id);
        if cells.is_empty() {
            return Ok(());
        }
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            if cells
                .iter()
                .all(|&c| self.game.block(c).is_none_or(|b| b != AIR))
            {
                return Ok(());
            }
            self.idle(1);
        }
        Ok(())
    }

    /// 等已载入区块里的旧整机占位格同步清掉。
    pub(crate) fn wait_cleared(&mut self, at: BlockPos, id: BlockId) -> Result<(), String> {
        let cells = self.body_cells(at, id);
        if cells.is_empty() {
            return Ok(());
        }
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            if cells
                .iter()
                .all(|&c| self.game.block(c).is_none_or(|b| b == AIR))
            {
                return Ok(());
            }
            self.idle(1);
        }
        Ok(())
    }

    /// 清空背包。
    /// 清掉 `at` 四周和上面一格。指令只改一格，门的上半扇、床的另一头不清掉，下一样就没处放。
    pub(crate) fn clear_around(&mut self, at: BlockPos) -> Result<(), String> {
        for [x, y, z] in (0..18).map(|i| [i % 3 - 1, i / 9, i / 3 % 3 - 1]) {
            self.put(at.offset([x, y, z]), AIR)?;
        }
        Ok(())
    }

    /// `at` 是整机主格时，它占的其余格子。
    fn body_cells(&self, at: BlockPos, id: BlockId) -> Vec<BlockPos> {
        match self.game.registry().body(id) {
            Some(Body::Home(cells)) => cells.iter().map(|c| at.offset(c.at)).collect(),
            _ => Vec::new(),
        }
    }

    /// 创造模式下瞄着这一格按住左键，直到它没了。
    fn smash(&mut self, at: BlockPos) -> Result<(), String> {
        self.aim(glam::Vec3::new(
            at.x as f32 + 0.5,
            at.y as f32 + 0.5,
            at.z as f32 + 0.5,
        ));
        let input = FrameInput {
            attack_held: true,
            creative_break: true,
            ..FrameInput::default()
        };
        let from = Instant::now();
        while self.game.block(at) != Some(AIR) {
            if from.elapsed() > Duration::from_secs(20) {
                return Err(format!("打不掉 {at:?} 处装着东西的箱子"));
            }
            self.frame(&input);
            std::thread::sleep(Duration::from_millis(2));
        }
        Ok(())
    }
    pub(crate) fn clear(&mut self) -> Result<(), String> {
        self.command("/clear")?;
        self.sync();
        Ok(())
    }

    /// 给物品，等背包里看得到。
    pub(crate) fn give(&mut self, key: &str, count: u32) -> Result<(), String> {
        let before = self.held_count();
        self.command(&format!("/give {key} {count}"))?;
        self.until(&format!("拿到 {key}"), |a| a.held_count() > before)
    }

    /// 换生存或创造。
    pub(crate) fn mode(&mut self, mode: crate::survival::Mode) -> Result<(), String> {
        let word = match mode {
            crate::survival::Mode::Creative => "creative",
            _ => "survival",
        };
        self.command(&format!("/gamemode {word}"))?;
        self.vui.ui.set_mode(mode);
        self.sync();
        Ok(())
    }

    /// 服务端认为 `at` 是不是会开窗口的机器（不含仅信息卡的储能柜和空的面件载荷）。
    pub(crate) fn is_machine(&mut self, at: BlockPos) -> Result<bool, String> {
        self.link.asked = Some((at, None));
        self.link.session.query_machine([at.x, at.y, at.z]);
        self.until("机器查询回话", |a| {
            a.link.asked.as_ref().is_some_and(|(_, d)| d.is_some())
        })?;
        let data = self.link.asked.take().and_then(|(_, d)| d.flatten());
        #[cfg(feature = "factory")]
        let data = data.filter(|d| !mw_play::is_storage_card(d)).and_then(|d| {
            match mw_play::PipeWindow::split_covers(&d) {
                Ok((_, inner)) => (!inner.is_empty()).then(|| inner.to_vec()),
                Err(_) => Some(d),
            }
        });
        Ok(data.is_some())
    }
}
