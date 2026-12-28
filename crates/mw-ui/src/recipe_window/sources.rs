//! “获取方式”和“其他用途”两个页签：配方表之外的来历，取自配方站资料里的来源表。

use mw_items::source::{Habitat, SourceBook, Use};
use mw_items::{ItemId, ItemRegistry, ItemStack};

use super::{Card, Cell};

/// 看来源时的页签标识。
pub(crate) const SOURCES: &str = "sources";
/// 看用途时的页签标识。
pub(crate) const OTHER_USES: &str = "other_uses";

/// 这类页签不对应任何工位，点它不会打开“工位全部配方”。
pub(crate) fn is_pseudo(station: &str) -> bool {
    station == SOURCES || station == OTHER_USES
}

/// 一张来历卡要的内容。
pub(crate) struct Origin<'a> {
    needs: &'a [String],
    product: Option<ItemId>,
    note: &'a str,
    habitat: Option<&'a Habitat>,
    pub(super) category: &'static str,
}

/// `item` 的来历（`uses` 为真时是配方表之外用到它的地方）。
pub(crate) fn origins<'a>(
    book: &'a SourceBook,
    reg: &ItemRegistry,
    item: ItemId,
    uses: bool,
) -> Vec<Origin<'a>> {
    let key = reg.get(item).key.as_str();
    if uses {
        let origin = |u: Use<'a>| Origin {
            needs: &u.source.needs,
            product: u.product.and_then(|p| reg.id(p)),
            note: &u.source.note,
            habitat: None,
            category: OTHER_USES,
        };
        book.uses(key).into_iter().map(origin).collect()
    } else {
        book.of(key)
            .iter()
            .map(|s| Origin {
                needs: &s.needs,
                product: Some(item),
                note: &s.note,
                habitat: s.habitat.as_ref(),
                category: SOURCES,
            })
            .collect()
    }
}

pub(crate) fn card(origin: &Origin<'_>, reg: &ItemRegistry) -> Card {
    let cell = |id: ItemId| Cell::Item {
        stack: ItemStack::new(id, 1),
        missing: false,
    };
    // 同一样要几件就合成一格标数量。
    let mut needs: Vec<(ItemId, u32)> = Vec::new();
    for id in origin.needs.iter().filter_map(|k| reg.id(k)) {
        match needs.iter_mut().find(|n| n.0 == id) {
            Some(n) => n.1 += 1,
            None => needs.push((id, 1)),
        }
    }
    Card {
        recipe: None,
        inputs: needs
            .into_iter()
            .map(|(id, n)| Cell::Item {
                stack: ItemStack::new(id, n),
                missing: false,
            })
            .collect(),
        outputs: origin.product.map(cell).into_iter().collect(),
        shapeless: false,
        process: None,
        craftable: None,
        min_tier: None,
        note: Some(crate::i18n::tr(origin.note)),
        details: origin.habitat.map_or_else(Vec::new, |h| details(h, reg)),
    }
}

/// 分布写成几行字：高度、生态、工具。
fn details(h: &Habitat, reg: &ItemRegistry) -> Vec<String> {
    use crate::i18n::{tr, tr_args};
    let mut lines = vec![tr(&h.place)];
    if let Some((low, high)) = h.heights {
        let (low, high) = (low.to_string(), high.to_string());
        let mut line = tr_args("ui.habitat.heights", &[("low", &low), ("high", &high)]);
        if let Some((a, b)) = h.peak {
            let (a, b) = (a.to_string(), b.to_string());
            line.push_str(&tr_args("ui.habitat.peak", &[("low", &a), ("high", &b)]));
        }
        lines.push(line);
    }
    let names: Vec<String> = h.biomes.iter().map(|k| tr(k)).collect();
    let head = if h.except {
        "ui.habitat.except"
    } else {
        "ui.habitat.biomes"
    };
    if names.is_empty() {
        let any = tr("ui.habitat.any_biome");
        lines.push(tr_args(head, &[("list", &any)]));
    } else {
        // 每行最多放四个，写不下的另起一行。
        for (i, group) in names.chunks(4).enumerate() {
            let list = group.join(&tr("ui.habitat.separator"));
            lines.push(if i == 0 {
                tr_args(head, &[("list", &list)])
            } else {
                list
            });
        }
    }
    if let Some(tool) = h.tool.as_deref().and_then(|k| reg.id(k)) {
        let name = crate::i18n::item_def_name(reg.get(tool));
        lines.push(tr_args("ui.habitat.tool", &[("tool", &name)]));
    }
    lines
}
