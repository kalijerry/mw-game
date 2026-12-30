//! 打开标签页、名单页、储罐页和库网终端页。

use crate::cabinet_screen::{CabinetData, CabinetScreen};
use crate::drive_screen::{DriveDisk, DriveScreen};
use crate::label_screen::{LabelScreen, TagChoice, TagPalette};
use crate::list_screen::{ListRow, ListScreen};
use crate::order_screen::OrderScreen;
use crate::pattern_screen::{PatternScreen, PatternStatus};
use crate::provider_screen::{CardGroup, ProviderScreen};
use crate::recipe_view::RecipeScreen;
use crate::route_screen::RouteScreen;
use crate::tank_screen::{TankRow, TankScreen};
use crate::ui::{Data, Screen, Ui};
use crate::vault_screen::{VaultDisks, VaultPreview, VaultRow, VaultScreen};
mod open_vault;

impl Ui {
    pub fn open_recipes(&mut self, data: &Data) {
        if let Some(q) = &mut self.quests {
            q.returning = false;
        }
        let mut screen = RecipeScreen::new(self.size, data.items);
        screen.book = self.dock.book.clone();
        self.screen = Screen::Recipes(Box::new(screen));
    }

    /// 打开普通背包；`workbench` 为真时合成格是 3×3。
    pub fn open_inventory(&mut self, workbench: bool) {
        self.dock.window.close();
        let mut inv =
            crate::inventory_screen::InventoryScreen::new(self.size, if workbench { 3 } else { 2 });
        inv.set_show_diet(!workbench && !self.creative);
        inv.set_diet(self.diet);
        inv.panel.clone_on_middle = self.creative;
        self.screen = Screen::Inventory(Box::new(inv));
    }

    /// 同步最新饮食营养平衡快照；若当前正打开生存背包则立即刷新。
    pub fn set_diet(&mut self, diet: Option<crate::diet_panel::DietView>) {
        self.diet = diet;
        if let Screen::Inventory(inv) = &mut self.screen {
            inv.set_diet(diet);
        }
    }

    /// 打开铭刻附魔三页签界面。
    pub fn open_enchant(&mut self, view: crate::enchant_screen::EnchantView) {
        self.dock.window.close();
        self.screen = Screen::Enchant(Box::new(crate::enchant_screen::EnchantScreen::new(
            self.size, view,
        )));
    }

    /// 刷新已打开的铭刻附魔三页签界面视图。
    pub fn set_enchant_view(&mut self, view: crate::enchant_screen::EnchantView) {
        if let Screen::Enchant(page) = &mut self.screen {
            page.set_view(view);
        }
    }

    /// 铭刻附魔界面是否处于打开状态。
    pub fn enchant_open(&self) -> bool {
        matches!(self.screen, Screen::Enchant(_))
    }

    pub fn open_creative(&mut self, reg: &mw_items::ItemRegistry) {
        self.dock.window.close();
        self.screen =
            Screen::Creative(Box::new(crate::creative_screen::CreativeScreen::with_tabs(
                self.size,
                reg,
                &self.scope.creative_tabs,
            )));
    }

    /// 让位给宿主画的窗口，见 [`Screen::External`]。
    pub fn open_external(&mut self) {
        self.dock.window.close();
        self.screen = Screen::External;
    }

    /// 打开管线标签页。`choice` 是这个标签现有的设置，`palette` 由材质包给出。
    pub fn open_label(&mut self, choice: TagChoice, palette: TagPalette, name_max: usize) {
        self.screen = Screen::Label(Box::new(LabelScreen::new(
            self.size, choice, palette, name_max,
        )));
    }

    /// 打开物品名单页：`rows` 是各行现有名单，`candidates` 是可加的物品，`cap` 是一行的上限。
    pub fn open_list(
        &mut self,
        title: String,
        rows: Vec<ListRow>,
        candidates: Vec<(mw_items::ItemId, String)>,
        cap: usize,
    ) {
        self.screen = Screen::List(Box::new(ListScreen::new(
            self.size, title, rows, candidates, cap,
        )));
    }

    /// 让刚打开的名单页可以改用代码写规则。
    pub fn allow_list_code(&mut self) {
        if let Screen::List(list) = &mut self.screen {
            list.allow_code();
        }
    }

    /// 打开设置表单页。
    pub fn open_form(
        &mut self,
        title: String,
        fields: Vec<crate::form_screen::FormField>,
        candidates: Vec<mw_items::ItemId>,
        removable: bool,
    ) {
        self.screen = Screen::Form(Box::new(crate::form_screen::FormScreen::new(
            self.size, title, fields, candidates, removable,
        )));
    }

    /// 打开调度节点页：`config` 是节点现有的设置行，`slots` 是不含扩位件的模块位数。
    pub fn open_route(
        &mut self,
        title: String,
        config: &[String],
        slots: usize,
        candidates: Vec<(mw_items::ItemId, String)>,
    ) {
        self.screen = Screen::Route(Box::new(RouteScreen::new(
            self.size, title, config, slots, candidates,
        )));
    }

    /// 打开弃置确认页，传入已本地化的手持物品描述和当前可取回的堆数。
    pub fn open_disposal(&mut self, held: Option<String>, stacks: u8) {
        self.screen = Screen::Disposal(Box::new(crate::disposal_screen::Screen::new(
            self.size, held, stacks,
        )));
    }

    /// 显示净弃液量和取回所需的空桶数量。
    pub fn open_sink(&mut self, held: Option<String>, buckets: u8, lost: [u64; 2]) {
        self.screen = Screen::Disposal(Box::new(crate::disposal_screen::Screen::sink(
            self.size, held, buckets, lost,
        )));
    }

    /// 打开砂床窗口。
    pub fn open_casting(&mut self, view: crate::casting_screen::CastingView) {
        let page = crate::casting_screen::CastingScreen::new(self.size, view);
        self.screen = Screen::Casting(Box::new(page));
    }

    /// 给开着的砂床窗口换上新内容；`seconds` 是开炉后过了几秒。
    pub fn show_casting(&mut self, view: crate::casting_screen::CastingView, seconds: f32) {
        if let Screen::Casting(page) = &mut self.screen {
            page.show(view, seconds);
        }
    }

    /// 砂床窗口是否开着。
    pub fn casting_open(&self) -> bool {
        matches!(self.screen, Screen::Casting(_))
    }

    /// 打开制图台专用窗口。
    pub fn open_cartography(&mut self, view: crate::cartography_screen::CartographyView) {
        self.dock.window.close();
        let page = crate::cartography_screen::CartographyScreen::new(self.size, view);
        self.screen = Screen::Cartography(Box::new(page));
    }

    /// 刷新已打开的制图台视图。
    pub fn set_cartography_view(&mut self, view: crate::cartography_screen::CartographyView) {
        if let Screen::Cartography(page) = &mut self.screen {
            page.set_view(view);
        }
    }

    /// 制图台窗口是否处于打开状态。
    pub fn cartography_open(&self) -> bool {
        matches!(self.screen, Screen::Cartography(_))
    }

    /// 打开只读的储罐页：`rows` 自上而下，`total` 是合计一行。
    pub fn open_tank(&mut self, title: String, rows: Vec<TankRow>, total: String) {
        let mut screen = TankScreen::new(self.size, title, rows, total);
        if let Screen::Tank(old) = &mut self.screen {
            screen.keep_bag(old);
        }
        self.screen = Screen::Tank(Box::new(screen));
    }

    /// 在开着的储罐页下方放背包和快捷栏。
    pub fn set_tank_bag(&mut self, capacity: usize) {
        if let Screen::Tank(page) = &mut self.screen {
            page.set_bag(capacity);
        }
    }

    /// 打开站点页：几行状态与一列按钮，按钮回报 `SitePress(序号)`。
    pub fn open_site(&mut self, title: String, rows: Vec<String>, buttons: Vec<String>) {
        let mut screen = crate::site_screen::SiteScreen::new(self.size, title, rows, buttons);
        // 刷新同一页时指针位置不能丢，否则不动鼠标就点不中。
        if let Screen::Site(old) = &mut self.screen {
            screen.keep_pointer(old);
            screen.keep_bag(old);
        }
        self.screen = Screen::Site(Box::new(screen));
    }

    /// 把开着的站点页开头 `cells` 个按钮排成盘面。
    pub fn set_site_grid(&mut self, cells: usize) {
        if let Screen::Site(page) = &mut self.screen {
            page.set_grid(cells);
        }
    }

    /// 给开着的站点页逐行标状态性质。
    pub fn mark_site_rows(&mut self, tones: Vec<crate::machine::Tone>) {
        if let Screen::Site(page) = &mut self.screen {
            page.set_tones(tones);
        }
    }

    /// 给开着的站点页加分层图。
    pub fn show_site_layers(&mut self, layers: Vec<crate::site_diagram::Layer>) {
        if let Screen::Site(page) = &mut self.screen {
            page.set_layers(layers);
        }
    }

    /// 为开着的站点页设置专题布局视图（能源核电/蓝图/农牧/谐质研究/交易/通用）。
    pub fn set_site_view(&mut self, view: crate::site_screen::SiteView) {
        if let Screen::Site(page) = &mut self.screen {
            page.set_view(view);
        }
    }

    /// 在开着的站点页下方放背包和快捷栏。`puts` 是能放进设备的物品与对应按钮序号。
    pub fn set_site_bag(&mut self, capacity: usize, puts: Vec<(mw_items::ItemId, usize)>) {
        if let Screen::Site(page) = &mut self.screen {
            page.set_bag(capacity, puts);
        }
    }

    /// 站点页背包格的屏幕矩形，`index` 0 起是快捷栏。
    pub fn site_bag_rect(&self, index: usize) -> Option<crate::draw::Rect> {
        match &self.screen {
            Screen::Site(page) => page.bag_rect(index),
            _ => None,
        }
    }

    /// 站点页是否开着。
    pub fn site_open(&self) -> bool {
        matches!(self.screen, Screen::Site(_))
    }
}
