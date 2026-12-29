//! 将 `SitePage` 分类并翻译为 `mw-ui` 的六大专题视图模型（严守联机协议与业务规则零改动）。

mod bio;
mod console;
mod essence;
mod power;

use mw_items::{ItemId, ItemRegistry};
use mw_play::{SiteAction, SitePage, SiteValue};
use mw_ui::i18n::item_def_name;
use mw_ui::machine::Tone;
use mw_ui::site_screen::{
    BlueprintItem, BlueprintView, GeneralView, SiteLayout, SiteView, TradeOfferView, TradeSide,
    TradeView,
};

/// 根据 `SitePage.kind` 归类到对应专题布局。
pub(super) fn classify(kind: &str, actions: &[SiteAction]) -> SiteLayout {
    match kind {
        kind if console::spec(kind).is_some() || console::crowded(actions) => SiteLayout::Console,
        "station" => SiteLayout::PowerStation,
        "greenhouse_t3" | "greenhouse_t4" | "farm_manager" | "apiary_wood"
        | "apiary_industrial" | "pond" | "large_pond" | "trap" | "nursery" | "sap_tap"
        | "rain_catcher" | "planter" | "lab" => SiteLayout::BioFarm,
        "altar" | "infusion" | "furnace" | "essence_terminal" | "essence_tank" | "essence_port"
        | "essence_bench" | "beam" | "charger" | "augment_pod" | "brew" | "distill"
        | "life_core" | "reactor" | "lattice" | "research" | "industry_research" => {
            SiteLayout::EssenceResearch
        }
        _ => SiteLayout::General,
    }
}

pub(super) fn find_item(items: &ItemRegistry, key_or_name: &str) -> (Option<ItemId>, [u8; 3]) {
    let bare = key_or_name.strip_prefix("base:").unwrap_or(key_or_name);
    let id = items
        .id(key_or_name)
        .or_else(|| items.id(&format!("base:{bare}")))
        .or_else(|| {
            items.ids().find(|&i| {
                let def = items.get(i);
                def.name == key_or_name || item_def_name(def) == key_or_name
            })
        });
    let color = id.map_or([120, 140, 160], |i| {
        let c = items.get(i).color;
        [
            ((c >> 16) & 0xff) as u8,
            ((c >> 8) & 0xff) as u8,
            (c & 0xff) as u8,
        ]
    });
    (id, color)
}

pub(super) fn parse_pair_ratio(text: &str) -> Option<(f32, usize, usize)> {
    let (a, b) = text.split_once('/')?;
    let cur = a.trim().parse::<f32>().ok()?;
    let max = b.trim().parse::<f32>().ok()?;
    (max > 0.0).then_some(((cur / max).clamp(0.0, 1.0), cur as usize, max as usize))
}

pub(super) fn split_label_val(row: &str) -> (String, String) {
    if let Some((k, v)) = row.split_once('：').or_else(|| row.split_once(": ")) {
        (k.trim().to_owned(), v.trim().to_owned())
    } else {
        (row.to_owned(), String::new())
    }
}

fn build_blueprint(
    page: &SitePage,
    rows: &[String],
    tones: &[Tone],
    actions: &[SiteAction],
    items: &ItemRegistry,
) -> BlueprintView {
    let mut bp_items = Vec::new();
    let mut notes = Vec::new();
    for (i, ((key, val), text)) in page.rows.iter().zip(rows).enumerate() {
        let tone = tones.get(i).copied().unwrap_or(Tone::Quiet);
        // 调参台选中的设备、出废品的工序只是说明，不是缺的料；要按原顺序和后面几行挨着。
        let note = matches!(&**key, "proc_machine" | "plant_loss_at");
        if let (SiteValue::Item(k), false) = (val, note) {
            let (id, color) = find_item(items, k);
            bp_items.push(BlueprintItem {
                item: id,
                color,
                name: text.clone(),
                needed: 1,
            });
        } else if key != "gap" {
            notes.push((text.clone(), tone));
        }
    }
    BlueprintView {
        layers: Vec::new(),
        items: bp_items,
        total_missing: 0,
        wrong_count: 0,
        single_layer: false,
        selected_layer: 0,
        gap_look_idx: actions.iter().position(|a| a.key == "gap_look"),
        gap_toggle_idx: actions
            .iter()
            .position(|a| a.key == "gap_hide" || a.key == "gap_show"),
        gap_hidden: actions.iter().any(|a| a.key == "gap_show"),
        primary_action_idx: actions
            .iter()
            .position(|a| a.key.starts_with("print_") || a.key == "switch_on"),
        hall_action_idx: None,
        legend: default_legend(),
        notes,
    }
}

/// 蓝图四色图例默认文字。
pub(super) fn default_legend() -> [String; 4] {
    [
        mw_ui::i18n::tr("ui.site.bp.legend_present"),
        mw_ui::i18n::tr("ui.site.bp.legend_missing"),
        mw_ui::i18n::tr("ui.site.bp.legend_wrong"),
        mw_ui::i18n::tr("ui.site.bp.legend_controller"),
    ]
}

/// 构造村民交易专题视图（保留兼容入口）。
#[allow(dead_code)]
pub(super) fn build_trade(
    villager_name: String,
    profession: String,
    coins_label: String,
    coins_value: u64,
    offers: &[mw_play::village::OfferRow],
    items: &ItemRegistry,
) -> SiteView {
    let cards = offers
        .iter()
        .enumerate()
        .map(|(action_idx, o)| {
            let (item, color) = find_item(items, &o.item);
            TradeOfferView {
                item,
                color,
                name: o.item.clone(),
                count: o.count,
                coins: o.coins,
                side: match o.side {
                    mw_play::village::Side::Sell => TradeSide::Sell,
                    mw_play::village::Side::Buy => TradeSide::Buy,
                },
                ready: o.ready,
                sold_out: o.sold_out,
                action_idx,
                tier: o.tier,
                remaining: o.remaining,
                daily_limit: o.daily_limit,
                discount_permille: o.discount_permille,
                predictable: o.predictable,
                meta_label: o.meta_tag.clone(),
                quick_lots: o.quick_lots,
                quick_action_idx: None,
            }
        })
        .collect();
    SiteView::Trade(TradeView {
        villager_name,
        profession,
        coins_label,
        coins_value,
        tier_label: String::new(),
        cured_stacks: 0,
        hero_active: false,
        offers: cards,
    })
}

/// 将 `SitePage` 翻译为对应专题视图。
pub(super) fn build_view(
    page: &SitePage,
    rows: &[String],
    tones: &[Tone],
    actions: &[SiteAction],
    items: &ItemRegistry,
    held: &dyn Fn(ItemId) -> u32,
) -> SiteView {
    match classify(&page.kind, actions) {
        SiteLayout::PowerStation => SiteView::Power(power::build(page, rows, tones, actions)),
        SiteLayout::Blueprint => {
            SiteView::Blueprint(build_blueprint(page, rows, tones, actions, items))
        }
        SiteLayout::BioFarm => SiteView::Bio(bio::build(page, rows, tones, actions, items)),
        SiteLayout::EssenceResearch => {
            SiteView::Essence(essence::build(page, rows, tones, actions))
        }
        SiteLayout::Console => {
            SiteView::Console(console::build(page, rows, tones, actions, items, held))
        }
        SiteLayout::Trade => SiteView::General(GeneralView::default()),
        SiteLayout::General => {
            let transfer_indices = actions
                .iter()
                .enumerate()
                .filter_map(|(i, a)| {
                    let key = &a.key;
                    let moves = mw_play::parse_put(key).is_some()
                        || mw_play::parse_take(key).is_some()
                        || mw_play::parse_draw(key).is_some();
                    moves.then_some(i)
                })
                .collect();
            SiteView::General(GeneralView {
                transfer_indices,
                show_group_headers: false,
            })
        }
    }
}
