//! 联机页开着时听局域网广播，把听到的世界交给标题菜单。

use super::TitleScene;
use mw_ui::i18n::tr_args;
use mw_ui::LanEntry;

impl TitleScene {
    pub(super) fn listen_lan(&mut self) {
        if !self.title.on_connect_page() {
            self.lan = None;
            return;
        }
        if self.lan.is_none() {
            // 端口被占时没有列表，仍可手动填地址。
            self.lan = mw_local_host::discover();
        }
        let Some(lan) = &mut self.lan else {
            return;
        };
        let worlds = lan.poll().into_iter().map(|w| LanEntry {
            addr: w.addr.to_string(),
            label: tr_args("desk.lan.entry", &[("host", &w.host), ("world", &w.world)]),
        });
        self.title.set_lan_worlds(worlds.collect());
    }
}
