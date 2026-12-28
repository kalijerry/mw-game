//! 布景和查服务端：这些用指令和直接查询，不属于被测操作。

use super::*;
use mw_net::TerminalView;

/// 一排设备，玩家在出生点朝南（+z）看；后面一排线缆把它们连成一个库网。
pub(in super::super) const RACK: [i32; 3] = [-2, 0, 2];
pub(in super::super) const TERM: [i32; 3] = [-1, 0, 2];
pub(in super::super) const ENCODER: [i32; 3] = [0, 0, 2];
pub(in super::super) const FEED: [i32; 3] = [1, 0, 2];
pub(in super::super) const CABINET: [i32; 3] = [2, 0, 2];

impl Rig {
    pub(in super::super) fn set_block(&mut self, rel: [i32; 3], block: &str) {
        let pos = self.at(rel);
        let id = self.game.registry().lookup(block).expect(block);
        if self.game.block(pos) != Some(id) {
            let line = format!("/setblock {} {} {} {block}", pos.x, pos.y, pos.z);
            self.command(line, |r| r.game.block(pos) == Some(id));
        }
    }

    /// 给一格液体管道指方向（窗口里的设置命令，不属于被测操作）。
    pub fn point_pipe(&mut self, rel: [i32; 3], arrow: &str) {
        let pos = self.at(rel);
        self.session.send(mw_net::SessionCmd::Factory {
            pos: [pos.x, pos.y, pos.z],
            kind: 6,
            item: arrow.to_owned(),
            count: 1,
            expect_rev: 0,
        });
        self.beats(10);
    }

    /// 铺地、清空、摆好设备和装配台。
    pub fn build(&mut self) {
        for dx in -3..=3 {
            for dz in -1..=3 {
                for dy in 0..3 {
                    self.set_block([dx, dy, dz], "base:air");
                }
                self.set_block([dx, -1, dz], "base:stone");
            }
        }
        for dx in -2..=2 {
            self.set_block([dx, 0, 3], "base:vault_line_light");
        }
        self.set_block([0, 1, 3], "base:vault_assembler");
        self.set_block(RACK, "base:vault_rack");
        self.set_block(TERM, "base:vault_term");
        self.set_block(ENCODER, "base:vault_term_card");
        self.set_block(FEED, "base:vault_term_feed");
        self.set_block(CABINET, "base:rack_cabinet");
        self.beats(10);
    }

    pub fn count(&mut self, key: &str) -> u32 {
        let item = self.game.items().id(key).expect(key);
        self.vui.ui.with_survival(|s| s.inv.inv.count(item))
    }

    fn slot_of(&mut self, key: &str) -> Option<usize> {
        let item = self.game.items().id(key).expect(key);
        self.vui
            .ui
            .with_survival(|s| (0..9).find(|&i| s.inv.inv.get(i).is_some_and(|st| st.item == item)))
    }

    /// 要 `count` 个 `key`（已经有就不要），按数字键拿在手上。
    pub fn hold(&mut self, key: &str, count: u32) {
        if self.slot_of(key).is_none() {
            let want = self.count(key) + count;
            self.command(format!("/give {key} {count}"), |r| r.count(key) >= want);
        }
        let slot = self.slot_of(key).expect("在快捷栏里");
        self.press_slot(slot);
    }

    /// 按数字键，直到手真的换过去（理由同 [`Rig::aim`]）。
    fn press_slot(&mut self, slot: usize) {
        self.until("换手", |r| {
            r.frame(FrameInput {
                slot_key: Some(slot),
                ..Default::default()
            });
            r.vui.ui.with_survival(|s| s.inv.selected) == slot
        });
        self.beats(2);
    }

    /// 换到一个空的快捷栏格。
    pub fn empty_hand(&mut self) {
        let slot = self
            .vui
            .ui
            .with_survival(|s| (0..9).find(|&i| s.inv.inv.get(i).is_none()))
            .expect("有空格");
        self.press_slot(slot);
    }

    /// 服务端走一拍，客户端不插空白帧：按住的键不会松开。
    pub fn server_tick(&mut self) {
        self.auth.tick().expect("推进");
    }

    /// 准星对着一台设备的正面按右键。
    pub fn use_block(&mut self, rel: [i32; 3]) {
        let [x, y, z] = rel.map(|v| v as f32);
        self.aim([x + 0.5, y + 0.5, z]);
        self.right_click();
    }

    /// 服务端此刻的终端内容。
    pub fn server_view(&mut self, rel: [i32; 3]) -> TerminalView {
        let pos = self.at(rel);
        self.session.query_vault([pos.x, pos.y, pos.z], None);
        let deadline = Instant::now() + PATIENCE;
        loop {
            for ev in self.session.poll_events() {
                let open = self.vui.open_box_pos();
                match apply_world(&mut self.game, &self.session, ev, open) {
                    Applied::Left(SessionEvent::VaultContents { pos: at, view })
                        if at == [pos.x, pos.y, pos.z] =>
                    {
                        return view.expect("终端在线");
                    }
                    Applied::Left(ev) => {
                        Wire {
                            session: &self.session,
                            vui: &mut self.vui,
                            game: &mut self.game,
                            inv: &mut self.inv,
                            notices: &mut self.notices,
                        }
                        .handle(ev);
                    }
                    _ => {}
                }
            }
            assert!(Instant::now() < deadline, "终端没有回话");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// 网络里某种物品的数量。
    pub fn stored(&mut self, key: &str) -> u64 {
        let view = self.server_view(TERM);
        view.lines
            .iter()
            .filter(|l| !l.fluid && l.key == key)
            .map(|l| l.count)
            .sum()
    }
}
