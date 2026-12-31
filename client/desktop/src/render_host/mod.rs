//! 桌面端共用的渲染宿主。可选效果由各后端实现，缺失时退回基础能力。
//! 仅专属管线装卸与诊断采样可以通过 RenderHost::as_wgpu 访问底层渲染器。

#[cfg(target_os = "macos")]
mod metal_host;
#[cfg(target_os = "macos")]
mod metal_host_env;
#[cfg(target_os = "macos")]
mod metal_host_fx;
#[cfg(target_os = "macos")]
mod metal_host_quality;
mod open;
#[cfg(test)]
mod tests;
mod types;
mod wgpu_host;
mod wgpu_host_quality;
mod wgpu_map;
mod window;

pub(crate) use open::{fill_backend, open_backend, preference};
pub(crate) use types::{
    HostCapabilities, HostDrawDetail, HostDrawTimes, HostGenerationMode, HostGenerationState,
    HostPassTime, HostPresented, HostQuality, HostQualityOutcome, HostShaderTier,
    HostUpscaleMethod, HostVoxelStats,
};
pub(crate) use wgpu_host::WgpuHost;
pub(crate) use wgpu_host_quality::set_occlusion;

use glam::DVec3;
use mw_net::DigMark;
use mw_play::{FrameOutput, FxEvent, VoxelGame};
use mw_scene::{
    scene::Frame,
    voxel::{actors::ActorRenderInstance, ChunkMesh},
};
use mw_telemetry::GpuInfo;
use mw_world::{BlockPos, Coord};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};
use winit::window::Window;

/// 桌面客户端面向图形后端的最小宿主契约。
pub(crate) trait RenderHost {
    // ── 基线能力（替代后端必须实现）──────────────────────────────────────

    /// 返回当前后端标识（如 `"wgpu"`、`"metal"`），用于标题页标签与诊断展示。
    fn backend_name(&self) -> &'static str;
    /// 本次启动用了覆盖存盘选项的参数。
    fn backend_override(&self) -> bool {
        false
    }

    /// 调整窗口/交换链视口尺寸（物理像素）。
    fn resize(&mut self, size: [u32; 2]);
    /// 窗口被系统回收前释放显示表面，保留设备与已上传资源。
    fn suspend_window(&mut self);
    /// 窗口恢复时在现有设备上重建显示表面。
    fn resume_window(&mut self, window: Arc<Window>, size: [u32; 2]) -> Result<(), String>;

    /// 当前昼夜时间（一天的 `0.0..1.0`）。
    fn time_of_day(&self) -> f32;
    /// 设置当前昼夜时间（一天的 `0.0..1.0`）。
    fn set_time_of_day(&mut self, time: f32);

    /// 按水平视距（区块）自动匹配距离雾起止范围。
    fn fit_fog(&mut self, radius_chunks: i32);
    /// 显式设置距离雾的起止距离（世界格）。
    fn set_fog_range(&mut self, near: f32, far: f32);

    /// 更新渲染器相机相对原点（用于 64 位远坐标精度控制）。
    fn follow(&mut self, eye: DVec3);

    /// 批量移除并上传区块网格（使用 64 位 [`Coord`] 键）。
    fn upload_chunks(&mut self, removed: &[[Coord; 3]], meshes: &[ChunkMesh]);

    /// 体素渲染基线（贴图数组与着色器）是否已就绪（供 #4302 替代后端查询）。
    #[allow(dead_code)]
    fn voxels_ready(&self) -> bool;

    /// 是否需要为来源哈希 `source` 重新上传世界方块纹理数组（供非 `wgpu` 后端使用）。
    fn wants_world_tiles(&self, _source: u64) -> bool {
        false
    }

    /// 安装世界方块纹理数组并记录来源哈希 `source`（供非 `wgpu` 后端使用）。
    fn set_world_tiles(
        &mut self,
        _source: u64,
        _size: u32,
        _layers: Vec<Vec<u8>>,
    ) -> Result<(), String> {
        Ok(())
    }

    /// 在未实际提交画面（例如取消或快照失效）时消化 `egui` 纹理增量。
    fn apply_egui_textures(&mut self, delta: egui::TexturesDelta);

    /// 在后台不可见节拍中冲洗暂存的 GPU 上传命令。
    fn flush(&mut self);

    /// 提交一帧场景与界面绘制；`screenshot` 非空时将该帧异步导出为 PNG。
    fn draw(
        &mut self,
        frame: &Frame<'_>,
        ctx: &egui::Context,
        full: egui::FullOutput,
        screenshot: Option<&Path>,
    ) -> Result<(), String>;

    /// 取回已完成或失败的异步截图回报。
    fn take_shots(&mut self) -> Vec<(PathBuf, Result<(), String>)>;

    /// 返回标准化的显卡与后端诊断信息（供遥测与基准报告使用）。
    fn gpu_info(&self) -> GpuInfo;

    /// 最近一帧 GPU 耗时（毫秒）；不支持时为 `None`。
    fn gpu_ms(&self) -> Option<f32>;

    /// 最近一帧各绘制通道耗时；不支持时为空。
    fn gpu_passes(&self) -> Vec<HostPassTime>;

    /// 最近一帧 `draw` 各阶段 CPU 耗时。
    fn draw_times(&self) -> HostDrawTimes;

    /// 上一帧体素渲染统计；体素渲染未就绪或后端未提供时为 `None`。
    fn voxel_stats(&self) -> Option<HostVoxelStats>;

    /// 切换垂直同步开关并返回当前呈现模式名称。
    fn set_vsync(&mut self, on: bool) -> String;
    /// 返回当前实际场景绘制尺寸及超分/缩放失败原因（如有）。
    fn render_size(&self) -> ([u32; 2], Option<&str>);

    /// 返回当前窗口物理像素总数（供 #4302 显存预算检查使用）。
    #[allow(dead_code)]
    fn window_pixels(&self) -> u64;

    // ── 可选能力与降级钩子（默认 no-op，首版替代后端可留空）──────────────

    /// 声明当前后端支持的可选视觉能力集合。
    fn capabilities(&self) -> HostCapabilities {
        HostCapabilities::baseline()
    }

    /// 退出世界回到标题或性能测试页时清理局内视觉残留（保留已加载地形）。
    fn clear_world_residuals(&mut self) {}

    /// 当前实际启用的着色器档位；不支持多档位的后端返回 [`HostShaderTier::Baseline`]。
    fn active_tier(&mut self) -> HostShaderTier {
        HostShaderTier::Baseline
    }

    /// 当前光影是不是单采样、要靠时域抗锯齿（供 #4302 与画质调度查询）。
    #[allow(dead_code)]
    fn needs_smoothing(&mut self) -> bool {
        false
    }

    /// 是否已加载厂房漏风高亮贴图；为 `false` 时上层自动回退到橙色描边。
    fn has_breach_texture(&self) -> bool {
        false
    }

    /// 同步分层画法附加通道（远景、爆炸、全局光照）。
    fn sync_top_effects(&mut self, _game: &VoxelGame) {}
    /// 上传一帧世界区块与附着空间网格；返回附着空间是否有新网格。
    ///
    /// 默认实现仅执行基线 `follow` + `upload_chunks`，忽略附着空间与液体表。
    fn upload_world_frame(&mut self, game: &mut VoxelGame, out: &mut FrameOutput) -> bool {
        let _ = game;
        self.follow(out.camera.eye);
        let removed: Vec<[Coord; 3]> = out.removed.drain(..).collect();
        crate::probe::timed("upload.chunks", || {
            self.upload_chunks(&removed, &out.meshes)
        });
        false
    }
    /// 更新天气过渡、云钟与雨雪覆盖。
    fn update_weather(
        &mut self,
        _weather: &mut crate::voxel_view::WeatherView,
        _game: &VoxelGame,
        _eye: DVec3,
        _dt: f32,
    ) {
    }

    /// 推进粒子模拟并按后端能力决定是否上传 GPU。
    fn update_particles(
        &mut self,
        particles: &mut crate::particles::ParticleHost,
        game: &VoxelGame,
        events: &[FxEvent],
        dt: f32,
    ) {
        particles.ingest_and_step(game, events, dt);
    }

    /// 更新第一人称手部模型与手持光源。
    fn update_hand(
        &mut self,
        _hand: &mut crate::hand::Hand,
        _game: &VoxelGame,
        _view: crate::hand::View<'_>,
    ) {
    }

    /// 更新水下/熔岩浸没状态与水体折射参数。
    fn set_submerged(&mut self, _state: crate::voxel_view::Immersion) {}

    /// 更新大型设备光束、白汽与监控屏。
    fn set_spectacles(&mut self, _game: &VoxelGame, _dt: f32) {}

    /// 绘制移动实体、掉落物、玩家、碎片与立体机器部件。
    fn draw_moving(
        &mut self,
        _moving: &mut crate::moving::Moving,
        _game: &mut VoxelGame,
        _actors: &[ActorRenderInstance],
        _frame: &Frame<'_>,
    ) {
    }

    /// 提交本机与远端玩家的挖掘裂纹叠加层及附着空间瞄准线框。
    fn draw_cracks(
        &mut self,
        _game: &VoxelGame,
        _out: &FrameOutput,
        _in_command: bool,
        _others: &[DigMark],
    ) {
    }

    /// 更新厂房漏风高亮单元。
    fn set_breach(&mut self, _cells: &[BlockPos]) {}

    /// 应用渲染中间缓冲调试窥视模式（F3+V / F3+C / F3+O）。
    fn apply_peek(&mut self, _peek: &mut crate::overlay::Peeker) {}

    /// 设置着色器档位（不支持多档位切换的后端返回错误）。
    fn set_shader_tier(&mut self, _tier: HostShaderTier) -> Result<(), String> {
        Err("当前渲染后端不支持光影档位切换".into())
    }
    /// 应用画质、超分与后处理设置。
    fn apply_quality(&mut self, _quality: HostQuality) -> HostQualityOutcome {
        HostQualityOutcome::default()
    }
    /// 创建图形设备时请求的算法。修改偏好不改变这台设备的能力。
    fn startup_upscale(&self) -> HostUpscaleMethod {
        HostUpscaleMethod::General
    }
    /// 当前实际生效的超分算法。
    fn upscale_method(&self) -> Option<HostUpscaleMethod> {
        None
    }
    /// 当前是否装着插帧生成器。
    fn generating(&self) -> bool {
        false
    }
    /// 插帧生成器出错的原因。
    fn frame_generation_problem(&self) -> Option<&str> {
        None
    }
    /// 装配插帧生成器（`prefer_native` 指示是否优先尝试系统原生插帧）。
    fn install_frame_generator(&mut self, _prefer_native: bool) -> Result<(), String> {
        Err("当前渲染后端不支持插帧".into())
    }
    /// 设置插帧目标刷新率上限（`None` 表示不限）。
    fn set_generation_limit(&mut self, _limit: Option<u32>) {}
    /// 设置插帧生成模式。
    fn set_generation_mode(&mut self, _mode: HostGenerationMode) {}
    /// 最近一帧插帧运行状态。
    fn generation_state(&self) -> Option<HostGenerationState> {
        None
    }
    /// 累计送出的真实帧与生成帧计数。
    fn presented(&self) -> Option<HostPresented> {
        None
    }
    /// 真实帧与生成帧之间的平滑间隔（毫秒）。
    fn presented_gaps(&self) -> Option<[f32; 2]> {
        None
    }
    /// 卸载插帧生成器。
    fn remove_frame_generator(&mut self) {}
    /// 返回可选的窗口提交入口。
    fn window_renderer(&mut self) -> Option<&mut mw_graphics::WindowRenderer> {
        None
    }
    /// 若底层是 `wgpu` 渲染器，返回其只读引用。
    fn as_wgpu(&self) -> Option<&mw_graphics::Renderer> {
        None
    }
    /// 若底层是 `wgpu` 渲染器，返回其可变引用。
    fn as_wgpu_mut(&mut self) -> Option<&mut mw_graphics::Renderer> {
        None
    }
}
