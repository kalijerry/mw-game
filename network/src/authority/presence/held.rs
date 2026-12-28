//! 告诉每个客户端它看得见的人手里拿着什么：名单变了才发，另外隔一阵补发一次。
use super::{AuthorityState, PlayerId, VisiblePlayer};
use mw_items::ItemStack;
use mw_wire::HeldList;

/// 补发间隔。回执丢了时靠它补上。
const REPEAT_MS: u64 = 2000;

/// 上次告诉这个客户端的名单和时刻。
#[derive(Default)]
pub(super) struct Told {
    list: HeldList,
    at_ms: u64,
}

impl Told {
    /// 现在的名单是 `now`，该不该发；发就记下。
    fn news(&mut self, now: HeldList, ms: u64) -> Option<HeldList> {
        let repeat = !now.is_empty() && ms.saturating_sub(self.at_ms) >= REPEAT_MS;
        if now == self.list && !repeat {
            return None;
        }
        self.at_ms = ms;
        self.list.clone_from(&now);
        Some(now)
    }
}

impl AuthorityState {
    /// 手持物取服务端权威背包里选中的那一格和副手格。
    pub(super) fn held_news(&mut self, id: PlayerId, seen: &[VisiblePlayer]) -> Option<HeldList> {
        let items = self.players.registry();
        let now: HeldList = seen
            .iter()
            .filter_map(|p| {
                let core = self.players.core(PlayerId(p.id))?;
                let bag = core.active();
                let (main, off) = (bag.held(), bag.off_held());
                if main.is_none() && off.is_none() {
                    return None;
                }
                let key = |stack: Option<ItemStack>| {
                    stack.map_or_else(String::new, |s| items.get(s.item).key.clone())
                };
                Some((p.id, key(main), key(off)))
            })
            .collect();
        let ms = self.server.started.elapsed().as_millis() as u64;
        self.presence.0.get_mut(&id)?.told.news(now, ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_goes_out_on_change_and_is_repeated_later() {
        let mut told = Told::default();
        let pick = vec![(2, "tool_pickaxe".to_owned(), "torch".to_owned())];
        assert_eq!(told.news(Vec::new(), 10), None);
        assert_eq!(told.news(pick.clone(), 20), Some(pick.clone()));
        assert_eq!(told.news(pick.clone(), 90), None);
        assert_eq!(told.news(pick.clone(), 90 + REPEAT_MS), Some(pick.clone()));
        // 放下东西要发一次空名单，之后不再发。
        assert_eq!(told.news(Vec::new(), 3000), Some(Vec::new()));
        assert_eq!(told.news(Vec::new(), 9000), None);
    }
}
