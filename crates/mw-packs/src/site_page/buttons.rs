//! 放入、取出、取回三类按钮：键怎么拼、怎么解开。

use super::{SiteAction, SitePage};

/// 取出按钮的键前缀，后接 `物品名:件数`。客户端据此发工厂的取出命令，不走站点命令。
pub const TAKE_PREFIX: &str = "take:";

/// 取回按钮的键前缀，后接 `物品名:件数`：把机器里还没用掉的料拿回来，客户端据此发工厂的取回命令。
pub const DRAW_PREFIX: &str = "draw:";

fn moves(verb: &str, item: &str, n: u32) -> SiteAction {
    SiteAction {
        key: format!("{verb}{item}:{n}").into(),
        target: "".into(),
        op: "".into(),
        args: "".into(),
    }
}

impl SitePage {
    /// 列一个放入按钮，一次放 `n` 件。
    #[cfg(any(feature = "machine", feature = "plant"))]
    pub(crate) fn add_put(&mut self, item: &str, n: u32) {
        self.actions.push(moves("put:", item, n));
    }

    /// 把机器里还没用掉的料列到页面上，每种一个取回按钮。
    pub fn add_held(&mut self, held: &[(String, u32)]) {
        let rows = held.iter().map(|(item, n)| moves(DRAW_PREFIX, item, *n));
        self.actions.extend(rows);
    }

    /// 把出货盘的内容列到页面上，每种一个取出按钮。
    pub fn add_stock(&mut self, stock: &[(String, u32)]) {
        for (item, n) in stock {
            self.actions.push(moves(TAKE_PREFIX, item, *n));
        }
    }
}

/// 解开放入按钮的键（`put:物品名:件数`），客户端据此发工厂的放入命令。
pub fn parse_put(key: &str) -> Option<(&str, u32)> {
    let (item, n) = key.strip_prefix("put:")?.rsplit_once(':')?;
    Some((item, n.parse().ok()?))
}

/// 解开取出按钮的键。
pub fn parse_take(key: &str) -> Option<(&str, u32)> {
    let (item, n) = key.strip_prefix(TAKE_PREFIX)?.rsplit_once(':')?;
    Some((item, n.parse().ok()?))
}

/// 解开取回按钮的键。
pub fn parse_draw(key: &str) -> Option<(&str, u32)> {
    let (item, n) = key.strip_prefix(DRAW_PREFIX)?.rsplit_once(':')?;
    Some((item, n.parse().ok()?))
}
