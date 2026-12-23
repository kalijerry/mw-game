//! 叠加界面初始构造。

use super::*;

impl Overlay {
    /// 创建默认叠加界面状态；有世界目录时稍后由 `load_home` 读取路标与领地。
    pub fn new(world: Option<PathBuf>) -> Self {
        Self::build(world.clone(), world)
    }

    /// 本地宿主的世界：探索过的地图和目标存在世界目录里，世界存档和作弊开关只由宿主写。
    pub fn hosted(dir: PathBuf) -> Self {
        Self::build(None, Some(dir))
    }

    /// `world` 是旧单机自己存档的世界，`files` 是界面层放自己文件的目录。
    fn build(world: Option<PathBuf>, files: Option<PathBuf>) -> Self {
        let main_slug = mw_play::main_dimension_slug();
        let mut map_store = map_store::MapStore::new(files.clone());
        let mut out = Self {
            gpu_export: Default::default(),
            time_hold: Default::default(),
            pin: Default::default(),
            peek: Default::default(),
            gen_test: Default::default(),
            upscale_next: false,
            chat: Chat::default(),
            clock: DayClock::default(),
            waypoints: PlayerView::new(points_io::SOLO, &main_slug, cfg!(feature = "claims")),
            waypoints_ready: false,
            claims: claims::ClaimsEntry::default(),
            // 本地宿主的网页控制台开在服务端里，界面层不再另开一个。
            web: (world.is_some() || files.is_none())
                .then(|| web_console::WebConsole::from_env(files.clone()))
                .flatten(),
            window_open: false,
            shown: true,
            debug: false,
            probe_panel: false,
            clipboard: None,
            remote_fly: false,
            view: mw_player::ViewMode::First,
            show_chunks: false,
            show_hitbox: false,
            show_centers: false,
            debug_brief: false,
            f3_down: false,
            f3_combo: false,
            minimap: true,
            cheats: persist::load_cheats(world.as_deref()),
            goal: goal::load(files.as_deref()),
            trial: None,
            map: map_draw::MapState::default(),
            docks: Vec::new(),
            cache: map_store.load(&main_slug),
            map_feed: Default::default(),
            dots: Default::default(),
            map_store,
            gfx: RefCell::default(),
            dim: main_slug,
            world,
            files,
            saved_at: 0.,
            now: 0.,
            swallow: false,
            death_cause: None,
            show_players: false,
            speed_dial: None,
            net: None,
            net_action: RefCell::new(None),
            sfx: crate::sfx::Sfx::default(),
        };
        out.waypoints_ready = out.world.is_none();
        out
    }
}
