//! 底座四幕主线只读 HUD 状态与纯底座判定。
//!
//! 本模块不依赖任何可选玩法包（关闭 `factory`、`combat` 等全部特性时同样可用），
//! 只保存从权威服务端 `MWM2` 帧同步来的只读进度、首领战与通关汇总，客户端绝不
//! 自行推算或篡改通关判定。

use crate::game::VoxelGame;

/// 与权威服务端 `MWM2` 帧对应的只读通关汇总。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MainlineVictorySummary {
    /// 首次通关时的游戏耗时（毫秒）。
    pub clear_ms: u64,
    /// 累计死亡次数。
    pub death_count: u32,
    /// 累计通关计数。
    pub clear_count: u32,
}

/// 与权威服务端 `MWM2` 帧对应的只读主线进度快照输入。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MainlineSnapshotInput {
    /// 当前幕数（`1..=4`）。
    pub act: u8,
    /// 圣所方位与距离提示（未定位时为空串）。
    pub sanctum_hint: String,
    /// 已点亮门座数量（`0..=4`）。
    pub pedestals_lit: u8,
    /// 是否正在进行界核守卫首领战。
    pub boss_active: bool,
    /// 首领当前生命值。
    pub boss_hp: u32,
    /// 首领最大生命值。
    pub boss_max_hp: u32,
    /// 剩余存活护盾晶柱数量（`0..=4`）。
    pub crystals_alive: u8,
    /// 是否已完成归途星门通关结算。
    pub victory: bool,
}

/// 客户端持有的只读底座四幕主线 HUD 状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MainlineHudState {
    /// 当前幕数（`1..=4`）。
    pub act: u8,
    /// 圣所方位与距离提示（未定位时为空串）。
    pub sanctum_hint: String,
    /// 已点亮门座数量（`0..=4`）。
    pub pedestals_lit: u8,
    /// 是否正在进行界核守卫首领战。
    pub boss_active: bool,
    /// 首领当前生命值。
    pub boss_hp: u32,
    /// 首领最大生命值。
    pub boss_max_hp: u32,
    /// 剩余存活护盾晶柱数量（`0..=4`）。
    pub crystals_alive: u8,
    /// 是否已完成归途星门通关结算。
    pub victory: bool,
    /// 通关汇总（仅已通关时为 `Some`）。
    pub summary: Option<MainlineVictorySummary>,
    /// 本存档是否已弹出过通关结算浮层（防止重复强制弹窗）。
    pub victory_shown: bool,
    /// 是否已收到过至少一份权威端快照。
    pub synced: bool,
}

impl MainlineHudState {
    /// 应用一份权威端 `MWM2` 快照；若首次观察到 `victory == true` 且尚未展示结算，返回 `true`。
    pub fn apply_snapshot(
        &mut self,
        snap: MainlineSnapshotInput,
        summary: Option<MainlineVictorySummary>,
    ) -> bool {
        self.act = snap.act;
        self.sanctum_hint = snap.sanctum_hint;
        self.pedestals_lit = snap.pedestals_lit;
        self.boss_active = snap.boss_active;
        self.boss_hp = snap.boss_hp;
        self.boss_max_hp = snap.boss_max_hp;
        self.crystals_alive = snap.crystals_alive;
        self.victory = snap.victory;
        if summary.is_some() {
            self.summary = summary;
        }
        self.synced = true;
        self.should_show_victory_popup()
    }

    /// 是否已同步到可供渲染的主线进度。
    pub fn active(&self) -> bool {
        self.synced && self.act >= 1
    }

    /// 界核守卫当前是否处于晶柱护盾态。
    pub fn boss_shielded(&self) -> bool {
        self.boss_active && self.crystals_alive > 0
    }

    /// 是否应在当前帧首次弹出通关结算浮层。
    pub fn should_show_victory_popup(&self) -> bool {
        self.victory && !self.victory_shown
    }

    /// 标记本次通关结算浮层已弹出（或用户已确认继续/返回标题）。
    pub fn mark_victory_shown(&mut self) {
        self.victory_shown = true;
    }

    /// 从本地存档状态预置 `victory_shown`（避免重开已通关存档时反复强制弹窗）。
    pub fn seed_victory_shown(&mut self, shown: bool) {
        self.victory_shown |= shown;
    }

    /// 取出一次待弹出的通关结算数据并置位 `victory_shown`；已弹过或未通关时返回 `None`。
    pub fn take_victory_popup(&mut self) -> Option<MainlineVictorySummary> {
        if !self.should_show_victory_popup() {
            return None;
        }
        self.victory_shown = true;
        Some(self.summary.unwrap_or_default())
    }
}

/// 根据权威必需玩法包清单判断是否启用了工业工厂玩法包。
pub fn has_factory_pack_id(required_ids: impl IntoIterator<Item = impl AsRef<str>>) -> bool {
    required_ids.into_iter().any(|id| {
        matches!(
            id.as_ref(),
            "blocks"
                | "endgame"
                | "fluidfield"
                | "logistics"
                | "machine"
                | "magic"
                | "power"
                | "structure"
                | "vault"
        )
    })
}

impl VoxelGame {
    /// 应用来自权威端 `MWM2` 的只读主线进度快照。
    pub fn apply_remote_mainline(
        &mut self,
        snap: MainlineSnapshotInput,
        summary: Option<MainlineVictorySummary>,
    ) -> bool {
        self.mainline.apply_snapshot(snap, summary)
    }

    /// 只读访问当前底座四幕主线 HUD 状态。
    pub fn mainline_hud(&self) -> &MainlineHudState {
        &self.mainline
    }

    /// 标记通关结算浮层已经展示过，避免再次弹出。
    pub fn mark_mainline_victory_shown(&mut self) {
        self.mainline.mark_victory_shown();
    }

    /// 从存档标志预置 `victory_shown`。
    pub fn seed_mainline_victory_shown(&mut self, shown: bool) {
        self.mainline.seed_victory_shown(shown);
    }

    /// 取出首次通关结算数据并标记已展示。
    pub fn take_mainline_victory_popup(&mut self) -> Option<MainlineVictorySummary> {
        self.mainline.take_victory_popup()
    }

    /// 当前会话是否未启用工业工厂玩法包（纯底座模式下以四幕主线 HUD 替代 `FirstLine`）。
    pub fn is_pure_base_mainline(&self) -> bool {
        !has_factory_pack_id(self.pack_requirements.required.iter().map(|p| &p.id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(
        act: u8,
        boss_active: bool,
        crystals_alive: u8,
        victory: bool,
    ) -> MainlineSnapshotInput {
        MainlineSnapshotInput {
            act,
            sanctum_hint: if act == 3 {
                "NE 280m".into()
            } else {
                String::new()
            },
            pedestals_lit: if act >= 3 { 4 } else { 0 },
            boss_active,
            boss_hp: if boss_active { 120 } else { 0 },
            boss_max_hp: if boss_active { 200 } else { 0 },
            crystals_alive,
            victory,
        }
    }

    #[test]
    fn victory_popup_fires_once_and_ignores_repeated_polls() {
        let mut st = MainlineHudState::default();
        assert!(!st.active());
        assert!(!st.apply_snapshot(snap(1, false, 0, false), None));
        assert!(st.active());
        assert!(!st.boss_shielded());

        assert!(!st.apply_snapshot(snap(4, true, 2, false), None));
        assert!(st.boss_shielded());

        let summary = MainlineVictorySummary {
            clear_ms: 90_000,
            death_count: 1,
            clear_count: 1,
        };
        assert!(st.apply_snapshot(snap(4, false, 0, true), Some(summary)));
        assert_eq!(st.take_victory_popup(), Some(summary));
        assert_eq!(st.take_victory_popup(), None);
        // 后续轮询继续带 victory=true 时不得再弹出。
        assert!(!st.apply_snapshot(snap(4, false, 0, true), Some(summary)));
    }

    #[test]
    fn seeded_victory_shown_suppresses_reopen_popup() {
        let mut st = MainlineHudState::default();
        st.seed_victory_shown(true);
        let summary = MainlineVictorySummary {
            clear_ms: 42_000,
            death_count: 0,
            clear_count: 1,
        };
        assert!(!st.apply_snapshot(snap(4, false, 0, true), Some(summary)));
        assert_eq!(st.take_victory_popup(), None);
        assert_eq!(st.summary, Some(summary));
    }

    #[test]
    fn detects_pure_base_vs_factory_packs() {
        assert!(!has_factory_pack_id(["waypoints", "claims", "diet"]));
        assert!(!has_factory_pack_id(std::iter::empty::<&str>()));
        assert!(has_factory_pack_id(["machine", "power"]));
        assert!(has_factory_pack_id(["vault"]));
    }
}
