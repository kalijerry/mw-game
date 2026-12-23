//! 窗口里的动作：右键开箱子和熔炉、按界面记下的格子操作动格子、记容器内容。
//!
//! 脚本给出的是界面会记下的 [`SlotOp`]，两边都经 `mw-net-glue` 翻成动作。

use crate::side::Side;
use mw_items::ItemStack;
use mw_net_glue::{translate, window_cmd, Window};
use mw_play::FURNACE_SLOTS;
use mw_ui::slot_ops::SlotOp;
use mw_ui::slots::Region;

/// 界面记下的一次格子操作。
pub fn op(region: Region, kind: u8, slot: usize, button: u8, count: u32) -> SlotOp {
    SlotOp {
        region,
        kind,
        slot: slot as u16,
        slot2: 0,
        button,
        count,
    }
}

impl Side {
    /// 右键准星指着的箱子或熔炉，等窗口内容到手。
    pub fn open_box(&mut self) {
        self.asked = None;
        self.click();
        self.boxed = Some(self.asked.expect("右键没有打开容器"));
        self.refresh_box();
    }

    /// 联机局向服务端要一次内容装进本机，和桌面端落定后的做法一样。
    fn refresh_box(&mut self) {
        let Some(at) = self.boxed else { return };
        let pos = [at.x, at.y, at.z];
        let Some(net) = &mut self.net else { return };
        net.query_chest(pos);
        self.until("容器内容", |s| {
            s.net.as_ref().is_some_and(|n| n.chest.is_some())
        });
        let (_, data) = self.net.as_mut().and_then(|n| n.chest.take()).unwrap();
        if self.game.is_furnace_block(at) {
            self.game.install_remote_furnace(at, &data).unwrap();
        } else {
            let (_, data) = mw_play::LockWindow::window(&data).unwrap();
            self.game.install_remote_chest(at, data).unwrap();
        }
    }

    /// 关掉窗口。
    pub fn close_box(&mut self) {
        self.boxed = None;
    }

    /// 在打开着的窗口（没开容器就是背包窗口）里做一批格子操作。
    pub fn slots(&mut self, ops: &[SlotOp]) {
        let window = match self.boxed {
            Some(p) if self.game.is_furnace_block(p) => Window::Furnace([p.x, p.y, p.z]),
            Some(p) => Window::Container([p.x, p.y, p.z]),
            None => Window::Inventory,
        };
        let aim = self.game.throw_aim();
        for action in translate(ops, window).expect("这批操作两边都有对应动作") {
            match &mut self.net {
                Some(net) => {
                    net.command(window_cmd(action, aim).expect("窗口动作"));
                }
                None => self.game.queue_action(action),
            }
            self.settle();
        }
        self.refresh_box();
    }

    /// 快捷栏或主背包里第一格放着 `key` 的格号。
    pub fn slot_of(&self, key: &str) -> usize {
        let item = self.items.id(key).expect(key);
        (0..self.inv.inv.len())
            .find(|&i| self.inv.inv.get(i).is_some_and(|s| s.item == item))
            .expect(key)
    }

    /// 一个空着的主背包格。
    pub fn empty_slot(&self) -> usize {
        (9..self.inv.inv.len())
            .find(|&i| self.inv.inv.get(i).is_none())
            .expect("背包有空格")
    }

    pub fn describe(&self, stack: Option<ItemStack>) -> String {
        stack.map_or_else(String::new, |s| {
            format!("{}×{}", self.items.get(s.item).key, s.count)
        })
    }

    /// 记打开着的容器里每一格。
    pub fn see_box(&mut self, label: &str) {
        let at = self.boxed.expect("容器开着");
        let slots: Vec<Option<ItemStack>> = if self.game.is_furnace_block(at) {
            let shared = self.game.furnace_at(at).expect("熔炉");
            let f = shared.read().unwrap();
            (0..FURNACE_SLOTS).map(|i| f.slot(i)).collect()
        } else {
            let shared = self.game.chest_at(at).expect("箱子");
            let chest = shared.read().unwrap();
            chest.slots().to_vec()
        };
        let text: Vec<String> = slots
            .into_iter()
            .enumerate()
            .filter(|(_, s)| s.is_some())
            .map(|(i, s)| format!("{i}:{}", self.describe(s)))
            .collect();
        self.seen.push((label.into(), text.join(" ")));
    }

    /// 记主背包的一格。
    pub fn see_slot(&mut self, label: &str, slot: usize) {
        let text = self.describe(self.inv.inv.get(slot));
        self.seen.push((label.into(), text));
    }
}
