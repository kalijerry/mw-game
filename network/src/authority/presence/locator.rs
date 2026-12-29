//! 告诉每个客户端当前 `locatorBar` 游戏规则与服务端判定的隐匿玩家名单（变了或到期才发）。
use super::{AuthorityState, PlayerId, VisiblePlayer};
use mw_wire::LocatorState;

/// 补发间隔（毫秒），防止单帧丢包后状态长期不一致。
const REPEAT_MS: u64 = 3000;

/// 上次告诉该客户端的方位条状态和时刻。
#[derive(Default)]
pub(super) struct Told {
    state: Option<LocatorState>,
    at_ms: u64,
}

impl Told {
    fn news(&mut self, now: LocatorState, ms: u64) -> Option<LocatorState> {
        let repeat = self.state.is_some()
            && (!now.enabled || !now.hidden.is_empty())
            && ms.saturating_sub(self.at_ms) >= REPEAT_MS;
        let unchanged = match &self.state {
            Some(prev) => prev == &now,
            None => now.enabled && now.hidden.is_empty(),
        };
        if unchanged && !repeat {
            return None;
        }
        self.at_ms = ms;
        self.state = Some(now.clone());
        Some(now)
    }
}

/// 判断头部物品键名是否属于会隐匿方位条的生物头颅或面具。
fn is_concealing_head_item(key: &str) -> bool {
    let bare = key.strip_prefix("base:").unwrap_or(key);
    let lower = bare.to_ascii_lowercase();
    lower.contains("skull")
        || lower.contains("mob_head")
        || lower.ends_with("_head")
        || lower == "head"
}

impl AuthorityState {
    /// 计算该客户端当前收到的 `locatorBar` 规则与隐匿玩家编号列表。
    pub(super) fn locator_state(&self, seen: &[VisiblePlayer]) -> LocatorState {
        let enabled = self.server.srv_world.gamerules.locator_bar;
        let items = self.players.registry();
        let mut hidden: Vec<u64> =
            seen.iter()
                .filter_map(|p| {
                    let is_crouching = p.pose.crouching;
                    let has_head = self.players.core(PlayerId(p.id)).is_some_and(|core| {
                        core.active().armor.get(0).is_some_and(|stack| {
                            is_concealing_head_item(&items.get(stack.item).key)
                        })
                    });
                    let is_spectator = self.spectator(PlayerId(p.id));
                    (is_crouching || has_head || is_spectator).then_some(p.id)
                })
                .collect();
        hidden.sort_unstable();
        hidden.dedup();
        LocatorState { enabled, hidden }
    }

    /// 仅在状态变化或周期补发时下发 `0xA5` 方位条扩展段。
    pub(super) fn locator_news(
        &mut self,
        id: PlayerId,
        seen: &[VisiblePlayer],
    ) -> Option<LocatorState> {
        let now = self.locator_state(seen);
        let ms = self.server.started.elapsed().as_millis() as u64;
        self.presence.0.get_mut(&id)?.told_locator.news(now, ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locator_told_emits_only_on_change_or_repeat() {
        let mut told = Told::default();
        let default_on = LocatorState::default();
        assert_eq!(told.news(default_on.clone(), 0), None);

        let off = LocatorState {
            enabled: false,
            hidden: Vec::new(),
        };
        assert_eq!(told.news(off.clone(), 10), Some(off.clone()));
        assert_eq!(told.news(off.clone(), 100), None);
        assert_eq!(told.news(off.clone(), 10 + REPEAT_MS), Some(off));
        assert_eq!(told.news(default_on.clone(), 4000), Some(default_on));
        assert_eq!(
            told.news(LocatorState::default(), 4100),
            None,
            "恢复默认后不再重复下发"
        );
    }

    #[test]
    fn head_mask_matches_skulls_only() {
        assert!(is_concealing_head_item("base:mob_head"));
        assert!(is_concealing_head_item("skeleton_skull"));
        assert!(!is_concealing_head_item("base:iron_helmet"));
    }
}
