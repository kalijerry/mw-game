//! 站点页：右键基因实验室终端这类站点方块，看状态、按按钮。
//!
//! 单机内容来自 `VoxelGame::site_page_at`，联机来自服务端的窗口查询；这里只做本地化与摆页。
//! 联机按按钮发 `Configure` 命令，设置文本是 `site:<按钮键>`。

use super::machine::{KIND_CONFIGURE, KIND_INSERT, KIND_TAKE, KIND_WITHDRAW};
use super::site_gaps::{self, InspectionTargets};
use super::site_rig::{self, cell_face};
use super::site_tone::tone;
use super::{site_research, site_station, MachineCmd, VoxelUi};
use mw_items::{ItemId, ItemRegistry};
use mw_play::{SitePage, SiteValue, VoxelGame};
use mw_ui::i18n::{tr, tr_args};
use mw_ui::UiAction;
use mw_world::BlockPos;
mod press_infusion;
mod press_site;

/// 搬东西的按钮：文案键、物品名、件数。
fn transfer(key: &str) -> Option<(&'static str, &str, u32)> {
    mw_play::parse_take(key)
        .map(|(item, n)| ("ui.site.act.take", item, n))
        .or_else(|| mw_play::parse_put(key).map(|(item, n)| ("ui.site.act.put", item, n)))
        .or_else(|| mw_play::parse_draw(key).map(|(item, n)| ("ui.site.act.draw", item, n)))
}

/// 背包里每样能放的东西对应哪个按钮；有几档件数时取件数多的。
fn bag_puts(items: &ItemRegistry, actions: &[mw_play::SiteAction]) -> Vec<(ItemId, usize)> {
    let mut all: Vec<(ItemId, u32, usize)> = actions
        .iter()
        .enumerate()
        .filter_map(|(i, a)| {
            let (key, n) = mw_play::parse_put(&a.key)?;
            let id = items.id(key).or_else(|| items.id(&format!("base:{key}")))?;
            Some((id, n, i))
        })
        .collect();
    all.sort_by_key(|&(_, n, _)| std::cmp::Reverse(n));
    all.into_iter().map(|(id, _, i)| (id, i)).collect()
}

/// 开着的站点页。
#[derive(Clone)]
pub(super) struct OpenSite {
    pos: BlockPos,
    pub(super) actions: Vec<mw_play::SiteAction>,
    /// 内容来自服务端时，按钮也要发给服务端。
    remote: bool,
    /// 页面列出的厂房自检目标，关窗后仍高亮，下一次收到页面时更新。
    pub(super) targets: InspectionTargets,
    /// 玩家收起了自检描边。
    pub(super) hidden: bool,
    /// 注谐台上的物品，主材在前；别的页面为空。
    on_table: Vec<String>,
}

/// 搭建清单上一键搭建按钮的键。
pub(super) const ONE_CLICK: &str = "megabuild";
/// 连厂房一起搭的按钮的键。
pub(super) const WITH_HALL: &str = "megabuild_hall";

impl OpenSite {
    pub(super) fn buttons(pos: BlockPos, keys: impl IntoIterator<Item = String>) -> Self {
        let act = |key: String| mw_play::SiteAction {
            key: key.into(),
            target: "".into(),
            op: "".into(),
            args: "".into(),
        };
        Self {
            pos,
            actions: keys.into_iter().map(act).collect(),
            remote: false,
            targets: InspectionTargets::default(),
            hidden: false,
            on_table: Vec::new(),
        }
    }
}

impl VoxelUi {
    /// 联机：服务端回来的站点页。窗口之外的刷新不开页。
    pub(super) fn adopt_site(
        &mut self,
        game: &VoxelGame,
        pos: BlockPos,
        page: &SitePage,
        open: bool,
    ) {
        if open || (self.ui.ui.site_open() && self.open_site_pos() == Some(pos)) {
            self.show_site(game, pos, page, true);
        } else if let Some(site) = self.site_at.as_mut().filter(|s| s.pos == pos) {
            // 窗口已关，只更新还在高亮的自检目标。
            site.targets = InspectionTargets::from_page(page);
        }
        if open {
            self.ui.notify(UiAction::Opened);
        }
    }

    /// 正开着、或自检目标还在高亮的联机站点页位置，供定时刷新。
    pub(super) fn open_site_pos(&self) -> Option<BlockPos> {
        let site = self.site_at.as_ref().filter(|s| s.remote)?;
        (self.ui.ui.site_open() || !site.targets.cells.is_empty()).then_some(site.pos)
    }

    pub(crate) fn show_site(
        &mut self,
        game: &VoxelGame,
        pos: BlockPos,
        page: &SitePage,
        remote: bool,
    ) {
        let rows: Vec<_> = page
            .rows
            .iter()
            .map(|(key, value)| {
                let named = mw_play::goods_name(self.ui.items(), value).map(SiteValue::Text);
                let value = named.as_ref().unwrap_or(value);
                let pantry = site_rig::kitchen_row(key, value, self.ui.items());
                let row = pantry.or_else(|| site_station::row(key, value));
                row.unwrap_or_else(|| site_research::row(key, value))
            })
            .collect();
        // 同一座厂房刷新页面时，描边收着的还收着。
        let before = self.site_at.as_ref().filter(|s| s.pos == pos);
        let hidden = before.is_some_and(|s| s.hidden);
        let targets = InspectionTargets::from_page(page);
        let local = site_gaps::buttons(&targets.cells, hidden);
        let mut actions = [page.actions.clone(), local].concat();
        self.held_puts(&page.kind, &mut actions);
        let items = self.ui.items();
        let buttons = actions
            .iter()
            .map(|a| match transfer(&a.key) {
                _ if cell_face(&a.key).is_some() => cell_face(&a.key).unwrap_or_default(),
                Some((label, item, n)) => {
                    let name = items
                        .id(item)
                        .map(|i| mw_ui::i18n::item_def_name(items.get(i)));
                    let name = name.unwrap_or_else(|| item.to_owned());
                    tr_args(label, &[("item", &name), ("n", &n.to_string())])
                }
                None => {
                    let own = site_station::label(&a.key)
                        .or_else(|| site_rig::label(&a.key, items))
                        .or_else(|| site_gaps::label(&a.key, targets.open_doors));
                    own.unwrap_or_else(|| site_research::button(&a.key))
                }
            })
            .collect();
        self.site_at = Some(OpenSite {
            pos,
            actions,
            remote,
            targets,
            hidden,
            on_table: press_infusion::on_table(page),
        });
        // 厂房设备的每一块用自己的名字，别的站点用这类页面的名字。
        let title = match &*page.kind {
            "piece" | "part" => super::title::title(game, pos),
            kind => tr(&format!("ui.site.title.{kind}")),
        };
        self.ui.ui.open_site(title, rows.clone(), buttons);
        let cells = page.actions.iter().filter(|a| cell_face(&a.key).is_some());
        let tones: Vec<_> = page.rows.iter().map(|(_, v)| tone(v)).collect();
        self.ui.ui.mark_site_rows(tones.clone());
        let acts = &self.site_at.as_ref().unwrap().actions;
        let items = self.ui.items();
        let held = |id| self.ui.player().inv.count(id);
        let view = super::site_view::build_view(page, &rows, &tones, acts, items, &held);
        self.ui.ui.set_site_view(view);
        self.ui.ui.set_site_grid(cells.count());
        // 仓库什么货都收：存入按钮按背包现拼，只给背包用，版面上不画。
        if page.kind == "bay" {
            self.deposit_puts();
        }
        let puts = bag_puts(self.ui.items(), &self.site_at.as_ref().unwrap().actions);
        let capacity = self.ui.player().inv.len();
        self.ui.ui.set_site_bag(capacity, puts);
    }

    /// 告警定位是本地地图操作，不向服务端发送机器设置。
    pub(crate) fn site_bottleneck(&self, index: usize) -> Option<[mw_world::Coord; 3]> {
        if !self.ui.ui.site_open() {
            return None;
        }
        let key = &self.site_at.as_ref()?.actions.get(index)?.key;
        site_station::bottleneck_pos(key)
    }

    /// 开着的页面上键为 `key` 的按钮是第几个。
    pub(crate) fn site_button(&self, key: &str) -> Option<usize> {
        let mut actions = self.site_at.as_ref()?.actions.iter();
        actions.position(|a| &*a.key == key)
    }
}
