//! 窗口循环：先是标题主菜单，从菜单进入一局游戏，游戏里可返回标题。
use crate::render_host::RenderHost;
use crate::{overlay::Overlay, probe::timed, voxel_ui::VoxelUi, voxel_view as view};
use glam::Vec2;
use mw_play::VoxelGame;
use mw_scene::scene::Frame;
pub(crate) use pacing::{cover_from_env, BUSHY_CHUNKS};
use shell::Shell;
use std::{collections::HashSet, path::PathBuf, sync::Arc, time::Instant};
use winit::{event_loop::ActiveEventLoop, keyboard::KeyCode as Key, window::Window};

#[cfg(not(target_os = "android"))]
mod auto_scale;
pub(crate) mod backdrop;
mod background;
pub(crate) mod binds;
mod build_qol;
mod build_qol_draw;
mod chunk_diag;
mod clipboard;
mod command;
mod cursor;
mod dash;
mod draw;
mod outfit_cmd;

#[cfg(test)]
mod dash_tests;
mod debug_hud;
#[cfg(feature = "factory")]
mod demo;
mod events;
mod flow;
mod flow_pad;
mod framegen;
mod gamepad;
mod hand;
mod hosting;
mod input;
mod keymap_file;
mod life;
mod lifecycle;
mod loading;
mod lookat;
mod map_sync;
#[cfg(any(target_os = "android", test))]
mod mobile_scale;
mod open;
mod pacer;
mod pacing;
mod perf;
mod pick;
pub(crate) mod players;
mod quest_link;
mod quick;
mod redraw_watch;
mod remote;
mod render_completion;
#[cfg(feature = "factory")]
pub(crate) const LOADED_SYNC_INTERVAL: std::time::Duration = remote::LOADED_SYNC_INTERVAL;
mod remote_chat;
mod remote_for;
mod remote_inv;
mod remote_life;
mod save;
mod seed;
mod shaders;
pub(crate) mod shell;
mod shot;
mod signal_probe;
mod snapshot;
mod social;
mod speed_dial;
mod status;
mod title;
mod touch;
mod trial;
mod ui_actions;
mod vehicles;
pub(crate) mod wire;

pub(crate) struct Play {
    feed: crate::render_host::Feed,
    pub(crate) window: Arc<Window>,
    gui: egui_winit::State,
    gpu: Box<dyn RenderHost>,
    render_completion: render_completion::RenderCompletion,
    world: Option<PathBuf>,
    pub(crate) game: VoxelGame,
    pub(crate) vui: VoxelUi,
    notices: mw_ui::NoticeQueue,
    pub(crate) keys: HashSet<Key>,
    last: Instant,
    pacer: pacer::Pacer,
    display: snapshot::Display,
    present: String,
    shaders: shaders::Shaders,
    generation: framegen::Control,
    weather: view::WeatherView,
    pub(crate) particles: crate::particles::ParticleHost,
    blasts: crate::blast_view::BlastView,
    hurt: crate::hurt_view::HurtView,
    moving: crate::moving::Moving,
    hand: crate::hand::Hand,
    start: Instant,
    pub(crate) locked: bool,
    mouse: Vec2,
    scroll: i32,
    slot: Option<usize>,
    attack: bool,
    /// 攻击键按下过：按下和松开落在同一帧里时也要算一次。
    attack_pressed: bool,
    /// 下一帧截图；中键则在下一帧选取准星对着的东西。
    shot: bool,
    pick: bool,
    /// `Ctrl+中键` 带数据选取标记（严格由服务端创造模式权限核验）。
    pick_data: bool,
    /// 9 套独立创造快捷栏预设（本地持久化，有界校验）。
    hotbar_presets: mw_play::HotbarPresets,
    using: bool,
    use_pressed: bool,
    holding: String,
    pub(crate) overlay: Overlay,
    pub(crate) cursor_state: cursor::CursorState,
    ime: bool,
    sprint_tap: bool,
    /// 准星指着的东西，交互菜单用。
    looked_at: Option<quick::Looked>,
    /// 扩展登记的动作与订阅。
    extensions: mw_keymap::Extensions,
    /// 交互菜单打开时指着的物品。
    interact_item: Option<mw_items::ItemId>,
    /// 按着的修饰键与按下时的翻译结果，和疾跑绑定无关（Ctrl+Q 整组丢弃用）。
    input: binds::InputState,
    /// 输入法正在组字：这时的回车、方向键属于输入法，不能提交命令。
    preedit: bool,
    cursor: (f32, f32),
    left_down: bool,
    /// 玩家选了“返回标题”，窗口循环收到后换回标题界面。
    leave: bool,
    /// 离开后去性能测试页而不是标题。
    perf: bool,
    pad: gamepad::GamepadInput,
    touch: touch::Touch,
    pad_ui: Vec<mw_ui::UiEvent>,
    peers: players::Peers,
    pub(crate) net: Option<mw_net::NetSession>,
    pub(crate) host: Option<mw_local_host::LocalHost>,
    lan: hosting::LanState,
    _relay_tunnel: Option<remote::DirectTunnel>,
    /// 进场后要发给服务端的指令，发完即空。
    entry_commands: Vec<String>,
    /// 试玩大地图的传送状态；其他世界里没有。
    #[cfg(feature = "trials")]
    tour: Option<trial::TourState>,
    remote_inv: remote_inv::RemoteInv,
    quest_link: quest_link::QuestLink,
    last_loaded_sync: Instant,
    thread_auto: bool,
    /// 指挥台俯视视角。
    command: command::Command,
    #[cfg(feature = "factory")]
    demo: Option<Box<demo::Preview>>,
    #[cfg(feature = "factory")]
    demo_key_up: Option<Key>,
}
pub use shell::run;
pub(crate) use shell::run_with_backend;
#[cfg(any(feature = "factory", test))]
pub(crate) use status::hud_info;
