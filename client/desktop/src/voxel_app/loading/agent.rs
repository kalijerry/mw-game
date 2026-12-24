//! 加载场景对代理层的只读阶段快照与安全截图绘制辅助。

use super::state::{LoadStep, LoadingCoordinator};
use super::LoadingScene;
use crate::agent::shell_pump::LoadingSnapshot;
use mw_scene::scene::Frame;
use mw_ui::loading_screen::{LoadingKind, LoadingPhase, LoadingProgress};

const PHASE_STEPS: usize = 5;

fn kind_id(kind: LoadingKind) -> &'static str {
    match kind {
        LoadingKind::Create => "create",
        LoadingKind::Load => "load",
    }
}

fn step_id(step: LoadStep) -> &'static str {
    match step {
        LoadStep::WaitingFirstFrame => "waiting_first_frame",
        LoadStep::BackgroundWork => "background_work",
        LoadStep::PrepareAudio => "prepare_audio",
        LoadStep::PrepareShaders => "prepare_shaders",
        LoadStep::PrepareChunks => "prepare_chunks",
        LoadStep::Ready => "ready",
        LoadStep::Done => "done",
    }
}

fn phase_id(phase: LoadingPhase) -> &'static str {
    match phase {
        LoadingPhase::ScanSaves => "scan_saves",
        LoadingPhase::ValidateSave => "validate_save",
        LoadingPhase::PrepareDir => "prepare_dir",
        LoadingPhase::LoadPacks => "load_packs",
        LoadingPhase::RegisterBlocks => "register_blocks",
        LoadingPhase::LoadWorld => "load_world",
        LoadingPhase::PrepareAudio => "prepare_audio",
        LoadingPhase::PrepareShaders => "prepare_shaders",
        LoadingPhase::PrepareChunks => "prepare_chunks",
        LoadingPhase::Finishing => "finishing",
    }
}

fn phase_step(phase: LoadingPhase) -> usize {
    match phase {
        LoadingPhase::ScanSaves | LoadingPhase::ValidateSave | LoadingPhase::PrepareDir => 1,
        LoadingPhase::LoadPacks | LoadingPhase::RegisterBlocks => 2,
        LoadingPhase::LoadWorld | LoadingPhase::PrepareAudio => 3,
        LoadingPhase::PrepareShaders | LoadingPhase::PrepareChunks => 4,
        LoadingPhase::Finishing => 5,
    }
}

/// 从加载协调器提取对外只读快照（与界面文本和 99% 上限口径一致）。
pub(super) fn snapshot_from_coord(coord: &LoadingCoordinator) -> LoadingSnapshot {
    let (done, total) = match coord.ui.progress {
        LoadingProgress::Indeterminate => (None, None),
        LoadingProgress::Determinate { done, total } => (Some(done), Some(total)),
    };
    let progress_percent = coord
        .ui
        .displayed_fraction()
        .map(|f| (f * 100.0).floor().clamp(0.0, 99.0) as u32);
    LoadingSnapshot {
        kind: kind_id(coord.ui.kind),
        step: step_id(coord.step),
        phase: phase_id(coord.ui.phase),
        phase_label: coord.ui.phase_text(),
        phase_step: phase_step(coord.ui.phase),
        phase_steps: PHASE_STEPS,
        progress_percent,
        done,
        total,
        detail: coord.ui.detail.clone(),
    }
}

impl LoadingScene {
    /// 获取当前加载阶段与进度只读快照，供 `mw_agent_state.loading` 输出。
    pub(in crate::voxel_app) fn agent_snapshot(&self) -> LoadingSnapshot {
        snapshot_from_coord(&self.coord)
    }

    /// 提交加载帧绘制，并顺带执行与回收代理截图（与标题/性能场景口径一致）。
    pub(super) fn draw_with_shot(
        &mut self,
        ctx: &egui::Context,
        full: egui::FullOutput,
    ) -> Result<(), String> {
        let (eye, forward) = self.shell.backdrop.map_or(
            (
                glam::DVec3::new(0., 10_000., 0.),
                glam::Vec3::new(0., 0.9, 0.436),
            ),
            |b| (b.eye, b.forward_at(self.coord.ui.anim_secs())),
        );
        let frame = Frame {
            eye,
            forward,
            up: glam::Vec3::Y,
            seconds: self.coord.ui.anim_secs(),
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[],
            fov: 0.,
            far: 0.,
        };
        self.shell.gpu.set_time_of_day(0.255);
        let shot = crate::agent::take_shot_for_draw();
        let pre = shot.as_deref().map(crate::agent::stamp_shot);
        let draw_res = self.shell.gpu.draw(&frame, ctx, full, shot.as_deref());
        for (path, result) in self.shell.gpu.take_shots() {
            let _ = crate::agent::finish_shot(&path, &result);
        }
        if let (Some(path), Some(pre)) = (shot.as_deref(), pre.as_ref()) {
            crate::agent::after_shot_draw(path, pre, &draw_res);
        }
        crate::agent::poll_shot_timeout();
        draw_res
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_reports_indeterminate_phase_detail_and_determinate_percent() {
        let mut coord = LoadingCoordinator::new();
        let id = coord
            .begin(LoadingKind::Create, LoadingPhase::PrepareDir)
            .unwrap();
        let initial = snapshot_from_coord(&coord);
        assert_eq!(initial.kind, "create");
        assert_eq!(initial.step, "waiting_first_frame");
        assert_eq!(initial.phase, "prepare_dir");
        assert_eq!(initial.phase_step, 1);
        assert_eq!(initial.phase_steps, 5);
        assert_eq!(initial.progress_percent, None);
        assert_eq!(initial.done, None);
        assert_eq!(initial.total, None);
        assert!(!initial.phase_label.is_empty());

        assert!(coord.on_phase(id, LoadingPhase::LoadWorld));
        assert!(coord.on_detail(id, Some("retrying".into())));
        let world = snapshot_from_coord(&coord);
        assert_eq!(world.phase, "load_world");
        assert_eq!(world.phase_step, 3);
        assert_eq!(world.progress_percent, None);
        assert_eq!(world.detail.as_deref(), Some("retrying"));

        coord.on_chunk_progress(12, 25);
        let chunks = snapshot_from_coord(&coord);
        assert_eq!(chunks.step, "prepare_chunks");
        assert_eq!(chunks.phase, "prepare_chunks");
        assert_eq!(chunks.phase_step, 4);
        assert_eq!(chunks.done, Some(12));
        assert_eq!(chunks.total, Some(25));
        assert_eq!(chunks.progress_percent, Some(48));

        coord.on_chunk_progress(25, 25);
        let capped = snapshot_from_coord(&coord);
        assert_eq!(capped.progress_percent, Some(99));
        assert_eq!(capped.done, Some(25));
        assert_eq!(capped.total, Some(25));
    }
}
