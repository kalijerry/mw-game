//! 桌面端渲染宿主抽象边界使用的后端无关数据类型与能力标志。

/// 渲染后端声明的可选视觉能力。
///
/// 首版原生替代后端只需满足基线契约（全为 `false`），高级视觉特效通过
/// [`super::RenderHost`] 的默认空操作钩子安全降级。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct HostCapabilities {
    /// 分层光影档位切换（`Low` / `Medium` / `High` / `Top`）。
    pub shader_tiers: bool,
    /// 天气过渡、云钟与雨雪覆盖。
    pub weather: bool,
    /// 水下/熔岩浸没与水体折射状态。
    pub water_refraction: bool,
    /// 动态阴影图与远景/爆炸/全局光照附加通道。
    pub shadows: bool,
    /// 第一人称手持物模型与手部光源。
    pub first_person_hand: bool,
    /// 挖掘裂纹叠加层。
    pub cracks: bool,
    /// 厂房漏风高亮贴图（为 `false` 时自动回退到橙色描边）。
    pub breach_texture: bool,
    /// GPU 粒子渲染上传（关闭时仍执行 CPU 粒子步进）。
    pub particles: bool,
    /// 大型设备光束、白汽与监控屏。
    pub monitors: bool,
    /// 附着空间（大环/载具/转子）与旋转线框。
    pub attached_spaces: bool,
    /// 渲染比例缩放、光晕、景深模糊与时域/空间超分。
    pub upscale: bool,
    /// 帧插值/外推生成器。
    pub framegen: bool,
    /// 渲染中间缓冲与重复绘制图调试视图。
    pub peek: bool,
}

impl HostCapabilities {
    /// 基线契约：仅提供标题、加载、世界区块/移动实体/线框、天空时间雾、截图与遥测。
    pub(crate) const fn baseline() -> Self {
        Self {
            shader_tiers: false,
            weather: false,
            water_refraction: false,
            shadows: false,
            first_person_hand: false,
            cracks: false,
            breach_texture: false,
            particles: false,
            monitors: false,
            attached_spaces: false,
            upscale: false,
            framegen: false,
            peek: false,
        }
    }
}

/// 单个绘制通道的 GPU 耗时样本。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct HostPassTime {
    /// 通道名，例如 `shadow`、`opaque`。
    pub name: &'static str,
    /// 耗时，毫秒。
    pub ms: f32,
}

/// 区块准备与界面绘制的细分 CPU 耗时（毫秒）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct HostDrawDetail {
    /// 遍历区块并做视锥剔除。
    pub cull: f32,
    /// 按距离和缓冲页排序。
    pub sort: f32,
    /// 组装绘制条目和批计划。
    pub batch: f32,
    /// 写入原点与间接绘制缓冲。
    pub write: f32,
    /// 界面图形转成三角网格。
    pub hud_mesh: f32,
    /// 上传界面网格。
    pub hud_upload: f32,
    /// 记录界面绘制命令。
    pub hud_record: f32,
}

/// 最近一帧 `draw` 各阶段的 CPU 耗时（毫秒）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct HostDrawTimes {
    /// 等待呈现线程归还画面槽。
    pub slot_wait: f32,
    /// 命令就绪后仍需等待上一批提交的时间。
    pub turn_wait: f32,
    /// 在绘制线程向显示表面获取下一张图像。
    pub acquire: f32,
    /// 记录场景绘制命令。
    pub scene: f32,
    /// 界面网格化、上传与记录。
    pub hud: f32,
    /// 提交给显卡队列。
    pub submit: f32,
    /// 呈现图像。
    pub present: f32,
    /// 场景与界面的细分耗时，不计入总和。
    pub detail: HostDrawDetail,
}

/// 体素渲染器上一帧的统计快照。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct HostVoxelStats {
    /// 视锥剔除后的可见区块数。
    pub visible_chunks: usize,
    /// 实际进入绘制队列的区块数。
    pub drawn_chunks: usize,
    /// 因绘制上限被截断的区块数。
    pub truncated_chunks: usize,
    /// 本帧主通道提交的 Draw Call 数。
    pub draw_calls: usize,
    /// 当前已分配的缓冲页数。
    pub arena_pages: usize,
    /// 当前已占用的顶点数。
    pub arena_vertices: u32,
    /// 累计阴影图重绘次数。
    pub shadow_redraws: u64,
}

/// 与具体图形后端解耦的着色器档位。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum HostShaderTier {
    /// 内置基础档。
    #[default]
    Baseline,
    /// 低档。
    Low,
    /// 中档。
    Medium,
    /// 高档。
    High,
    /// 最高档。
    Top,
    /// 影视档。
    Cinema,
}

/// 与具体图形后端解耦的超分算法标识。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HostUpscaleMethod {
    /// 系统或模型驱动的超分。
    Ai,
    /// 通用时域超分。
    General,
    /// 自研时域抗锯齿/超分。
    Own,
    /// 可选厂商超分。
    XessSr,
    /// 外置的神经采样运行库。
    Nss,
}

/// 插帧生成器的运行模式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum HostGenerationMode {
    /// 真实帧足够快且稳定时才生成。
    #[default]
    Auto,
    /// 暂停生成（供 #4302/#4303 与后端状态对齐）。
    #[allow(dead_code)]
    Paused,
    /// 连续帧始终生成（测试与对比用）。
    Always,
}

/// 插帧生成器最近一帧的运行状态。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum HostGenerationState {
    /// 正在生成。
    Running,
    /// 刚开始或刚断开，等待预热。
    #[default]
    Starting,
    /// 真实帧率过低。
    Slow,
    /// 打开后真实帧率明显下降，暂缓生成。
    Struggling,
    /// 缺少运动信息。
    NoMotion,
    /// 调用方暂停。
    Paused,
    /// 真实帧已占满屏幕刷新率。
    Full,
}

/// 传递给渲染宿主的画质、超分与后处理设置。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct HostQuality {
    /// 场景渲染比例（`0.25..=1.0`）。
    pub scale: f32,
    /// 是否启用时域/空间超分或时域抗锯齿。
    pub temporal: bool,
    /// 超分锐化强度（`0.0..=1.0`）。
    pub sharpness: f32,
    /// 是否启用光晕。
    pub glow: bool,
    /// 是否启用背景景深模糊。
    pub depth_blur: bool,
    /// 是否启用天际融合雾效。
    pub improved_fog: bool,
    /// 是否用遮挡剔除（被墙挡住的区块不画）。
    pub occlusion: bool,
}

/// 应用 [`HostQuality`] 后的非致命反馈。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct HostQualityOutcome {
    /// 光晕开启失败的原因（如不支持时上层应关闭设置并提示）。
    pub glow_error: Option<String>,
    /// 遮挡剔除装不上的原因，上层应关闭设置并提示。
    pub occlusion_error: Option<String>,
}

/// 插帧生成器累计送出的真实帧与生成帧计数。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct HostPresented {
    /// 真实渲染的帧数。
    pub real: u64,
    /// 生成并插入的帧数。
    pub generated: u64,
}
