//! 与渲染器无关的游戏界面。输入是 `UiEvent`，输出是 `DrawList` 和 `UiAction`。
//! 后端只需实现 `Painter`，界面不引用窗口、图形库或运行框架。
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

pub mod action;
pub mod advancements_screen;
pub mod anim;
mod bag_panel;
pub mod bio_hud;
pub mod bookmark_rail;
pub mod brewing_screen;
pub mod cabinet_screen;
mod card_stock;
pub mod cartography_screen;
mod casting_screen;
pub mod combat_hud;
pub(crate) mod console_frame;
pub(crate) mod console_picker;
pub mod craft_station_view;
pub mod creative_screen;
pub mod diet_panel;
mod disposal_screen;
pub mod draw;
pub mod drive_screen;
pub mod enchant_screen;
pub mod expedition;
pub mod fleet_screen;
pub mod flow_view;
pub mod form_screen;
pub mod frequency;
pub mod hud;
pub mod hud_tracker;
pub mod i18n;
pub mod input;
mod inventory_layout;
pub mod inventory_screen;
pub mod keybinds;
pub mod keys_page;
pub mod label_screen;
pub mod layout_3col;
pub mod list_screen;
pub mod loading_screen;
pub mod locator_bar;
pub mod look_card;
pub mod lookup_dock;
pub mod machine;
mod machine_ctx;
pub mod machine_recipe;
pub mod machine_spec;
mod machine_status;
pub mod machine_valve;
pub mod magic_hud;
pub mod mainline;
pub mod measure;
pub mod menu;
pub mod metal;
pub mod notice;
mod order_screen;
pub mod pack_ui;
pub mod pad_binds_page;
pub mod pad_nav;
mod pattern_screen;
pub mod perf_screen;
pub mod pixel;
mod press;
pub mod privacy;
mod provider_screen;
mod quest_entry;
mod quest_screen;
pub mod quick;
pub mod recipe_card;
pub mod recipe_planner;
pub mod recipe_view;
pub mod recipe_window;
pub mod route_screen;
mod scale;
pub mod scene_hint;
pub mod settings;
mod settings_page;
pub mod shader_packs;
pub mod site_diagram;
mod site_grid;
pub mod site_screen;
pub mod skin;
mod slot_click;
pub mod slot_ops;
pub mod slot_view;
pub mod slots;
pub mod social;
pub mod sound_mute_page;
pub mod stats_screen;
pub mod status_hud;
mod tank_screen;
mod text_select;
pub mod theme;
pub mod tips;
mod tips_build;
pub mod tips_card;
mod tips_enchant;
mod tips_storage;
pub mod title;
pub mod tokens;
pub mod ui;
mod ui_atlas_ops;
mod ui_audio;
mod ui_dock;
mod ui_draw;
mod ui_flow;
mod ui_hud;
mod ui_keys;
mod ui_lookup;
mod ui_lookup_win;
mod ui_open;
mod ui_overlay;
mod ui_pad_atlas;
mod ui_pad_draw;
mod ui_pad_menu;
mod ui_quick;
mod ui_scope;
mod ui_sounds;
pub mod vault_screen;
pub mod vehicle_hud;
pub mod victory_overlay;
pub mod widgets;

pub use action::UiAction;
pub use anim::{AlertPulse, AnimChannel, Tween};
/// 任务书的书、进度和命令类型，转出给宿主用。
pub use mw_quest as quests;
pub use quest_screen::QuestGoalView;
/// 砂床窗口。
pub mod casting {
    pub use crate::casting_screen::{
        flow_seconds, CastCell, CastingCmd, CastingScreen, CastingView, FLOW_SPEED,
    };
}
pub use cabinet_screen::{CabinetData, CabinetPart, CabinetScreen};
pub use cartography_screen::{CartographyCmd, CartographyScreen, CartographyView};
pub use diet_panel::{DietBuffsView, DietView};
pub use draw::{
    Corners, DrawCmd, DrawList, FontStyle, GradientDir, IconKind, Painter, Rect, Shadow,
};
pub use drive_screen::{DriveDisk, DriveScreen};
pub use enchant_screen::{
    AffixView, CatalystView, CleanseEntryView, EnchantCmd, EnchantScreen, EnchantTab, EnchantView,
    LineageShare, OfferCardView, ReforgeMode, ReforgePoolEntryView, ReforgePoolPreviewView,
    ReforgePreviewView, ResonanceView,
};
pub use fleet_screen::{
    BlueprintCard, BlueprintCategory, BlueprintPartItem, DockRow, FleetCmd, FleetRow, FleetScreen,
    FleetTab,
};
pub use form_screen::{FormChoice, FormField, FormValue};
pub use hud_tracker::HudTrackerConfig;
pub use input::{clamp_dt, Button, Key, Modifiers, UiEvent, MAX_TICK_DT};
pub use inventory_layout::tallest_panel;
pub use keybinds::accessibility::{Accessibility, HoldMode, LatchSlot, LatchState};
pub use keybinds::gamepad::{radial_deadzone, GridFocus, NavDir, PadBinds, PadButton};
pub use keybinds::pad_adapter::{InputPromptMode, PadAdapter, PadFrame, PadState};
pub use keybinds::{function_hint, hud_hint, key_label, Action, KeyBinds, LookupAction};
pub use keybinds::{ConsoleAction, ConsoleHit, CONSOLE_ACTIONS};
pub use keybinds::{VehicleAction, VehicleRole, VEHICLE_ACTIONS};
pub use keys_page::KeymapRequest;
pub use label_screen::{TagChoice, TagPalette};
pub use list_screen::{ListChoice, ListRow};
pub use look_card::LookCard;
pub use measure::{FallbackMeasure, TextMeasure};
pub use menu::LanStatus;
pub use notice::{NoticeLevel, NoticeQueue, DEFAULT_NOTICE_TTL};
pub use order_screen::{OrderLine, OrderPage, OrderScreen, PlanLine, MAX_ORDER};
pub use pack_ui::UiScope;
pub use pad_nav::{
    pad_ui_events, route_pad_frame, FocusColumn, PadActionMenu, PadQuickAction, PadRoute, StickNav,
};
pub use pattern_screen::{PatternCell, PatternCells, PatternScreen, PatternStatus};
pub use provider_screen::{CardGroup, CardRow, ProviderScreen};
pub use quest_screen::{QuestScreen, MAX_TRACKED};
pub use quick::QuickEntry;
pub use route_screen::RouteChoice;
pub use scale::{content_min, effective_scale};
pub use settings::Settings;
pub use site_screen::{SiteLayout, SiteScreen, SiteView};
pub use sound_mute_page::SoundCatalogItem;
pub use tank_screen::{TankRow, TankScreen};
pub use title::LanEntry;
pub use title::{
    ConnectMode, CrashBanner, CreateModeChoice, CreditsPage, DifficultyChoice, EditionChoice,
    FlatLayersSelection, GameruleGroup, GameruleKind, GameruleSelection, GameruleSpec,
    GameruleValue, LandscapeChoice, LandscapeSelection, PackSelection, Title, TitleAction,
    TrialGroup, WorldEntry, WorldHealthBadge, WorldOptionsSelection, WorldPresetChoice,
    WorldProfileKind, BIOME_SLUGS, GAMERULE_SPECS,
};
pub use tokens::{
    Breakpoint, ColorToken, Elevation, Radius, SemanticColor, ThemeTokens, TypeScale,
};
pub use ui::{Data, Screen, Ui};
pub use ui_audio::UiSound;
pub use ui_quick::interact_entry;
pub use vault_screen::{
    DispatchRow, DispatchTargetPreview, VaultDisks, VaultDispatchPreview, VaultOrderDispatch,
    VaultPreview, VaultQuery, VaultRow, VaultScreen, VaultSort, VaultTab,
};
pub use victory_overlay::{
    VictoryAction, VictoryOverlay, VictoryStat, VictorySummary, VictoryTrack,
};
pub use widgets::{draw_focus_ring, nav_grid};
