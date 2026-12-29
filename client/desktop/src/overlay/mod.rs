//! 体素局的叠加界面：聊天框与命令、HUD 信息、小地图与全屏地图、昼夜时钟、路标。
//! 这里持有全部叠加状态，窗口循环只做三件事：把按键交给 [`Overlay::key`]、每帧调用 [`Overlay::update`] 刷新、把 [`Overlay::draw`] 放进界面绘制。聊天命令经联机会话转发，不在这里执行。

use mw_chat::Chat;
use mw_map::MapCache;
use mw_mod_waypoints::PlayerView;
use mw_ui::i18n::tr_args;
use std::{cell::RefCell, path::PathBuf};
pub(crate) use {
    bio::bio_hud_view, exec_edit::sculpt_request, expedition::hud_view as expedition_hud_view,
    hud::facing, magic::hud_view as magic_hud_view, mainline::hud_view as mainline_hud_view,
    map_draw::mini_side, map_limits::MapLimits, peek::Peeker, remote_words::server_words,
};

mod advancement_toast;
mod alert_hint;
mod bio;
mod chat_draw;
mod chat_hints;
mod chat_layout;
mod chat_style;
mod chat_usage;
mod claims;
mod clock;
mod combat_draw;
mod combat_victory;
mod dash_draw;
mod death;
mod death_draw;
mod debug_draw;
pub mod dial;
mod dial_draw;
mod dimension;
mod edition_victory;
mod effect_hud;
mod exec;
mod exec_boxlist;
mod exec_edit;
mod expedition;
mod factory_victory;
mod gen_test;
mod goal;
mod help;
mod hud;
mod hud_style;
mod hurt_draw;
mod init;
pub mod instruments;
mod keys;
mod light_grid;
mod magic;
mod mainline;
mod map_aerial;
mod map_cave;
mod map_claims;
mod map_claims_drawer;
mod map_docks;
mod map_draw;
mod map_frame;
mod map_full;
mod map_heads;
mod map_info;
mod map_layers;
mod map_limits;
mod map_menu;
mod map_menu_draw;
mod map_menu_widgets;
mod map_mobs;
mod map_privacy;
mod map_sidebar;
mod map_source;
mod map_store;
mod map_view;
mod map_waypoints;
mod minimap;
mod net_draw;
mod net_players;
mod peek;
mod permissions;
mod persist;
mod pin;
mod points_io;
mod probe_panel;
pub mod realm_relink;
mod remote_done;
mod remote_words;
mod sampling;
mod save;
mod say;
mod scene_hint_draw;
mod space_hud;
mod space_hud_env;
mod stage;
mod status_draw;
mod subtitles_draw;
pub(crate) mod theme_bridge;
mod time_hold;
mod toast_draw;
mod vitals_draw;
mod vitals_glass;
mod vitals_icons;
mod vitals_layout;
mod web_console;
mod web_pairing;
mod wp_share;
mod wp_ui;

pub use clock::DayClock;
pub use dash_draw::{DashLine, DashTone};
pub use death_draw::{DeathAction, DeathFocus};
pub use hud::{HudInfo, ToastView};
pub use keys::Press;
pub(crate) use map_mobs::PlayerDot;
pub use net_draw::{NetAction, NetBadgeKind, NetHudState, SocialCmd};

/// 小地图的像素边长（显示时放大两倍）。
pub(crate) const MINI_PX: u32 = 96;

pub struct Overlay {
    pub chat: Chat,
    pub clock: DayClock,
    /// 单机唯一玩家在当前维度的路标视图；状态在路标域，随存档写出。
    pub waypoints: PlayerView,
    claims: claims::ClaimsEntry,
    /// 本机网页控制台，设置了 `MW_WEB_CONSOLE_PORT` 才有。
    web: Option<web_console::WebConsole>,
    /// 版本只靠任务书引导时不画开局目标。
    pub(crate) quests_only: bool,
    /// 开局目标进度。
    goal: mw_play::first_line::FirstLine,
    /// 正在试玩的场景标识，和进场时要一直挂着的说明。
    trial: Option<(&'static str, Option<String>)>,
    /// 背包、机器或创造物品栏开着。
    pub window_open: bool,
    /// F1 隐藏全部 HUD。
    pub shown: bool,
    /// F3 调试信息。
    pub debug: bool,
    /// F3+P 导出当前位置的显卡报告。
    pub gpu_export: crate::gpu_bench::live::Export,
    /// F3+S 采样开关。
    pub sampling: sampling::Sampling,
    /// F3+H 停住时间、F3+N 走一步。
    pub time_hold: time_hold::TimeHold,
    /// F3+I 钉住一个方块看状态。
    pub pin: pin::Pin,
    /// F3+V、F3+C、F3+O 看中间画面。
    pub peek: peek::Peeker,
    /// F3+L 锁真实帧、F3+K 开关插帧。
    pub gen_test: gen_test::GenTest,
    /// 按过 F3+Y：切换实验版的通用超分测试。
    pub upscale_next: bool,
    /// F6 开发者探针面板。
    pub probe_panel: bool,
    /// 命令想放进系统剪贴板的文字，由窗口循环取走。
    pub clipboard: Option<String>,
    /// F5 视角。
    pub view: mw_player::ViewMode,
    /// F3+G 区块边界、F3+B 碰撞盒、F3+M 载具五大物理中心。
    pub show_chunks: bool,
    pub show_hitbox: bool,
    pub show_centers: bool,
    /// F3+F6：F3 面板精简（只留帧率与坐标）。
    pub debug_brief: bool,
    /// F3 是否按着，以及按着期间有没有用过组合键（用过就不再在松开时开关面板）。
    f3_down: bool,
    f3_combo: bool,
    pub minimap: bool,
    /// 小地图的样子和这一局里对它的操作。
    pub(crate) mini: minimap::MiniState,
    /// 作弊开关：打开后生存模式也能用 /give、/clear 和飞行。
    pub cheats: bool,
    /// 联机时服务端已许可的 `/fly`。
    remote_fly: bool,
    pub map: map_draw::MapState,
    /// 全屏地图上显示的停靠点，地图打开时由窗口循环填。
    pub docks: Vec<mw_play::docks::DockPoint>,
    cache: MapCache,
    map_feed: map_source::MapFeed,
    cave: map_cave::CaveMap,
    /// 小地图下方的信息栏。
    pub info: map_info::InfoBar,
    lights: light_grid::LightMarks,
    /// 小地图上的生物和其他玩家。
    pub dots: map_mobs::Dots,
    /// 服务器关掉了哪些地图功能。
    pub limits: map_limits::MapLimits,
    map_store: map_store::MapStore,
    /// 地图缓存与路标当前对应的维度（`FileSlug`），随活动维度切换，见 `dimension`。
    dim: String,
    gfx: RefCell<map_draw::Gfx>,
    /// 旧单机的世界目录；由服务端管存档时（联机、本地宿主）为空。
    world: Option<PathBuf>,
    /// 界面层放自己文件（地图、目标）的目录；联机时为空。
    files: Option<PathBuf>,
    /// 上次定时存地图的时刻，秒。
    saved_at: f64,
    /// 当前时刻，秒，用来给聊天行打时间戳。
    now: f64,
    /// 刚刚用按键关掉了聊天或地图：本帧的按键不要再交给物品界面（否则 Esc 会顺手打开菜单）。
    swallow: bool,
    /// 死着时画面上写的死因；活着为空。
    pub death_cause: Option<String>,
    death_action: RefCell<Option<DeathAction>>,
    death_focus: std::cell::Cell<DeathFocus>,
    /// 按住 Tab 显示联机在线玩家列表。
    pub show_players: bool,
    /// 按住调速键时飞行速度条的滑块位置。
    pub speed_dial: Option<f32>,
    /// 远程联机模式下的连接状态与玩家列表；单人模式为 `None`。
    pub net: Option<NetHudState>,
    net_action: RefCell<Option<NetAction>>,
    net_focus: std::cell::Cell<bool>,
    map_sidebar_cmd: RefCell<Option<map_sidebar::MapCmd>>,
    /// 大地图的右键菜单。
    pub map_menu: map_menu::MenuState,
    /// B 键新建路标弹窗与 U 键路标管理列表。
    pub wp_ui: wp_ui::WpUiState,
    /// 门路重连器六厅选择弹窗。
    pub realm_relink: realm_relink::RealmRelinkState,
    /// 隐私模式：在界面上隐藏路标/地图坐标与服务器地址，不改变底层真实值。
    pub privacy: bool,
    /// 保留死亡点历史：新死亡发生时旧死亡点转普通路标并保留；关闭时只留最近 3 个。
    pub keep_death_history: bool,
    /// 当前生效的渲染距离（区块数），用于裁剪局部路标。
    pub render_distance_chunks: u32,
    privacy_toggle: std::cell::Cell<bool>,
    privacy_rect: std::cell::Cell<Option<egui::Rect>>,
    claim_team_draft: RefCell<String>,
    web_pairing_cmd: RefCell<Option<web_pairing::WebPairingCmd>>,
    /// 切场景时的按键提示。
    hint: scene_hint_draw::HintView,
    /// 音效：每帧由窗口循环喂游戏状态。
    pub sfx: crate::sfx::Sfx,
    /// 底座主线通关结算与致谢页流转状态。
    mainline_victory: RefCell<mw_ui::mainline::MainlineVictoryFlow>,
    /// 战斗玩法包通关结算浮层状态（按 `run_id` 幂等）。
    combat_victory: RefCell<combat_victory::CombatVictoryState>,
    victory_translator: RefCell<mw_uipaint::Translator>,
    victory_action: RefCell<Option<mw_ui::VictoryAction>>,
    pub(crate) victory_shown: bool,
    pub(crate) active_victory_track: std::cell::Cell<Option<mw_ui::VictoryTrack>>,
    pub(crate) expedition_victory_shown: bool,
    pub(crate) expedition_collapsed: bool,
    pub(crate) factory_victory_shown: bool,
    magic_victory: RefCell<Option<mw_ui::VictoryOverlay>>,
    magic_victory_action: RefCell<Option<mw_ui::VictoryAction>>,
    magic_victory_shown: bool,
    bio_victory: RefCell<Option<mw_ui::VictoryOverlay>>,
    bio_victory_action: RefCell<Option<mw_ui::VictoryAction>>,
    pub(crate) bio_victory_shown: bool,
    advancement_toasts: RefCell<advancement_toast::AdvancementToastQueue>,
}

#[cfg(test)]
mod chat_draw_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_bio;
#[cfg(test)]
mod tests_cmds;
#[cfg(test)]
mod tests_combat_hud;
#[cfg(test)]
mod tests_docks;
#[cfg(test)]
mod tests_expedition;
#[cfg(test)]
mod tests_hosted;
#[cfg(test)]
mod tests_life;
#[cfg(test)]
mod tests_magic;
#[cfg(test)]
mod tests_mainline;
#[cfg(test)]
mod tests_map_menu;
#[cfg(test)]
mod tests_minimap;
#[cfg(test)]
mod tests_rect;
#[cfg(all(test, feature = "factory"))]
mod tests_rig;
#[cfg(test)]
mod tests_s11;
#[cfg(test)]
mod tests_stage;
#[cfg(test)]
mod tests_stage_goal;
#[cfg(test)]
mod tests_theme;
#[cfg(test)]
mod tests_view;
#[cfg(test)]
mod tests_wp_share;
#[cfg(test)]
mod tests_wp_ui;
#[cfg(test)]
mod vitals_draw_tests;
