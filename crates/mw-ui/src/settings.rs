//! 玩家设置结构与 JSON 序列化。缺失的字段取默认值，越界的值会被收回范围。

mod access;
mod appearance;
pub mod audio;
mod audio_registry;
mod dev;
pub use dev::dev_tools_default;
mod audio_spatial;
mod block_pack;
mod control;
mod cover;
mod fields;
mod graphics_backend;
mod io;
mod light_grid;
mod limits;
mod live;
mod map_info;
mod map_marks;
mod minimap;
mod particles;
pub mod picture;
mod renderer;
mod scene_hints;
mod shaders;
mod sim_distance;
#[cfg(test)]
mod tests;
mod text;
mod threads;
mod upscale;

pub use appearance::{Appearance, UiBrightness, UiStyle};
pub use block_pack::BlockPack;
pub use cover::GroundCover;
pub use fields::{Field, FIELDS};
pub use graphics_backend::GraphicsBackend;
pub use light_grid::{LightField, LightGrid};
pub use limits::{FPS_CAPS, HEAVY_VIEW_CHUNKS, MAX_THREADS, MAX_VIEW_CHUNKS};
pub use live::FrameGenLive;
pub use map_info::{InfoField, MapInfo};
pub use map_marks::{MapMark, MapMarks};
pub use minimap::{MiniField, Minimap, MINIMAP_SPANS};
pub use particles::ParticleDensity;
pub use picture::{
    CameraPrefs, LensPrefs, LookPrefs, OpticalLensPrefs, ParkedPack, QualityOverrides, WaterPrefs,
};
pub(crate) use renderer::RendererState;
pub use renderer::{Renderer, StartupDevice};
pub use scene_hints::SceneHintMode;
pub use shaders::ShaderTier;
pub use sim_distance::{
    default_sim_distance, sim_distance_bounds, DEFAULT_SIM_CHUNKS, MIN_SIM_CHUNKS,
};
pub use upscale::{UpscaleMethod, UpscaleSettings};

use io::{default_locale, default_one, default_true};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 玩家设置。缺失的字段取默认值，越界的值会被收回范围，旧文件仍可读取。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// 当前界面语言标识（例如 `zh_cn`、`en_us`）。
    #[serde(default = "default_locale")]
    pub locale: String,
    /// 视距，区块数。
    pub render_distance: u32,
    /// 细节距离，区块数：这个范围内用完整网格，更远的按距离合并成粗网格。
    pub detail_distance: u32,
    /// 模拟距离，区块数：超出此范围的画面内局部模拟冻结并保持可见。
    pub simulation_distance: u32,
    /// 垂直视野，度。
    pub fov: f32,
    /// 创造飞行速度，方块每秒；0 是自动（越空旷越快）。游戏里按住调速键改。
    pub fly_speed: f32,
    /// 鼠标灵敏度倍率。
    pub sensitivity: f32,
    /// 界面缩放；0 为自动，按窗口大小选放得下的最大整数倍。
    pub gui_scale: f32,
    /// 总音量，`0.0..=1.0`。
    pub master_volume: f32,
    /// 是否开启垂直同步。
    pub vsync: bool,
    /// 光影档位。
    pub shaders: ShaderTier,
    /// 选中的光影包标识；`shaders`、`quality` 和 `global_light` 是它的选择。
    pub shader_pack: String,
    /// 当前包的单项画质覆盖，见 [`picture`]。
    pub quality: QualityOverrides,
    /// 其他光影包寄存的选择。
    pub parked_packs: BTreeMap<String, ParkedPack>,
    /// 全局镜头偏好。
    pub lens: LensPrefs,
    /// 物理相机曝光三角、测光与光学滤镜偏好。
    pub camera: CameraPrefs,
    /// 当前光影包的天气云参数。
    pub clouds: picture::CloudPrefs,
    /// 间接光增强、遮蔽和滤波偏好。
    pub gi: picture::GiPrefs,
    /// 18 档原创光学镜头预设、15 种自定义镜组与畸变/鱼眼/TAA 重建。
    pub optics: OpticalLensPrefs,
    /// 独立画面风格（Look）、夜视偏移、雾化泛光、HDR/CAS/颗粒与 3D LUT。
    pub look: LookPrefs,
    /// 天文夜空、日月和晨昏拉长。
    pub sky: picture::SkyPrefs,
    /// 物理材质与雨水效果。
    pub materials: picture::MaterialPrefs,
    /// 复古摄像机独立保存，不随画质预设改变。
    pub tape: picture::TapePrefs,
    /// 当前光影包的影视水面参数。
    pub water: WaterPrefs,
    /// 下次启动时首选的渲染后端，跨平台读取时用 [`GraphicsBackend::for_platform`]。
    pub graphics_backend: GraphicsBackend,
    /// 下次启动请求实验性的硬件灯光遮挡。
    pub lamp_ray_query: bool,
    /// 本次启动实际使用的图形接口，由客户端在初始化完成后填入。
    #[serde(skip)]
    pub active_backend: Option<String>,
    /// 本次启动是否有外部指定的后端优先于玩家设置。
    #[serde(skip)]
    pub backend_override: bool,
    /// 创建窗口时的设备选择，由客户端填入。
    #[serde(skip)]
    pub startup: Option<StartupDevice>,
    /// 材质包，下次进世界生效。
    pub block_pack: BlockPack,
    /// 材质精度，像素；0 或无效值用默认档，见 [`Settings::pack_size`]。
    #[serde(deserialize_with = "block_pack::read_size")]
    pub texture_size: u32,
    /// 近处的树叶画成伸出方块的叶簇。
    pub bushy_leaves: bool,
    /// 地面装饰草的疏密，实际画多少见 [`Settings::shown_cover`]。
    pub ground_cover: GroundCover,
    /// 通用粒子密度（全部 / 减少 / 关闭）。
    pub particles: ParticleDensity,
    /// 光晕与自动曝光，只在高档光影下起作用。真机耗时量过之前默认关。
    pub glow: bool,
    /// 景深，只在最高档光影下起作用：只虚焦点后面的背景，手边的东西始终清楚。默认关。
    pub depth_blur: bool,
    /// 光追全局光照，只有最高档光影有。
    pub global_light: bool,
    /// 遮挡剔除：被墙挡住的区块不画。默认开。键名换过，默认关时期存下的值不再读。
    #[serde(rename = "cull_hidden")]
    pub occlusion_culling: bool,
    /// 光影选最低时也画超远视距。
    pub basic_horizon: bool,
    /// 天际融合雾效：将天空背景色自然混入地形视距边缘雾气。
    #[serde(default)]
    pub improved_fog: bool,
    /// 渲染比例与超分。
    pub upscale: UpscaleSettings,
    /// 界面风格与明暗。
    pub appearance: Appearance,
    /// 帧率上限；0 为不限。
    pub fps_cap: u32,
    /// 是否在左上角显示帧率。
    pub show_fps: bool,
    /// 准星信息面板：看着方块、机器或掉落物时在屏幕上方显示名称、id 等。
    pub look_panel: bool,
    /// 实时朝向虚影预览：手持带朝向或状态方块时显示落格轮廓与正面指示箭头。
    #[serde(default = "default_true")]
    pub build_ghost_preview: bool,
    /// 地图上画哪几类生物和玩家。
    pub map_marks: MapMarks,
    /// 小地图下方信息栏的项。
    pub map_info: MapInfo,
    /// 光照叠加。
    pub light_grid: LightGrid,
    /// 小地图的外观与位置。
    #[serde(default)]
    pub minimap: Minimap,
    /// 隐私模式（直播/录屏）：在界面上隐藏路标/地图坐标与服务器地址，不改变底层真实值。
    #[serde(default)]
    pub privacy_mode: bool,
    /// 是否在多人 HUD 显示同维玩家方位指示条（仍受服务端 `locatorBar` 规则与隐私模式约束）。
    #[serde(default = "default_true")]
    pub show_locator_bar: bool,
    /// 死亡点历史：新死亡发生时保留旧死亡点（已转为普通路标）；关闭时只留最近 3 个。
    #[serde(default)]
    pub keep_death_history: bool,
    /// 切场景时的按键提示。
    pub scene_hints: SceneHintMode,
    /// 物品悬停提示里加“高级信息”：id、类别、堆叠上限。
    pub advanced_tips: bool,
    /// 开发者工具：开放本机只读诊断接口、录时间线，F9 打开调试器。随开随用。
    /// 默认值见 [`dev_tools_default`]。换默认时改了字段名，旧的 `dev_probe` 不再读。
    pub dev_tools: bool,
    /// 线程预算是否自动分配（下次进世界生效）。
    #[serde(default = "default_true")]
    pub thread_auto: bool,
    /// 手动模拟线程数（仅测试世界生效，1..=64）。
    #[serde(default = "default_one")]
    pub sim_threads: u32,
    /// 手动区块生成/光照/网格线程数（1..=64）。
    #[serde(default = "default_one")]
    pub chunk_threads: u32,
    /// 按键绑定。
    pub keys: crate::keybinds::KeyBinds,
    /// 各场景改过的轮盘摆法，键见 [`crate::quick::scene_key`]。
    #[serde(default)]
    pub wheels: BTreeMap<String, Vec<String>>,
    /// 手柄按键绑定。
    #[serde(default)]
    pub pad_binds: crate::keybinds::gamepad::PadBinds,
    /// 可达性与手柄辅助输入设置。
    #[serde(default)]
    pub accessibility: crate::keybinds::accessibility::Accessibility,
    /// 音频分类音量与失焦静音设置。
    pub audio: audio::AudioSettings,
    /// 选中的音频输出设备名；`None` 表示系统默认设备。
    #[serde(default)]
    pub output_device: Option<String>,
    /// 追踪到屏幕侧栏的任务标识。
    #[serde(default)]
    pub tracked_quests: Vec<String>,
    /// 任务书章节栏展开的分组；`None` 表示还没动过。
    #[serde(default)]
    pub quest_groups: Option<Vec<String>>,
    /// 查询栏收藏的物品标识，按收藏顺序。
    #[serde(default)]
    pub bookmarks: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            locale: default_locale(),
            render_distance: 12,
            detail_distance: 10,
            simulation_distance: default_sim_distance(12),
            fov: 75.0,
            fly_speed: 0.0,
            sensitivity: 1.0,
            gui_scale: 0.0,
            master_volume: 0.8,
            vsync: true,
            shaders: ShaderTier::default(),
            shader_pack: picture::BUILTIN_PACK.to_owned(),
            quality: QualityOverrides::new(),
            parked_packs: BTreeMap::new(),
            lens: LensPrefs::default(),
            camera: CameraPrefs::default(),
            clouds: Default::default(),
            gi: Default::default(),
            optics: OpticalLensPrefs::default(),
            look: LookPrefs::default(),
            sky: picture::SkyPrefs::default(),
            materials: Default::default(),
            tape: Default::default(),
            water: WaterPrefs::default(),
            graphics_backend: GraphicsBackend::Auto,
            lamp_ray_query: false,
            active_backend: None,
            backend_override: false,
            startup: None,
            block_pack: BlockPack::default(),
            texture_size: 0,
            bushy_leaves: true,
            ground_cover: GroundCover::default(),
            particles: ParticleDensity::default(),
            glow: false,
            depth_blur: false,
            global_light: true,
            occlusion_culling: true,
            basic_horizon: false,
            improved_fog: false,
            upscale: UpscaleSettings::default(),
            appearance: Appearance::default(),
            fps_cap: 0,
            show_fps: false,
            look_panel: true,
            build_ghost_preview: true,
            map_marks: MapMarks::default(),
            map_info: MapInfo::default(),
            light_grid: LightGrid::default(),
            minimap: Minimap::default(),
            privacy_mode: false,
            show_locator_bar: true,
            keep_death_history: false,
            scene_hints: SceneHintMode::default(),
            advanced_tips: false,
            dev_tools: dev_tools_default(option_env!("MW_BUILD")),
            thread_auto: true,
            sim_threads: 1,
            chunk_threads: 1,
            keys: Default::default(),
            wheels: BTreeMap::new(),
            pad_binds: Default::default(),
            accessibility: Default::default(),
            audio: audio::AudioSettings::default(),
            output_device: None,
            tracked_quests: Vec::new(),
            quest_groups: None,
            bookmarks: Vec::new(),
        }
    }
}
