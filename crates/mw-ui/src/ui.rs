//! 界面总入口：决定当前显示哪一屏，并把事件分发下去。
use crate::action::UiAction;
use crate::input::{Key, UiEvent};
use crate::inventory_screen::InventoryScreen;
use crate::label_screen::LabelScreen;
use crate::list_screen::ListScreen;
use crate::machine::{MachineModel, MachineScreen};
use crate::settings::Settings;
use crate::vault_screen::VaultScreen;
use crate::{cabinet_screen::CabinetScreen, draw::DrawList, drive_screen::DriveScreen};
use crate::{menu::Menu, pack_ui::UiScope};
use crate::{recipe_view::RecipeScreen, route_screen::RouteScreen};
use crate::{site_screen::SiteScreen, tank_screen::TankScreen};
use mw_items::{ItemRegistry, PlayerInv, RecipeRegistry};
mod screen_event;

/// 界面读取的只读数据。
#[derive(Clone, Copy)]
pub struct Data<'a> {
    pub items: &'a ItemRegistry,
    pub recipes: &'a RecipeRegistry,
}
pub enum Screen {
    /// 只有快捷栏和准星，鼠标由游戏接管。
    Hud,
    Inventory(Box<InventoryScreen>),
    /// 创造模式的物品栏：分类标签页，“背包”标签里是普通背包。
    Creative(Box<crate::creative_screen::CreativeScreen>),
    Machine(Box<MachineScreen>),
    Recipes(Box<RecipeScreen>),
    Label(Box<LabelScreen>),
    /// 内容由宿主自己画（例如带多行文本框的窗口）：这里只接管鼠标键盘，Esc 关闭。
    External,
    List(Box<ListScreen>),
    Form(Box<crate::form_screen::FormScreen>),
    Route(Box<RouteScreen>),
    Frequency(Box<crate::frequency::FrequencyScreen>),
    Tank(Box<TankScreen>),
    Site(Box<SiteScreen>),
    Disposal(Box<crate::disposal_screen::Screen>),
    Casting(Box<crate::casting_screen::CastingScreen>),
    /// 制图台专用界面（放大比例 / 复制分身 / 锁定副本）。
    Cartography(Box<crate::cartography_screen::CartographyScreen>),
    /// 铭刻附魔三页签界面（铭刻 / 重铸融合 / 祛魔解刻）。
    Enchant(Box<crate::enchant_screen::EnchantScreen>),
    /// 载具蓝图工坊与车队/停靠管理面板。
    Fleet(Box<crate::fleet_screen::FleetScreen>),
    Vault(Box<VaultScreen>),
    Drive(Box<DriveScreen>),
    Cabinet(Box<CabinetScreen>),
    Pattern(Box<crate::pattern_screen::PatternScreen>),
    Providers(Box<crate::provider_screen::ProviderScreen>),
    Order(Box<crate::order_screen::OrderScreen>),
    /// 任务书；状态存在 [`Ui`] 里，关窗后保留。
    Quests,
    Menu(Box<Menu>),
    /// 轮盘、交互菜单、动作搜索。
    Quick(Box<crate::quick::QuickScreen>),
}

pub struct Ui {
    pub(crate) text_sel: crate::text_select::TextSelect,
    pub screen: Screen,
    pub settings: Settings,
    pub(crate) size: (f32, f32),
    /// 创造模式：按 E 打开创造物品栏而不是普通背包。
    pub(crate) creative: bool,
    /// 准星信息卡；只在没有打开界面时画。
    pub(crate) look: Option<crate::look_card::LookCard>,
    pub(crate) quests: Option<Box<crate::quest_screen::QuestScreen>>,
    pub(crate) audio_devices: Vec<String>,
    pub(crate) audio_notice: Option<String>,
    pub(crate) sound_catalog: Vec<crate::sound_mute_page::SoundCatalogItem>,
    pub(crate) recent_sounds: Vec<(String, crate::settings::audio::SoundChannel)>,
    pub(crate) sound_mute_notice: Option<String>,
    pub(crate) sounds: Vec<crate::ui_audio::UiSound>,
    /// 宿主报告的按键场景（空即步行）和是否在飞；打开轮盘时的场景另记一份。
    pub(crate) key_scene: (Option<mw_keymap::Scene>, bool),
    pub(crate) wheel_scene: String,
    pub(crate) scope: UiScope,
    /// 刚离开的界面还没被取走的格子操作（关窗时的退回记录）。
    pub(crate) left_ops: Vec<crate::slot_ops::SlotOp>,
    pub(crate) dock: crate::lookup_dock::LookupDock,
    pub(crate) rail: crate::bookmark_rail::BookmarkRail,
    pub(crate) bookmarks: mw_items::BookmarkStore,
    pub(crate) hud_tracker: crate::hud_tracker::HudTrackerConfig,
    pub(crate) hud_avoid: Vec<crate::draw::Rect>,
    pub(crate) quest_tracker_external: bool,
    /// 玩家是否死亡：死亡时 HUD 不画准星（死亡界面盖在上面），由 voxel_app 每帧同步。
    pub dead: bool,
    pub(crate) col_nav: crate::pad_nav::ThreeColNav,
    pub(crate) overlay_hidden: bool,
    /// 叠在当前界面上的生产流程图。
    pub(crate) flow: Option<Box<crate::flow_view::FlowView>>,
    pub(crate) plan_panel: Option<Box<crate::ui_lookup_win::PlanPanel>>,
    /// 实验版给的实验项，暂停菜单据此显示实验页。
    pub(crate) lab: Vec<crate::menu::LabRow>,
    pub(crate) lan: Option<crate::menu::LanStatus>,
    pub(crate) touch: bool,
    pub(crate) scale: f32,
    /// 当前局饮食营养平衡视图快照（创造模式为 `None`）。
    pub(crate) diet: Option<crate::diet_panel::DietView>,
    /// 服务端按触达范围与锁权限汇总的附近可用箱子物品总量（只读展示与规划预览用）。
    pub(crate) nearby_stock: std::collections::BTreeMap<mw_items::ItemId, u32>,
    /// 纯底座进度里程碑树与单玩家进度/统计快照（零玩法包可用）。
    pub(crate) adv_tree: mw_quest::AdvTree,
    pub(crate) adv_progress: mw_quest::AdvProgress,
    pub(crate) adv_loaded: bool,
    pub(crate) player_stats: mw_quest::PlayerStats,
    pub(crate) pending_adv_toasts: Vec<mw_quest::AdvNode>,
}

impl Ui {
    /// 换上实验项；暂停菜单开着时当场更新。
    pub fn set_lab(&mut self, rows: Vec<crate::menu::LabRow>) {
        if let Screen::Menu(menu) = &mut self.screen {
            menu.lab = rows.clone();
        }
        self.lab = rows;
    }

    /// 换上局域网开放状态；暂停菜单开着时当场更新。`None` 表示这个世界不能开放。
    pub fn set_lan(&mut self, status: Option<crate::menu::LanStatus>) {
        if self.lan == status {
            return;
        }
        if let Screen::Menu(menu) = &mut self.screen {
            menu.set_lan(status.clone());
        }
        self.lan = status;
    }

    /// 替换服务端同步来的附近可用箱子合成库存总量。
    pub fn set_nearby_stock(&mut self, stock: std::collections::BTreeMap<mw_items::ItemId, u32>) {
        self.nearby_stock = stock;
    }

    /// 换上这一帧的准星信息卡；`None` 表示没有可显示的目标。
    pub fn set_look(&mut self, card: Option<crate::look_card::LookCard>) {
        self.look = card;
    }

    /// 当前帧 HUD 态下准星信息卡的逻辑像素矩形（供宿主登记 `Stage` 避让）。
    pub fn look_rect(&self) -> Option<crate::draw::Rect> {
        if !matches!(self.screen, Screen::Hud) {
            return None;
        }
        let card = self.look.as_ref().filter(|c| !c.lines.is_empty())?;
        Some(crate::look_card::card_rect(card, self.size))
    }

    pub fn new(size: (f32, f32), settings: Settings) -> Self {
        let bookmarks = mw_items::BookmarkStore::migrate_legacy_keys(&settings.bookmarks);
        Self {
            text_sel: Default::default(),
            screen: Screen::Hud,
            settings,
            size,
            creative: false,
            look: None,
            quests: None,
            audio_devices: Vec::new(),
            audio_notice: None,
            sound_catalog: Vec::new(),
            recent_sounds: Vec::new(),
            sound_mute_notice: None,
            sounds: Vec::new(),
            key_scene: Default::default(),
            wheel_scene: Default::default(),
            scope: UiScope::default(),
            left_ops: Vec::new(),
            dock: Default::default(),
            rail: Default::default(),
            bookmarks,
            hud_tracker: Default::default(),
            hud_avoid: Vec::new(),
            quest_tracker_external: false,
            dead: false,
            col_nav: Default::default(),
            overlay_hidden: false,
            flow: None,
            plan_panel: None,
            lab: Vec::new(),
            lan: None,
            touch: false,
            scale: 1.0,
            diet: None,
            nearby_stock: Default::default(),
            adv_tree: mw_quest::default_advancements(),
            adv_progress: mw_quest::AdvProgress::default(),
            adv_loaded: false,
            player_stats: mw_quest::PlayerStats::default(),
            pending_adv_toasts: Vec::new(),
        }
    }

    /// 窗口尺寸变化。尺寸为逻辑像素，即窗口像素除以界面缩放。暂停菜单就地重新布局，其他界面关闭，避免布局过期。
    pub fn resize(&mut self, size: (f32, f32)) {
        self.size = size;
        self.flow = None;
        self.plan_panel = None;
        match &mut self.screen {
            Screen::Menu(m) => m.set_size(size),
            // 宿主画的窗口自己排版；缩放窗口不能丢掉正在写的内容。
            Screen::External => {}
            screen => *screen = Screen::Hud,
        }
    }

    /// 是否需要释放鼠标给界面使用。
    pub fn wants_pointer(&self) -> bool {
        !matches!(self.screen, Screen::Hud)
    }

    /// 暂停菜单打开时游戏时间应暂停（单人）。
    pub fn pauses_game(&self) -> bool {
        // 开放给局域网时世界不能因为房主开菜单就停住。
        let shared = self.lan.as_ref().is_some_and(|l| l.is_open());
        matches!(self.screen, Screen::Menu(_)) && !shared
    }

    /// 直接关闭当前界面，回到只有快捷栏的状态。
    pub fn close(&mut self) {
        self.dock.window.close();
        self.rail.preset = None;
        self.col_nav.action_menu = None;
        self.flow = None;
        self.plan_panel = None;
        self.screen = Screen::Hud;
    }

    /// 创造模式下按 E 打开创造物品栏。
    pub fn set_creative(&mut self, on: bool) {
        self.creative = on;
    }

    /// `capacity` 是玩家背包的格数，机器窗口按它排主背包的行数。
    pub fn open_machine(&mut self, machine: &dyn MachineModel, capacity: usize) {
        self.dock.window.close();
        let mut screen = MachineScreen::new(self.size, machine, capacity);
        screen.set_reduced_motion(self.settings.accessibility.reduces_motion());
        screen.panel.clone_on_middle = self.creative;
        self.screen = Screen::Machine(Box::new(screen));
    }
}
