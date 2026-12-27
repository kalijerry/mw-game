//! “获取方式”和“其他用途”两个页签：配方表之外的来历，取自配方站资料里的来源表。

use mw_items::source::{SourceBook, Use};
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
    }
}
