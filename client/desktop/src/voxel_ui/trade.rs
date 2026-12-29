//! 村民与流浪商人交易窗口：13 行当五级阶位、折扣徽标、确定性货单与一键补料快捷交易按钮。

use super::VoxelUi;
use mw_play::village::{OfferRow, Side, TraderSummary};
use mw_play::VoxelGame;
use mw_ui::i18n::{tr, tr_args};
use mw_ui::UiAction;

/// 按钮序号对应的操作。
pub(super) enum TradeAction {
    Single(String),
    Quick(String, u32),
}

/// 开着的交易窗口。
pub(super) struct Open {
    villager: u64,
    /// 按钮顺序对应的条目动作（普通卡片单手成交，快捷按钮一键补料批量成交）。
    offers: Vec<TradeAction>,
}

fn meta_label(meta_tag: Option<&str>) -> Option<String> {
    let tag = meta_tag?;
    let key = match tag {
        "map:temple" => "ui.trade.map.temple",
        "map:mansion" => "ui.trade.map.mansion",
        "map:trial" => "ui.trade.map.trial",
        "map:camp" => "ui.trade.map.camp",
        "scroll:tool" => "ui.trade.scroll.tool",
        "scroll:armor" => "ui.trade.scroll.armor",
        "scroll:weapon" => "ui.trade.scroll.weapon",
        "scroll:master" => "ui.trade.scroll.master",
        _ => return Some(tag.to_owned()),
    };
    Some(tr(key))
}

fn label(row: &OfferRow) -> String {
    let key = match row.side {
        Side::Sell => "ui.trade.sell",
        Side::Buy => "ui.trade.buy",
    };
    let args = [
        ("item", row.item.as_str()),
        ("count", &row.count.to_string()),
        ("coins", &row.coins.to_string()),
    ];
    let mut text = tr_args(key, &args);
    if row.sold_out {
        text.push_str(&tr("ui.trade.sold_out"));
    } else if !row.ready {
        text.push_str(&tr("ui.trade.short"));
    }
    text
}

fn tier_label(summary: &TraderSummary) -> String {
    if summary.is_wandering {
        return tr("ui.trade.wandering_trader");
    }
    let tier_name = tr(summary.tier.label_key());
    let xp_text = match summary.next_xp {
        Some(next) => tr_args(
            "ui.trade.xp",
            &[("xp", &summary.xp.to_string()), ("next", &next.to_string())],
        ),
        None => tr_args("ui.trade.xp_max", &[("xp", &summary.xp.to_string())]),
    };
    format!("Lv.{} {tier_name} · {xp_text}", summary.tier.level())
}

impl VoxelUi {
    /// 右键了村民或流浪商人就开窗。
    pub(super) fn open_requested_trade(&mut self, game: &mut VoxelGame) {
        let Some(villager) = game.take_trade_request() else {
            return;
        };
        self.trading = Some(Open {
            villager,
            offers: Vec::new(),
        });
        if self.show_trade(game) {
            self.ui.notify(UiAction::Opened);
        }
    }

    /// 交易窗口是否开着。
    pub(crate) fn trading(&self) -> bool {
        self.trading.is_some()
    }

    /// 按下第 `i` 个按钮：单手成交或一键补料批量成交。
    pub(crate) fn trade(&mut self, game: &mut VoxelGame, i: usize) {
        let Some(open) = self.trading.as_ref() else {
            return;
        };
        let id = open.villager;
        match open.offers.get(i) {
            Some(TradeAction::Single(offer)) => {
                let offer = offer.clone();
                self.ui.with_survival(|s| game.trade(id, &offer, s));
            }
            Some(TradeAction::Quick(offer, lots)) => {
                let (offer, lots) = (offer.clone(), *lots);
                self.ui
                    .with_survival(|s| game.trade_batch(id, &offer, lots, s));
            }
            None => return,
        }
        self.show_trade(game);
    }

    /// 每帧刷新开着的窗口。
    pub(super) fn refresh_trade(&mut self, game: &VoxelGame) {
        if self.trading.is_some() && self.ui.ui.site_open() {
            self.show_trade(game);
        }
    }

    /// 摆页。商人不在了就关掉并返回假。
    fn show_trade(&mut self, game: &VoxelGame) -> bool {
        let Some(id) = self.trading.as_ref().map(|o| o.villager) else {
            return false;
        };
        let Some(summary) = game.trader_summary(id) else {
            self.trading = None;
            self.ui.ui.close();
            self.ui.notify(UiAction::Closed);
            return false;
        };
        let offers = self.ui.with_survival(|s| game.villager_offers(id, s));
        let job = summary
            .profession
            .map_or_else(|| tr("ui.trade.wandering_trader"), |p| tr(p.label_key()));
        let display_name = if summary.name.is_empty() {
            job.clone()
        } else {
            summary.name.clone()
        };
        let title = if summary.is_wandering {
            job.clone()
        } else {
            tr_args(
                "ui.trade.title",
                &[("name", display_name.as_str()), ("job", &job)],
            )
        };
        let coins_val = game.coins();
        let coins = tr_args("ui.trade.coins", &[("coins", &coins_val.to_string())]);
        let tier_txt = tier_label(&summary);

        let mut buttons: Vec<String> = offers.iter().map(label).collect();
        let mut actions: Vec<TradeAction> = offers
            .iter()
            .map(|o| TradeAction::Single(o.offer.clone()))
            .collect();
        let mut quick_indices = Vec::with_capacity(offers.len());
        for o in &offers {
            if o.ready && !o.sold_out && o.quick_lots > 0 {
                let idx = buttons.len();
                let qtxt = if o.quick_lots > 1 {
                    tr_args(
                        "ui.site.trade.quick_batch",
                        &[("n", &o.quick_lots.to_string())],
                    )
                } else {
                    tr("ui.site.trade.quick")
                };
                buttons.push(qtxt);
                actions.push(TradeAction::Quick(o.offer.clone(), o.quick_lots));
                quick_indices.push(Some(idx));
            } else {
                quick_indices.push(None);
            }
        }
        let metas: Vec<Option<String>> = offers
            .iter()
            .map(|o| meta_label(o.meta_tag.as_deref()))
            .collect();

        self.ui.ui.open_site(title, vec![coins.clone()], buttons);
        let cards = build_cards(&offers, &quick_indices, &metas, self.items_opt());
        self.ui
            .ui
            .set_site_view(mw_ui::SiteView::Trade(mw_ui::site_screen::TradeView {
                villager_name: display_name,
                profession: job,
                coins_label: coins,
                coins_value: coins_val,
                tier_label: tier_txt,
                cured_stacks: summary.cured_stacks,
                hero_active: summary.hero_active,
                offers: cards,
            }));
        if let Some(open) = self.trading.as_mut() {
            open.offers = actions;
        }
        true
    }

    #[cfg(feature = "factory")]
    fn items_opt(&self) -> Option<&mw_items::ItemRegistry> {
        Some(self.ui.items())
    }

    #[cfg(not(feature = "factory"))]
    fn items_opt(&self) -> Option<&mw_items::ItemRegistry> {
        None
    }
}

fn build_cards(
    offers: &[OfferRow],
    quick_indices: &[Option<usize>],
    metas: &[Option<String>],
    items: Option<&mw_items::ItemRegistry>,
) -> Vec<mw_ui::site_screen::TradeOfferView> {
    offers
        .iter()
        .enumerate()
        .map(|(action_idx, o)| {
            #[cfg(feature = "factory")]
            let (item, color) = items.map_or((None, [160, 150, 120]), |reg| {
                super::site_view::find_item(reg, &o.item)
            });
            #[cfg(not(feature = "factory"))]
            let (item, color) = {
                let _ = items;
                (None, [160, 150, 120])
            };
            mw_ui::site_screen::TradeOfferView {
                item,
                color,
                name: o.item.clone(),
                count: o.count,
                coins: o.coins,
                side: match o.side {
                    Side::Sell => mw_ui::site_screen::TradeSide::Sell,
                    Side::Buy => mw_ui::site_screen::TradeSide::Buy,
                },
                ready: o.ready,
                sold_out: o.sold_out,
                action_idx,
                tier: o.tier,
                remaining: o.remaining,
                daily_limit: o.daily_limit,
                discount_permille: o.discount_permille,
                predictable: o.predictable,
                meta_label: metas.get(action_idx).cloned().flatten(),
                quick_lots: o.quick_lots,
                quick_action_idx: quick_indices.get(action_idx).copied().flatten(),
            }
        })
        .collect()
}
