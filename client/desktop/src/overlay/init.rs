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
        let victory_shown = mainline::load_victory_shown(files.as_deref());
        let expedition_victory_shown = expedition::load_victory_shown(files.as_deref());
        let expedition_collapsed = expedition::load_collapsed(files.as_deref());
        let factory_victory_shown = factory_victory::load_factory_victory_shown(files.as_deref());
        let magic_victory_shown = magic::load_victory_shown(files.as_deref());
        let bio_victory_shown = bio::load_bio_victory_shown(files.as_deref());
        let mut map_store = map_store::MapStore::new(files.clone());
        let out = Self {
            gpu_export: Default::default(),
            time_hold: Default::default(),
            sampling: Default::default(),
            pin: Default::default(),
            peek: Default::default(),
            gen_test: Default::default(),
            upscale_next: false,
            chat: Chat::default(),
            clock: DayClock::default(),
            waypoints: PlayerView::new(points_io::SOLO, &main_slug, cfg!(feature = "claims")),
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
            mini: Default::default(),
            cheats: persist::load_cheats(world.as_deref()),
            goal: goal::load(files.as_deref()),
            quests_only: false,
            trial: None,
            map: map_draw::MapState::default(),
            docks: Vec::new(),
            cache: map_store.load(&main_slug),
            map_feed: Default::default(),
            cave: Default::default(),
            dots: Default::default(),
            limits: Default::default(),
            info: Default::default(),
            lights: Default::default(),
            map_store,
            gfx: RefCell::default(),
            dim: main_slug,
            world,
            files,
            saved_at: 0.,
            now: 0.,
            swallow: false,
            death_cause: None,
            death_action: RefCell::new(None),
            death_focus: std::cell::Cell::new(death_draw::DeathFocus::Respawn),
            show_players: false,
            speed_dial: None,
            net: None,
            net_action: RefCell::new(None),
            net_focus: std::cell::Cell::new(false),
            map_sidebar_cmd: RefCell::new(None),
            map_menu: Default::default(),
            wp_ui: Default::default(),
            realm_relink: Default::default(),
            privacy: false,
            keep_death_history: false,
            render_distance_chunks: 12,
            privacy_toggle: std::cell::Cell::new(false),
            privacy_rect: std::cell::Cell::new(None),
            claim_team_draft: RefCell::new(String::new()),
            web_pairing_cmd: RefCell::new(None),
            hint: Default::default(),
            sfx: crate::sfx::Sfx::default(),
            mainline_victory: RefCell::new(mw_ui::mainline::MainlineVictoryFlow::default()),
            combat_victory: RefCell::new(combat_victory::CombatVictoryState::default()),
            victory_translator: RefCell::new(mw_uipaint::Translator::new(1.0)),
            victory_action: RefCell::new(None),
            victory_shown,
            active_victory_track: std::cell::Cell::new(None),
            expedition_victory_shown,
            expedition_collapsed,
            factory_victory_shown,
            magic_victory: RefCell::new(None),
            magic_victory_action: RefCell::new(None),
            magic_victory_shown,
            bio_victory: RefCell::new(None),
            bio_victory_action: RefCell::new(None),
            bio_victory_shown,
            advancement_toasts: RefCell::default(),
        };
        out
    }

    /// 开局读路标与领地视图；没有世界目录时什么也不做。
    pub fn load_home(&mut self) {
        if self.world.is_none() {
            return;
        }
        match self.load_points() {
            Ok(()) => self.refresh_claims(),
            Err(e) => self.say_fail(tr_args("desk.overlay.waypoints_failed", &[("err", &e)])),
        }
    }

    /// 聊天框、全屏地图、路标面板、门路重连器窗口、联机断线弹窗、通关结算或死亡画面打开着：鼠标要释放，按键归它们。
    pub fn captures(&self) -> bool {
        self.chat.is_open()
            || self.map.open
            || self.wp_ui.is_open()
            || self.realm_relink.is_open()
            || self.victory_open()
            || self.magic_victory_open()
            || self.bio_victory_open()
            || self.combat_victory_open()
            || self
                .net
                .as_ref()
                .is_some_and(|n| n.show_modal || n.social_open())
    }

    /// 输入归属：聊天、全屏地图、路标面板、联机弹窗、通关结算和物品界面（`panel_open`）里最上面的一层。
    pub fn focus(&self, panel_open: bool) -> mw_hudlayout::Focus {
        use mw_hudlayout::Layer;
        let modal = self.net.as_ref().is_some_and(|n| n.show_modal);
        mw_hudlayout::Focus::new()
            .with(self.chat.is_open(), Layer::Chat, "chat")
            .with(self.map.open, Layer::Panel, "map")
            .with(panel_open, Layer::Panel, "ui")
            .with(self.wp_ui.is_open(), Layer::Modal, "waypoints")
            .with(self.realm_relink.is_open(), Layer::Modal, "realm_relink")
            .with(
                self.victory_open() || self.bio_victory_open(),
                Layer::Modal,
                "victory",
            )
            .with(self.magic_victory_open(), Layer::Modal, "magic_victory")
            .with(self.combat_victory_open(), Layer::Modal, "combat_victory")
            .with(modal, Layer::Modal, "net")
    }

    /// 让本帧的按键和文字不进物品界面。
    pub fn swallow_keys(&mut self) {
        self.swallow = true;
    }

    /// 本帧是否该把按键挡在物品界面之外；读一次就清掉。
    pub fn take_swallow(&mut self) -> bool {
        std::mem::take(&mut self.swallow) || self.captures()
    }
}
