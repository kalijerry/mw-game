//! 把场地搭到指定的远处，以及存盘退出后重新打开。

use crate::side::Side;
use glam::DVec3;
use mw_net_glue::Headless;
use mw_world::Coord;
use std::path::{Path, PathBuf};

impl Side {
    /// 进程内服务，场地搭在 `at`。人先以创造模式传送过去，边掉边铺好落脚处，再传送回来站稳。
    pub fn hosted_at(dir: PathBuf, at: [Coord; 3]) -> Self {
        let (net, game) = Headless::open(&dir, crate::cfg(), true).unwrap();
        let mut side = Self::new(game, Some(net), at);
        side.until("进服", |s| s.game.remote_ready());
        side.order("/gamemode creative").unwrap();
        let [x, y, z] = at;
        let go = format!("/tp {x} {y} {z}");
        let floor = format!("/setblock {x} {} {z} base:stone", y - 1);
        // 刚进服时服务端还没收到第一次位置上报，不认得人在哪。
        side.until("传送", |s| s.order(&go).is_ok());
        side.order(&floor).unwrap();
        side.order(&go).unwrap();
        side.prepare();
        side.order("/gamemode survival").unwrap();
        side.lowest = u32::MAX;
        side
    }

    /// 存盘退出，再从同一个目录打开；人应当还在离开的地方。
    pub fn reopen(mut self, dir: &Path) -> Self {
        self.settle();
        let net = self.net.take().expect("只有进程内服务会重开");
        net.save(dir).unwrap();
        let origin = self.origin;
        drop((net, self));
        let (net, game) = Headless::open(dir, crate::cfg(), true).unwrap();
        let mut side = Self::new(game, Some(net), origin);
        side.until("重新进服", |s| s.game.remote_ready());
        side.until("区块到齐", |s| s.game.block(s.at(0, -1, 0)).is_some());
        side.settle();
        side
    }

    /// 眼睛相对场地原点的位置，取到厘米。
    pub fn see_eye(&mut self, label: &str) {
        let from = self.origin.map(|v| v as f64);
        let at = (self.eye - DVec3::from_array(from)).to_array();
        self.seen.push((label.into(), format!("{at:.2?}")));
    }

    /// 发一条指令，等到回执；没成功时返回原因。
    fn order(&mut self, line: &str) -> Result<(), String> {
        let net = self.net.as_mut().unwrap();
        net.replies.clear();
        net.server_command(line.to_owned());
        self.until(line, |s| !s.net.as_ref().unwrap().replies.is_empty());
        let (ok, message) = self.net.as_ref().unwrap().replies[0].clone();
        ok.then_some(()).ok_or(message)
    }
}
