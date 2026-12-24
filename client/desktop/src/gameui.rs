//! 物品界面的桌面外壳：持有界面状态，把 egui 输入喂给它，再把绘制命令画出来。
//!
//! 演示用的快捷栏和方块放置仍由原界面负责。游玩时这里只响应 Esc、E、U，
//! 打开界面后才接管鼠标和其余按键。

use crate::survival::{self, Mode};
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_play::PlayerHost;
use mw_ui::machine::MachineModel;
use mw_ui::{Data, DrawList, Screen, Settings, Ui, UiAction, UiEvent};
use mw_uipaint::{FlatIcons, GuiSkin, IconSource, PackIcons, PaintCache, Translator};
use std::sync::Arc;

pub struct GameUi {
    items: Arc<ItemRegistry>,
    recipes: Arc<RecipeRegistry>,
    pub ui: Ui,
    /// 模式与两套背包归宿主（见 `mw_play::PlayerHost`），界面只借用当前背包。
    host: PlayerHost,
    /// 只有在游玩面板里才响应输入。其他面板（订单台、帮助、原菜单）打开时为假。
    pub active: bool,
    /// 画快捷栏和准星。
    pub hud: bool,
    actions: Vec<UiAction>,
    sounds: Vec<mw_ui::UiSound>,
    extra_events: Vec<UiEvent>,
    translator: Translator,
    icons: Option<PackIcons>,
    /// 材质包界面皮肤（`gui.json` 与 `textures/gui/*.png`），以 `Arc` 共享给 HUD 浮层避免帧内借用冲突。
    skin: Option<Arc<GuiSkin>>,
    /// 绘制命令没变时沿用上一帧的图形；命令列表的内存也来回复用。
    painted: PaintCache,
    bridge: tick::UiBridge,
    held_fade: mw_ui::hud::HeldFade,
    list: DrawList,
    points: (f32, f32),
    scale: f32,
}

/// 窗口大小未知时先用的缩放；第一帧会按窗口重新算。
pub(crate) fn start_scale(setting: f32) -> f32 {
    if setting > 0.0 {
        setting
    } else {
        2.0
    }
}

impl GameUi {
    #[cfg(test)]
    pub fn new(settings: Settings) -> Result<Self, String> {
        let (items, recipes) = mw_play::default_items().map_err(|e| e.to_string())?;
        Ok(Self::with_catalog(
            settings,
            (Arc::new(items), Arc::new(recipes)),
        ))
    }

    pub fn with_catalog(
        settings: Settings,
        (items, recipes): (Arc<ItemRegistry>, Arc<RecipeRegistry>),
    ) -> Self {
        let start = start_scale(settings.gui_scale);
        let mut ui = Ui::new((0., 0.), settings.clone());
        ui.set_scale(start);
        ui.enable_recipes();
        ui.register_creative_tab(2, "ui.creative.tab.device", mw_items::Category::Device);
        #[cfg(feature = "factory")]
        ui.allow_all_stations();
        #[cfg(feature = "factory")]
        match mw_play::station_book() {
            Ok(book) => ui.set_station_book(mw_play::with_sources(book, &items, &recipes)),
            Err(e) => eprintln!("配方查询缺少机器资料：{e}"),
        }
        Self {
            host: PlayerHost::new(items.clone(), survival::creative_kit(&items)),
            items,
            recipes,
            translator: Translator::new(start_scale(settings.gui_scale)),
            scale: start_scale(settings.gui_scale),
            ui,
            active: true,
            hud: true,
            actions: Vec::new(),
            sounds: Vec::new(),
            extra_events: Vec::new(),
            icons: None,
            skin: None,
            painted: PaintCache::default(),
            bridge: tick::UiBridge::default(),
            held_fade: mw_ui::hud::HeldFade::default(),
            list: DrawList::default(),
            points: (0., 0.),
        }
    }

    /// 界面是否正在接管鼠标和键盘。
    pub fn open(&self) -> bool {
        self.active && self.ui.wants_pointer()
    }

    /// 界面缩放（窗口太矮时会比设置里的小）。
    /// 当前界面带搜索框或输入框：字母键作文字输入，窗口层要打开输入法。
    pub fn typing(&self) -> bool {
        if self.ui.preset_dialog_open() {
            return true;
        }
        match &self.ui.screen {
            Screen::Recipes(_) | Screen::Label(_) | Screen::External => true,
            Screen::Machine(m) => m.picker_typing() || self.ui.dock_typing(),
            Screen::List(l) => l.typing(),
            Screen::Form(f) => f.typing(),
            Screen::Vault(v) => v.is_search_focused() || self.ui.dock_typing(),
            Screen::Pattern(p) => p.is_search_focused() || self.ui.dock_typing(),
            Screen::Order(o) => o.typing(),
            Screen::Creative(c) => c.typing() || self.ui.dock_typing(),
            Screen::Route(r) => r.typing(),
            Screen::Menu(_) => self.ui.keys_typing(),
            Screen::Quick(q) => q.typing(),
            _ => self.ui.dock_typing(),
        }
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// 取走已加载的材质包界面皮肤（返回标题界面时移交复用）。
    pub fn take_skin(&mut self) -> Option<GuiSkin> {
        self.skin.take().and_then(Arc::into_inner)
    }

    pub fn paused(&self) -> bool {
        self.active && (self.ui.pauses_game() || crate::agent::actuate::is_think_paused())
    }

    /// 轮盘键松开：轮盘开着时执行指着的那一格。
    pub fn release_wheel(&mut self) {
        let got = self.ui.release_wheel();
        self.actions.extend(got);
    }

    /// 打开某个物品的配方页。
    pub fn open_recipes_for(&mut self, item: mw_items::ItemId, uses: bool) {
        let data = Data {
            items: &self.items,
            recipes: &self.recipes,
        };
        self.ui.open_recipes_for(&data, item, uses);
        self.actions.push(UiAction::Opened);
    }

    /// 取走本帧积累的、需要游戏处理的动作。
    pub fn take_actions(&mut self) -> Vec<UiAction> {
        std::mem::take(&mut self.actions)
    }

    /// 压入一批来自宿主 `egui` 面板的界面语义音效事件。
    pub fn push_sounds(&mut self, sounds: impl IntoIterator<Item = mw_ui::UiSound>) {
        self.sounds.extend(sounds);
    }

    /// 取走并清空本帧积累的界面语义音效事件（含 `mw-ui` 与宿主 `egui` 面板）。
    pub fn take_sounds(&mut self) -> Vec<mw_ui::UiSound> {
        let mut out = std::mem::take(&mut self.sounds);
        out.extend(self.ui.take_sounds());
        out
    }

    /// 注入来自非键盘鼠标设备（如手柄）的界面导航事件，在下一帧 `run_with` 中一并分发。
    pub fn push_events(&mut self, events: impl IntoIterator<Item = UiEvent>) {
        self.extra_events.extend(events);
    }

    /// 每帧调用一次：处理本帧输入，再画出当前界面。
    pub fn run(&mut self, ctx: &egui::Context) {
        self.run_with(ctx, None);
    }

    /// 同 [`run`](Self::run)，机器界面打开时用 `machine` 提供格子内容。
    pub fn run_with(&mut self, ctx: &egui::Context, machine: Option<&mut dyn MachineModel>) {
        let mut machine = machine;
        let rect = ctx.content_rect();
        let points = (rect.width(), rect.height());
        // 自动档取放得下的最大整数倍；手动值放不下时降档。
        let scale = mw_ui::effective_scale(self.ui.settings.gui_scale, points);
        let data = Data {
            items: &self.items,
            recipes: &self.recipes,
        };
        if !self.active {
            // 别的面板接管后，关掉还开着的界面。
            self.ui.close();
            return;
        }
        if points != self.points || scale != self.scale {
            (self.points, self.scale) = (points, scale);
            self.translator.set_scale(scale);
            self.ui.set_scale(scale);
            self.ui.resize((points.0 / scale, points.1 / scale));
        }
        let (events, time) = ctx.input(|i| (i.events.clone(), i.time));
        self.ui.set_creative(self.host.mode() == Mode::Creative);
        let typing = self.typing();
        self.translator.keys =
            mw_uipaint::KeyMap::from_binds(&self.ui.settings.keys, self.ui.recipes_enabled());
        let hud_only = !self.ui.wants_pointer();
        self.translator.window_open = !hud_only;
        let extra = std::mem::take(&mut self.extra_events);
        for ev in self
            .bridge
            .events(&mut self.translator, &events, time, typing, extra)
        {
            // 没有界面打开时，只认 Esc、E、U、F 与纯视觉 Tick，其余输入留给游戏。
            if hud_only && !tick::allowed_in_hud(&ev) {
                continue;
            }
            let got = match machine.as_mut() {
                Some(m) => self
                    .ui
                    .event(&ev, &data, self.host.inv_mut(), Some(&mut **m)),
                None => self.ui.event(&ev, &data, self.host.inv_mut(), None),
            };
            if got.contains(&UiAction::BookmarksChanged) {
                if let Err(e) = crate::storage::save_bookmarks(self.ui.bookmarks()) {
                    eprintln!("{e}");
                }
            }
            self.actions.extend(got);
        }
        if self.icons.is_none() {
            let mut icons = PackIcons::load(ctx, &crate::voxel_pack::stack_dirs(), &self.items);
            match crate::block_icons::BlockIcons::load() {
                // 画图用的整套方块贴图随图标来源留到退出世界（默认包约 6 MB，叠高清包约 28 MB）。
                Ok(blocks) => icons.fill(move |name| {
                    let icon = blocks.draw(&format!("base:{name}"))?;
                    Some((icon.width as usize, icon.px))
                }),
                Err(e) => eprintln!("方块图标：{e}"),
            }
            self.icons = Some(icons);
        }
        if self.skin.is_none() {
            self.skin = Some(Arc::new(crate::storage::gui_skin(ctx)));
        }
        self.bridge
            .sync(ctx, self.ui.settings.look(), self.skin.as_deref());
        let icons: &dyn IconSource = match &self.icons {
            Some(icons) => {
                for problem in icons.take_problems() {
                    eprintln!("材质包图标：{problem}");
                }
                icons
            }
            None => &FlatIcons,
        };
        self.sounds.extend(self.ui.take_sounds());
        self.list.clear();
        crate::agent::ui_tree::prepare_frame(ctx, &mut self.list);
        let shown = machine.as_deref();
        self.ui
            .draw_screen(&data, self.host.inv(), shown, &mut self.list);
        let dt = ctx.input(|i| i.unstable_dt).clamp(0.0, 0.25);
        if self.hud && matches!(self.ui.screen, Screen::Hud) {
            let size = (points.0 / scale, points.1 / scale);
            let survival = self.host.mode() != Mode::Creative;
            let inv = self.host.inv();
            let alpha = self.held_fade.step(
                inv.selected,
                inv.held().map(|s| s.item),
                dt,
                self.ui.settings.accessibility.reduced_motion,
            );
            self.ui
                .draw_hud_with_state(&data, inv, size, survival, None, alpha, &mut self.list);
        }
        crate::agent::set_ui_snapshot(&self.list, scale);
        crate::agent::ui_tree::record_draw_list(&self.list, scale);
        let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::new("mw-ui"));
        self.painted.paint_with_skin(
            &ctx.layer_painter(layer),
            &mut self.list,
            scale,
            egui::Vec2::ZERO,
            icons,
            self.skin.as_deref(),
        );
    }
}

mod cmds;
mod mode;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_window;
mod tick;
pub(crate) use tick::ACTIVE_GUI_SKIN_ID;
