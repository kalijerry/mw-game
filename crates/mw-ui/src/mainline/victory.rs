//! 底座主线通关结算与致谢页流转状态机（复用 [`VictoryOverlay`] 与 [`CreditsPage`]）。

use super::{build_base_victory_summary, build_factory_victory_summary};
use crate::draw::DrawList;
use crate::input::UiEvent;
use crate::title::CreditsPage;
use crate::ui_audio::UiSound;
use crate::victory_overlay::{VictoryAction, VictoryOverlay, VictoryTrack};

/// 结算浮层与致谢页的当前展示阶段。
enum Stage {
    Closed,
    Summary(VictoryOverlay),
    Credits {
        summary: Option<VictoryOverlay>,
        page: CreditsPage,
    },
}

/// 底座主线通关结算界面控制器：只处理纯 UI 交互，不碰存档或世界状态。
pub struct MainlineVictoryFlow {
    size: (f32, f32),
    stage: Stage,
    sounds: Vec<UiSound>,
}

impl Default for MainlineVictoryFlow {
    fn default() -> Self {
        Self::new((800.0, 600.0))
    }
}

impl MainlineVictoryFlow {
    /// 按初始逻辑视口尺寸创建空闲状态的控制器。
    pub fn new(size: (f32, f32)) -> Self {
        Self {
            size,
            stage: Stage::Closed,
            sounds: Vec::new(),
        }
    }

    /// 打开底座主线通关结算面板（`VictoryTrack::BaseMainline`）。
    pub fn open_summary(
        &mut self,
        size: (f32, f32),
        clear_ms: u64,
        death_count: u32,
        clear_count: u32,
    ) {
        self.size = size;
        let data = build_base_victory_summary(clear_ms, death_count, clear_count);
        self.stage = Stage::Summary(VictoryOverlay::new(size, data));
    }

    /// 打开自定义通关结算面板（复用 `VictoryOverlay` 与 `CreditsPage`）。
    pub fn open_custom_summary(
        &mut self,
        size: (f32, f32),
        data: crate::victory_overlay::VictorySummary,
    ) {
        self.size = size;
        self.stage = Stage::Summary(VictoryOverlay::new(size, data));
    }

    /// 打开工业终局（跃迁门）通关结算面板（`VictoryTrack::FactoryWarpGate`）。
    pub fn open_factory_summary(&mut self, size: (f32, f32), at_ms: u64, medal_count: usize) {
        self.size = size;
        let data = build_factory_victory_summary(at_ms, medal_count);
        self.stage = Stage::Summary(VictoryOverlay::new(size, data));
    }

    /// 打开版本终局任务的通关结算面板。
    pub fn open_edition_summary(&mut self, size: (f32, f32), at_ms: u64) {
        self.size = size;
        let data = super::build_edition_victory_summary(at_ms);
        self.stage = Stage::Summary(VictoryOverlay::new(size, data));
    }

    /// 当前打开的结算浮层所属路线（若已关闭或为直接打开的致谢页则返回 `None`）。
    pub fn active_track(&self) -> Option<VictoryTrack> {
        match &self.stage {
            Stage::Summary(overlay) => Some(overlay.data().track),
            Stage::Credits {
                summary: Some(overlay),
                ..
            } => Some(overlay.data().track),
            _ => None,
        }
    }

    /// 直接打开致谢页（用于玩家在已通关存档里手动重看致谢）。
    pub fn open_credits(&mut self, size: (f32, f32)) {
        self.size = size;
        let mut page = CreditsPage::new(size);
        page.reset();
        self.stage = Stage::Credits {
            summary: None,
            page,
        };
    }

    /// 关闭结算或致谢界面。
    pub fn close(&mut self) {
        self.stage = Stage::Closed;
    }

    /// 当前是否打开了结算浮层或致谢页。
    pub fn is_open(&self) -> bool {
        !matches!(self.stage, Stage::Closed)
    }

    /// 当前是否停留在致谢页。
    pub fn in_credits(&self) -> bool {
        matches!(self.stage, Stage::Credits { .. })
    }

    /// 更新逻辑视口尺寸。
    pub fn set_size(&mut self, size: (f32, f32)) {
        self.size = size;
        match &mut self.stage {
            Stage::Closed => {}
            Stage::Summary(overlay) => overlay.set_size(size),
            Stage::Credits { summary, page } => {
                if let Some(overlay) = summary {
                    overlay.set_size(size);
                }
                page.set_size(size);
            }
        }
    }

    /// 取走待播放的界面语义音效队列。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    /// 分发一条界面输入事件；返回需由宿主执行的 [`VictoryAction`]。
    pub fn event(&mut self, ev: &UiEvent) -> Option<VictoryAction> {
        match &mut self.stage {
            Stage::Closed => None,
            Stage::Summary(overlay) => {
                let action = overlay.event(ev);
                self.sounds.extend(overlay.take_sounds());
                if let Some(act) = action {
                    match act {
                        VictoryAction::OpenCredits => {
                            let Stage::Summary(summary) =
                                std::mem::replace(&mut self.stage, Stage::Closed)
                            else {
                                return Some(act);
                            };
                            let mut page = CreditsPage::new(self.size);
                            page.reset();
                            self.stage = Stage::Credits {
                                summary: Some(summary),
                                page,
                            };
                        }
                        VictoryAction::ContinuePlay | VictoryAction::ReturnTitle => {
                            self.stage = Stage::Closed;
                        }
                    }
                }
                action
            }
            Stage::Credits { page, .. } => {
                let closed = page.event(ev);
                self.sounds.extend(page.take_sounds());
                if closed {
                    let prev = std::mem::replace(&mut self.stage, Stage::Closed);
                    if let Stage::Credits {
                        summary: Some(mut overlay),
                        ..
                    } = prev
                    {
                        overlay.set_size(self.size);
                        self.stage = Stage::Summary(overlay);
                    }
                }
                None
            }
        }
    }

    /// 绘制当前激活的结算浮层或致谢页。
    pub fn draw(&self, out: &mut DrawList, reduced: bool) {
        match &self.stage {
            Stage::Closed => {}
            Stage::Summary(overlay) => overlay.draw(out, reduced),
            Stage::Credits { page, .. } => page.draw(out, reduced),
        }
    }
}
