//! 体素局的叠加界面：聊天框与命令、HUD 信息、小地图与全屏地图、昼夜时钟、路标。
//!
//! 这里持有全部叠加状态，窗口循环只做三件事：把按键交给 [`Overlay::key`]、每帧调用
//! [`Overlay::update`] 刷新、把 [`Overlay::draw`] 放进界面绘制。命令的执行在 `exec`。

pub(crate) use map_draw::mini_side;
use mw_chat::Chat;
use mw_map::MapCache;
use mw_mod_waypoints::PlayerView;
use mw_ui::i18n::tr_args;
use std::cell::RefCell;
use std::path::PathBuf;

mod chat_draw;
mod chat_hints;
mod chat_layout;
mod chat_style;
mod chat_usage;
mod claims;
mod clock;
mod combat_draw;
mod dash_draw;
mod death;
mod death_draw;
mod debug_draw;
pub mod dial;
mod dial_draw;
mod dimension;
mod exec;
mod exec_boxlist;
mod exec_diet;
mod exec_dim;
mod exec_dock;
mod exec_edit;
pub(crate) use exec_edit::sculpt_request;
mod exec_env;
mod exec_forceload;
mod exec_ring;
mod exec_vehicle;
mod gen_test;
mod goal;
mod help;
mod home;
mod hud;
mod hud_style;
mod hurt_draw;
mod init;
mod keys;
mod map_aerial;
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
mod map_mobs;
mod map_sidebar;
mod map_source;
mod map_store;
mod map_view;
mod map_waypoints;
mod minimap;
mod net_draw;
mod net_players;
mod peek;
mod persist;
mod pin;
mod points_io;
mod remote_done;
mod remote_words;
pub(crate) use hud::facing;
pub(crate) use remote_words::server_words;
mod probe_panel;
mod say;
mod space_hud;
mod space_hud_env;
mod stage;
mod status_draw;
pub(crate) mod theme_bridge;
mod time_hold;
mod toast_draw;
mod vitals_draw;
mod vitals_icons;
mod vitals_layout;
mod web_console;
mod web_pairing;

pub use clock::DayClock;
pub use dash_draw::{DashLine, DashTone};
pub use death_draw::{DeathAction, DeathFocus};
pub use hud::{HudInfo, ToastView};
pub use keys::Press;
pub(crate) use map_mobs::PlayerDot;
pub use net_draw::{NetAction, NetBadgeKind, NetHudState};

/// 小地图的像素边长（显示时放大两倍）。
pub(crate) const MINI_PX: u32 = 96;

pub struct Overlay {
    pub chat: Chat,
    pub clock: DayClock,
    /// 单机唯一玩家在当前维度的路标视图；状态在路标域，随存档写出。
    pub waypoints: PlayerView,
    waypoints_ready: bool,
    claims: claims::ClaimsEntry,
    /// 本机网页控制台，设置了 `MW_WEB_CONSOLE_PORT` 才有。
    web: Option<web_console::WebConsole>,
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
    /// F3+H 停住时间、F3+N 走一步。
    pub time_hold: time_hold::TimeHold,
    /// F3+I 钉住一个方块看状态。
    pub pin: pin::Pin,
    /// F3+V、F3+C、F3+O 看中间画面。
    pub peek: peek::Peeker,
    /// F3+L 锁真实帧、F3+K 开关插帧。
    pub gen_test: gen_test::GenTest,
    /// 按过 F3+Y：实验版的超分对比切到下一项。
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
    claim_team_draft: RefCell<String>,
    web_pairing_cmd: RefCell<Option<web_pairing::WebPairingCmd>>,
    /// 音效：每帧由窗口循环喂游戏状态。
    pub sfx: crate::sfx::Sfx,
}

impl Overlay {
    /// 存地图里改过的区域，`durable` 时等落盘。路标在路标域里，由
    /// [`Overlay::flush_waypoints`] 随存档批次写出。
    pub fn save(&mut self, durable: bool) -> Vec<String> {
        self.map_store.save(&self.dim, &mut self.cache, durable)
    }

    /// 体征与饮食随开档的玩家记录还原；保存由宿主统一暂存，见 `VoxelUi::stage`。
    pub fn load_vitals(&self, game: &mut mw_play::VoxelGame) {
        persist::load_vitals(game);
    }

    /// 接上声卡和资源包里的音效。开一局时调用一次；测试不调用，保持无声。
    pub fn start_audio(&mut self, pack: Option<PathBuf>) {
        self.start_audio_with_device(pack, None);
    }

    /// 接上指定输出设备的声卡和资源包里的音效（`None` 表示默认设备）。
    pub fn start_audio_with_device(&mut self, pack: Option<PathBuf>, device: Option<&str>) {
        self.sfx = crate::sfx::Sfx::open_with_device(pack, device);
    }

    pub(crate) fn set_cheats(&mut self, on: bool) {
        self.cheats = on;
        persist::save_cheats(self.world.as_deref(), on);
    }

    /// 当前是否允许作弊类命令和飞行：创造模式，或作弊开关打开。
    pub fn may_cheat(&self, creative: bool) -> bool {
        creative || self.cheats
    }

    /// 每帧一次：按当前权限同步飞行许可和聊天补全范围。
    pub fn sync_permissions(&mut self, game: &mut mw_play::VoxelGame, creative: bool) {
        let ok = self.may_cheat(creative);
        game.allow_flight(ok || self.remote_fly);
        game.set_sculpt_allowed(ok);
        // 联机时能不能用由服务端判，补全不藏。
        self.chat.restrict_privileged = !ok && self.net.is_none();
    }

    /// 每帧一次，需要可写的游戏：执行网页排进来的订单与单机领地命令。
    pub fn run_web_orders(&mut self, game: &mut mw_play::VoxelGame) {
        self.run_pending_claims(game);
        if let Some(web) = &self.web {
            web.run_orders(game);
        }
    }

    /// 每帧一次：同步环境时钟，刷新地图缓存。帧率由窗口按实际展示间隔提供。
    pub fn update(&mut self, game: &mw_play::VoxelGame, _dt: f32, now: f64, _paused: bool) {
        self.now = now;
        let o = self.mini.opts;
        let relief = mw_map::Relief {
            slope: o.slope,
            depth: o.depth,
        };
        if self.cache.set_relief(relief) {
            self.gfx.borrow_mut().mark_dirty();
        }
        self.follow_dimension(game);
        self.clock.sync_from_environment(&game.environment_view());
        self.clock.freeze(game.time_frozen());
        if let Some(web) = &mut self.web {
            web.tick(game, &self.waypoints);
        }
        let visible = self.minimap || self.map.open;
        if visible {
            let changed = self.map_feed.step(game, &mut self.cache);
            self.gfx.borrow_mut().columns_changed(&self.cache, &changed);
            self.dots.collect(game, &self.cache);
        }
    }
}

#[cfg(test)]
mod chat_draw_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_cmds;
#[cfg(test)]
mod tests_docks;
#[cfg(test)]
mod tests_hosted;
#[cfg(test)]
mod tests_life;
#[cfg(test)]
mod tests_minimap;
#[cfg(test)]
mod tests_rect;
#[cfg(test)]
mod tests_s11;
#[cfg(test)]
mod tests_singleplayer;
#[cfg(test)]
mod tests_stage;
#[cfg(test)]
mod tests_theme;
#[cfg(test)]
mod tests_view;
#[cfg(test)]
mod vitals_draw_tests;
