//! 读写机器：问服务端、发工厂命令。

use crate::bot::{Bot, Stuck};
use mw_play::{MachineWindow, PipeWindow};
use mw_player::FrameInput;
use mw_world::BlockPos;

/// 工厂命令编码：选配方、从输入口取回。
pub(crate) const INSERT: u8 = 0;
const TAKE: u8 = 2;
const USE: u8 = 5;
const CONFIGURE: u8 = 6;
const CHOOSE: u8 = 3;
const WITHDRAW: u8 = 4;

impl Bot {
    /// 窗口说筛分台在等人手筛就右键一下。
    pub(crate) fn sift_if_waiting(
        &mut self,
        at: BlockPos,
        shown: Option<&MachineWindow>,
    ) -> Result<(), Stuck> {
        if shown.is_some_and(|w| w.reason == mw_play::HAND_SIEVE) {
            self.order(at, USE, "use", 1)?;
            self.diary.all.clicks += 1;
        }
        Ok(())
    }

    /// `at` 处机器的窗口内容；那里不是机器为 `None`。
    pub(crate) fn window(&mut self, at: BlockPos) -> Option<MachineWindow> {
        self.await_server();
        let pos = [at.x, at.y, at.z];
        self.link.net.query_machine(pos);
        for _ in 0..500 {
            self.tick(FrameInput::default());
            let link = &mut self.link;
            if link.take_machine_failed(pos) {
                return None;
            }
            if let Some(data) = link.take_machine_reply(pos) {
                let data = data?;
                let (_, data) = mw_play::LockWindow::window(&data).ok()?;
                let inner = PipeWindow::split_covers(data).map_or(data, |(_, d)| d);
                return MachineWindow::decode(inner).ok();
            }
        }
        self.diary.note("机器内容一直没回来");
        None
    }

    /// 机器停着的原因，给报告用。
    pub(crate) fn why(&mut self, at: BlockPos) -> String {
        self.window(at)
            .map_or_else(String::new, |w| self.game.window_status(&w, &self.items))
    }

    /// 把原料格里的 `key` 取回背包。放不下的留在机器里。
    pub(crate) fn withdraw(&mut self, at: BlockPos, key: &str, n: u32) -> Result<(), Stuck> {
        self.order(at, WITHDRAW, key, n)
    }

    /// 在窗口里把背包的 `key` 放进原料格。右键放不进去的厂房进料口走这里。
    pub(crate) fn insert(&mut self, at: BlockPos, key: &str, n: u32) -> Result<(), Stuck> {
        let before = self.have(key);
        self.order(at, INSERT, key, n)?;
        // 背包下一轮同步才到。不等它减掉，下一次投料会把这次扣的数算成自己放进去的。
        for _ in 0..200 {
            if self.have(key) != before {
                break;
            }
            self.tick(FrameInput::default());
        }
        Ok(())
    }

    /// 按名字从出货格取至多 `n` 件，返回背包多了几件。没有机器窗口的台子走这里。
    pub(crate) fn take_named(&mut self, at: BlockPos, key: &str, n: u32) -> u32 {
        let had = self.have(key);
        if self.order(at, TAKE, key, n).is_ok() {
            for _ in 0..200 {
                if self.have(key) != had {
                    break;
                }
                self.tick(FrameInput::default());
            }
        }
        self.have(key).saturating_sub(had)
    }

    /// 在窗口里点成品取走；多方块控制器蹲下右键不给快捷取件，走这里。
    pub(crate) fn take_outputs(&mut self, at: BlockPos) -> Result<(), Stuck> {
        let made = self.window(at).map_or(Vec::new(), |w| w.outputs);
        for (key, n) in made {
            self.order(at, TAKE, &key, n)?;
        }
        Ok(())
    }

    /// 使用不开窗口的方块（创造电源换档之类）。桌面端右键查不到窗口时发的就是它。
    /// 发一条设置命令（贴面件之类），文本见 `mw_mod_factory` 的面件设置。
    pub(crate) fn configure(&mut self, at: BlockPos, spec: &str) -> Result<(), Stuck> {
        self.order(at, CONFIGURE, spec, 1)
    }

    pub(crate) fn use_block(&mut self, at: BlockPos) -> Result<(), Stuck> {
        self.order(at, USE, "use", 1)
    }

    /// 给机器指定配方。
    pub(crate) fn set_recipe(&mut self, at: BlockPos, id: u32) -> Result<(), Stuck> {
        self.order(at, CHOOSE, &format!("recipe:{id}"), 1)
    }

    /// 判断 `at` 处是否为库网基础站点方块。
    #[allow(dead_code)]
    pub(crate) fn is_vault_station_at(&self, at: BlockPos) -> bool {
        crate::rigs::is_vault_station(self.name(at))
    }

    /// 判断 `at` 处是否为可访问的库网终端。
    #[allow(dead_code)]
    pub(crate) fn is_vault_terminal_at(&self, at: BlockPos) -> bool {
        crate::rigs::is_vault_terminal(self.name(at))
    }

    /// 判断 `at` 处是否为库网盘架。
    #[allow(dead_code)]
    pub(crate) fn is_vault_rack_at(&self, at: BlockPos) -> bool {
        crate::rigs::is_vault_rack(self.name(at))
    }

    /// 查找距离当前位置最近的已摆放库网基础站点（如 `vault_hub_core`、`vault_rack`、`vault_term`）。
    #[allow(dead_code)]
    pub(crate) fn placed_vault_station(&self, kind: &str) -> Option<BlockPos> {
        let want = crate::rigs::strip_ns(kind);
        let me = self.feet();
        self.mine
            .iter()
            .map(|p| BlockPos::new(p[0], p[1], p[2]))
            .filter(|&p| {
                let live = crate::rigs::strip_ns(self.name(p));
                let remembered = self
                    .placed_as
                    .get(&[p.x, p.y, p.z])
                    .map(|s| crate::rigs::strip_ns(s));
                live == want || remembered == Some(want)
            })
            .min_by(|a, b| {
                crate::path::mid(*a)
                    .distance(me)
                    .total_cmp(&crate::path::mid(*b).distance(me))
            })
    }

    /// 在 `origin` 处补齐最小可用库网基础站点簇（控制核 + 盘架 + 终端）。
    #[allow(dead_code)]
    pub(crate) fn ensure_vault_cluster(
        &mut self,
        origin: BlockPos,
        depth: u32,
    ) -> Result<Vec<(&'static str, BlockPos)>, Stuck> {
        let layout = crate::rigs::vault_cluster_layout(origin);
        for &(item, pos) in &layout {
            if self.rig_module_present(item, pos) {
                continue;
            }
            self.obtain(item, 1, depth + 1)?;
            self.keep(item, 1);
            let res = self.place_rig_module(item, pos);
            self.release(item, 1);
            res?;
        }
        Ok(layout)
    }

    /// 面向并访问库网终端，返回终端窗口内容（若服务端未返回窗口则为 `Ok(None)`）。
    #[allow(dead_code)]
    pub(crate) fn access_vault_terminal(
        &mut self,
        at: BlockPos,
    ) -> Result<Option<MachineWindow>, Stuck> {
        if !self.is_vault_terminal_at(at) {
            return Err(format!("{} 不是库网终端", self.name(at)));
        }
        self.face(at)?;
        Ok(self.window(at))
    }
}
