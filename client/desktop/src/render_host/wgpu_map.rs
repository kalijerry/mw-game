//! `mw_graphics` 类型与 [`super::RenderHost`] 后端无关数据类型之间的纯映射函数。

use super::{
    HostDrawDetail, HostDrawTimes, HostGenerationMode, HostGenerationState, HostPassTime,
    HostPresented, HostShaderTier, HostUpscaleMethod, HostVoxelStats,
};
use mw_graphics::{
    framegen::{Mode, Presented, State},
    voxel::pack::Tier,
    DrawTimes, GpuReport, PassTime, UpscaleMethod, VoxelStats,
};
use mw_telemetry::GpuInfo;

pub(super) fn map_tier(tier: Tier) -> HostShaderTier {
    match tier {
        Tier::Baseline => HostShaderTier::Baseline,
        Tier::Low => HostShaderTier::Low,
        Tier::Medium => HostShaderTier::Medium,
        Tier::High => HostShaderTier::High,
        Tier::Top => HostShaderTier::Top,
        Tier::Cinema => HostShaderTier::Cinema,
    }
}

pub(super) fn map_upscale(method: UpscaleMethod) -> HostUpscaleMethod {
    match method {
        UpscaleMethod::Ai => HostUpscaleMethod::Ai,
        UpscaleMethod::General => HostUpscaleMethod::General,
        UpscaleMethod::Own => HostUpscaleMethod::Own,
        UpscaleMethod::XessSr => HostUpscaleMethod::XessSr,
        UpscaleMethod::Nss => HostUpscaleMethod::Nss,
    }
}

pub(super) fn map_draw_times(t: DrawTimes) -> HostDrawTimes {
    HostDrawTimes {
        slot_wait: t.slot_wait,
        turn_wait: t.turn_wait,
        acquire: t.acquire,
        scene: t.scene,
        hud: t.hud,
        submit: t.submit,
        present: t.present,
        detail: HostDrawDetail {
            cull: t.detail.cull,
            sort: t.detail.sort,
            batch: t.detail.batch,
            write: t.detail.write,
            hud_mesh: t.detail.hud_mesh,
            hud_upload: t.detail.hud_upload,
            hud_record: t.detail.hud_record,
        },
    }
}

pub(super) fn map_voxel_stats(s: VoxelStats) -> HostVoxelStats {
    HostVoxelStats {
        visible_chunks: s.visible_chunks,
        drawn_chunks: s.drawn_chunks,
        truncated_chunks: s.truncated_chunks,
        draw_calls: s.draw_calls,
        arena_pages: s.arena_pages,
        arena_vertices: s.arena_vertices,
        shadow_redraws: s.shadow_redraws,
    }
}

pub(super) fn map_pass_times(passes: &[PassTime]) -> Vec<HostPassTime> {
    passes
        .iter()
        .map(|p| HostPassTime {
            name: p.name,
            ms: p.ms,
        })
        .collect()
}

pub(super) fn map_gpu_info(r: &GpuReport) -> GpuInfo {
    GpuInfo {
        name: r.name.clone(),
        vendor_id: r.vendor_id,
        device_id: r.device_id,
        device_type: r.device_type.clone(),
        backend: r.backend.clone(),
        driver: r.driver.clone(),
        driver_info: r.driver_info.clone(),
        limits: r.details.clone(),
    }
}

pub(super) fn map_gen_mode(mode: HostGenerationMode) -> Mode {
    match mode {
        HostGenerationMode::Auto => Mode::Auto,
        HostGenerationMode::Paused => Mode::Paused,
        HostGenerationMode::Always => Mode::Always,
    }
}

pub(super) fn map_gen_state(state: State) -> HostGenerationState {
    match state {
        State::Running => HostGenerationState::Running,
        State::Starting => HostGenerationState::Starting,
        State::Slow => HostGenerationState::Slow,
        State::Struggling => HostGenerationState::Struggling,
        State::NoMotion => HostGenerationState::NoMotion,
        State::Paused => HostGenerationState::Paused,
        State::Full => HostGenerationState::Full,
    }
}

pub(super) fn map_presented(p: Presented) -> HostPresented {
    HostPresented {
        real: p.real,
        generated: p.generated,
    }
}
