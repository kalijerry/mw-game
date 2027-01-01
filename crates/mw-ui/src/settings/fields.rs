//! 玩家设置的字段枚举、档位常量和界面标签键。

use super::{InfoField, LightField, MapMark, MiniField};

/// 可在设置页中展示与编辑的设置字段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    /// 视距（区块）。
    RenderDistance,
    /// 细节距离（区块）。
    DetailDistance,
    /// 模拟距离（区块）。
    SimulationDistance,
    /// 垂直视野（度）。
    Fov,
    /// 鼠标灵敏度。
    Sensitivity,
    /// 界面缩放（0 为自动）。
    GuiScale,
    /// 总音量。
    Volume,
    /// 音乐音量。
    AudioMusic,
    /// 配乐曲间静音间隔（秒）。
    MusicGap,
    /// 环境音音量。
    AudioAmbient,
    /// 方块音效音量。
    AudioBlocks,
    /// 移动音效音量。
    AudioMovement,
    /// 生物音效音量。
    AudioCreatures,
    /// 界面音效音量。
    AudioUi,
    /// 失焦静音。
    MuteUnfocused,
    /// 无障碍实时音效字幕。
    Subtitles,
    /// 空间音效模式。
    SpatialAudio,
    /// 垂直同步。
    Vsync,
    /// 光影档位。
    Shaders,
    /// 渲染后端偏好，下次启动时生效。
    GraphicsBackend,
    /// 实验性硬件灯光遮挡，下次启动时生效。
    LampRayQuery,
    /// 材质包（下次进世界生效）。
    BlockPack,
    /// 材质精度（下次进世界生效）。
    TextureSize,
    /// 蓬松树叶。
    BushyLeaves,
    /// 装饰草疏密。
    GroundCover,
    /// 通用粒子密度。
    Particles,
    /// 高档光影的光晕与自动曝光。
    Glow,
    /// 最高档光影的景深。
    DepthBlur,
    GlobalLight,
    /// 天际融合雾效。
    ImprovedFog,
    /// 渲染比例。
    RenderScale,
    /// 时域超分开关。
    Upscale,
    /// 下次启动使用的超分算法。
    UpscaleMethod,
    /// 超分锐化。
    Sharpness,
    FrameGen,
    Occlusion,
    BasicHorizon,
    /// 帧率上限（0 为不限）。
    FpsCap,
    ShowFps,
    /// 准星信息面板。
    LookPanel,
    /// 朝向虚影预览。
    BuildGhostPreview,
    UiStyle,
    UiBrightness,
    /// 切场景按键提示的档位。
    SceneHints,
    /// 物品高级提示。
    AdvancedTips,
    /// 开发者工具与 F9 调试器。
    DevTools,
    /// 线程预算自动分配。
    ThreadAuto,
    /// 手动模拟线程数。
    SimThreads,
    /// 手动区块线程数。
    ChunkThreads,
    /// 界面语言。
    Language,
    /// 潜行 / 飞行下降的按住或切换模式。
    SneakMode,
    /// 疾跑的按住或切换模式。
    SprintMode,
    /// 反转鼠标垂直视角。
    InvertMouseY,
    /// 反转手柄垂直视角。
    InvertPadY,
    /// 防晕模式。
    Comfort,
    /// 减弱动态效果。
    ReducedMotion,
    /// 疾跑时视野变宽。
    SprintFov,
    /// 镜头随载具倾斜。
    VehicleTilt,
    /// 附近爆炸时镜头震动。
    BlastShake,
    /// 切换式攻击 / 挖掘。
    ToggleAttack,
    /// 切换式使用 / 放置。
    ToggleUse,
    /// 手柄摇杆径向死区。
    StickDeadzone,
    /// 手柄扳机数字触发阈值。
    TriggerThreshold,
    /// 地图上画不画某一类标记。
    MapMark(MapMark),
    /// 小地图的一项。
    Minimap(MiniField),
    /// 信息栏的一项。
    MapInfo(InfoField),
    /// 光照叠加的一项。
    LightGrid(LightField),
    /// 隐私模式：隐藏界面上的路标/地图坐标与服务器地址。
    PrivacyMode,
    /// 是否显示多人玩家方位指示条。
    ShowLocatorBar,
    /// 保留死亡点历史（旧死亡点转普通路标后不自动清理）。
    KeepDeathHistory,
}

/// 设置字段与界面标签键（语言包里的 `settings.field.*`）。
pub const FIELDS: &[(Field, &str)] = &[
    (Field::RenderDistance, "settings.field.render_distance"),
    (Field::DetailDistance, "settings.field.detail_distance"),
    (
        Field::SimulationDistance,
        "settings.field.simulation_distance",
    ),
    (Field::Fov, "settings.field.fov"),
    (Field::Sensitivity, "settings.field.sensitivity"),
    (Field::GuiScale, "settings.field.gui_scale"),
    (Field::Volume, "settings.field.volume"),
    (Field::AudioMusic, "settings.field.audio_music"),
    (Field::MusicGap, "settings.field.music_gap"),
    (Field::AudioAmbient, "settings.field.audio_ambient"),
    (Field::AudioBlocks, "settings.field.audio_blocks"),
    (Field::AudioMovement, "settings.field.audio_movement"),
    (Field::AudioCreatures, "settings.field.audio_creatures"),
    (Field::AudioUi, "settings.field.audio_ui"),
    (Field::MuteUnfocused, "settings.field.mute_unfocused"),
    (Field::Subtitles, "settings.field.subtitles"),
    (Field::SpatialAudio, "settings.field.spatial_audio"),
    (Field::Vsync, "settings.field.vsync"),
    (Field::Shaders, "settings.field.shaders"),
    (Field::GraphicsBackend, "settings.field.graphics_backend"),
    (Field::LampRayQuery, "settings.field.lamp_ray_query"),
    (Field::BlockPack, "settings.field.block_pack"),
    (Field::TextureSize, "settings.field.texture_size"),
    (Field::BushyLeaves, "settings.field.bushy_leaves"),
    (Field::GroundCover, "settings.field.ground_cover"),
    (Field::Particles, "settings.field.particles"),
    (Field::Glow, "settings.field.glow"),
    (Field::GlobalLight, "settings.field.global_light"),
    (Field::ImprovedFog, "settings.field.improved_fog"),
    (Field::DepthBlur, "settings.field.depth_blur"),
    (Field::RenderScale, "settings.field.render_scale"),
    (Field::Upscale, "settings.field.upscale"),
    (Field::UpscaleMethod, "settings.field.upscale_method"),
    (Field::Sharpness, "settings.field.sharpness"),
    (Field::FrameGen, "settings.field.frame_gen"),
    (Field::Occlusion, "settings.field.occlusion"),
    (Field::BasicHorizon, "settings.field.basic_horizon"),
    (Field::FpsCap, "settings.field.fps_cap"),
    (Field::ShowFps, "settings.field.show_fps"),
    (Field::LookPanel, "settings.field.look_panel"),
    (
        Field::BuildGhostPreview,
        "settings.field.build_ghost_preview",
    ),
    (Field::SceneHints, "settings.field.scene_hints"),
    (Field::UiStyle, "settings.field.ui_style"),
    (Field::UiBrightness, "settings.field.ui_brightness"),
    (Field::AdvancedTips, "settings.field.advanced_tips"),
    (Field::DevTools, "settings.field.dev_tools"),
    (Field::ThreadAuto, "settings.field.thread_auto"),
    (Field::SimThreads, "settings.field.sim_threads"),
    (Field::ChunkThreads, "settings.field.chunk_threads"),
    (Field::Language, "settings.field.language"),
    (Field::SneakMode, "settings.field.sneak_mode"),
    (Field::SprintMode, "settings.field.sprint_mode"),
    (Field::InvertMouseY, "settings.field.invert_mouse_y"),
    (Field::InvertPadY, "settings.field.invert_pad_y"),
    (Field::Comfort, "settings.field.comfort"),
    (Field::ReducedMotion, "settings.field.reduced_motion"),
    (Field::SprintFov, "settings.field.sprint_fov"),
    (Field::VehicleTilt, "settings.field.vehicle_tilt"),
    (Field::BlastShake, "settings.field.blast_shake"),
    (Field::ToggleAttack, "settings.field.toggle_attack"),
    (Field::ToggleUse, "settings.field.toggle_use"),
    (Field::StickDeadzone, "settings.field.stick_deadzone"),
    (Field::TriggerThreshold, "settings.field.trigger_threshold"),
    (
        Field::MapMark(MapMark::Hostile),
        "settings.field.map_hostile",
    ),
    (Field::MapMark(MapMark::Animal), "settings.field.map_animal"),
    (
        Field::MapMark(MapMark::Villager),
        "settings.field.map_villager",
    ),
    (Field::MapMark(MapMark::Player), "settings.field.map_player"),
    (Field::MapMark(MapMark::Item), "settings.field.map_item"),
    (Field::MapMark(MapMark::Other), "settings.field.map_other"),
    (Field::MapMark(MapMark::Heads), "settings.field.map_heads"),
    (Field::MapMark(MapMark::Names), "settings.field.map_names"),
    (
        Field::Minimap(MiniField::Round),
        "settings.field.minimap_round",
    ),
    (
        Field::Minimap(MiniField::Size),
        "settings.field.minimap_size",
    ),
    (
        Field::Minimap(MiniField::Rotate),
        "settings.field.minimap_rotate",
    ),
    (
        Field::Minimap(MiniField::Grid),
        "settings.field.minimap_grid",
    ),
    (
        Field::Minimap(MiniField::EnlargeFull),
        "settings.field.minimap_enlarge_full",
    ),
    (
        Field::Minimap(MiniField::Slope),
        "settings.field.minimap_slope",
    ),
    (
        Field::Minimap(MiniField::Depth),
        "settings.field.minimap_depth",
    ),
    (
        Field::Minimap(MiniField::MapColors),
        "settings.field.minimap_map_colors",
    ),
    (
        Field::Minimap(MiniField::Cave),
        "settings.field.minimap_cave",
    ),
    (
        Field::MapInfo(InfoField::Coords),
        "settings.field.info_coords",
    ),
    (
        Field::MapInfo(InfoField::Biome),
        "settings.field.info_biome",
    ),
    (
        Field::MapInfo(InfoField::Light),
        "settings.field.info_light",
    ),
    (Field::MapInfo(InfoField::Time), "settings.field.info_time"),
    (
        Field::MapInfo(InfoField::Hour12),
        "settings.field.info_hour12",
    ),
    (
        Field::MapInfo(InfoField::Angle),
        "settings.field.info_angle",
    ),
    (
        Field::LightGrid(LightField::On),
        "settings.field.light_grid",
    ),
    (
        Field::LightGrid(LightField::Min),
        "settings.field.light_min",
    ),
    (
        Field::LightGrid(LightField::Max),
        "settings.field.light_max",
    ),
    (Field::PrivacyMode, "settings.field.privacy_mode"),
    (Field::ShowLocatorBar, "settings.field.show_locator_bar"),
    (Field::KeepDeathHistory, "settings.field.keep_death_history"),
];
