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

impl Ui {
    pub fn open_recipes(&mut self, data: &Data) {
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

    /// 打开载具蓝图工坊与车队/停靠管理面板。
    pub fn open_fleet(
        &mut self,
        blueprints: Vec<crate::fleet_screen::BlueprintCard>,
        docks: Vec<crate::fleet_screen::DockRow>,
        fleet: Vec<crate::fleet_screen::FleetRow>,
        creative: bool,
    ) {
        self.dock.window.close();
        self.screen = Screen::Fleet(Box::new(crate::fleet_screen::FleetScreen::new(
            self.size, blueprints, docks, fleet, creative,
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

    /// 打开只读的储罐页：`rows` 自上而下，`total` 是合计一行。
    pub fn open_tank(&mut self, title: String, rows: Vec<TankRow>, total: String) {
        self.screen = Screen::Tank(Box::new(TankScreen::new(self.size, title, rows, total)));
    }

    /// 打开站点页：几行状态与一列按钮，按钮回报 `SitePress(序号)`。
    pub fn open_site(&mut self, title: String, rows: Vec<String>, buttons: Vec<String>) {
        let mut screen = crate::site_screen::SiteScreen::new(self.size, title, rows, buttons);
        // 刷新同一页时指针位置不能丢，否则不动鼠标就点不中。
        if let Screen::Site(old) = &self.screen {
            screen.keep_pointer(old);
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

    /// 站点页是否开着。
    pub fn site_open(&self) -> bool {
        matches!(self.screen, Screen::Site(_))
    }

    /// 打开库网终端页。`rows` 是按默认条件查出的条目。
    /// `capacity` 是玩家主背包的格数。
    pub fn open_vault(&mut self, rows: Vec<VaultRow>, capacity: usize) {
        self.screen = Screen::Vault(Box::new(VaultScreen::new(self.size, rows, capacity)));
    }

    /// 换上终端网络的盘占用。终端页没开着时什么也不做。
    pub fn set_vault_disks(&mut self, disks: VaultDisks) {
        if let Screen::Vault(s) = &mut self.screen {
            s.set_disks(disks);
        }
    }

    /// 换上重新查询后的条目。终端页没开着时什么也不做。
    pub fn set_vault_rows(&mut self, rows: Vec<VaultRow>) {
        if let Screen::Vault(s) = &mut self.screen {
            s.set_rows(rows);
        }
    }

    /// 换上合成区的成品预览。终端页没开着时什么也不做。
    pub fn set_vault_preview(&mut self, preview: Option<VaultPreview>) {
        if let Screen::Vault(s) = &mut self.screen {
            s.set_preview(preview);
        }
    }

    /// 打开下单窗口，停在选数量。
    pub fn open_order(&mut self, item: u32) {
        self.dock.window.close();
        self.screen = Screen::Order(Box::new(OrderScreen::new(self.size, item)));
    }

    /// 下单窗口开着时取它，换计划或订单列表。
    pub fn order_screen(&mut self) -> Option<&mut OrderScreen> {
        match &mut self.screen {
            Screen::Order(s) => Some(s),
            _ => None,
        }
    }

    /// 打开工艺卡编码终端。
    pub fn open_pattern(&mut self, items: &mw_items::ItemRegistry, status: PatternStatus) {
        self.dock.window.close();
        self.screen = Screen::Pattern(Box::new(PatternScreen::new(self.size, items, status)));
    }

    /// 换上成品预览、空白卡数量和提示。编码终端没开着时什么也不做。
    pub fn set_pattern_status(&mut self, status: PatternStatus) {
        if let Screen::Pattern(s) = &mut self.screen {
            s.set_status(status);
        }
    }

    /// 打开供料终端。
    pub fn open_providers(&mut self, groups: Vec<CardGroup>) {
        self.screen = Screen::Providers(Box::new(ProviderScreen::new(self.size, groups)));
    }

    /// 换上处理后的分组。供料终端没开着时什么也不做。
    pub fn set_card_groups(&mut self, groups: Vec<CardGroup>) {
        if let Screen::Providers(s) = &mut self.screen {
            s.set_groups(groups);
        }
    }

    /// 打开磁盘驱动器窗口。`disks` 按盘位顺序，空位为 `None`。
    /// 打开通用机柜窗口。
    pub fn open_cabinet(&mut self, data: CabinetData) {
        self.screen = Screen::Cabinet(Box::new(CabinetScreen::new(self.size, data)));
    }

    /// 机柜窗口开着时换上新内容。
    pub fn set_cabinet(&mut self, data: CabinetData) {
        if let Screen::Cabinet(s) = &mut self.screen {
            s.set(data);
        }
    }

    pub fn open_drive(&mut self, disks: Vec<Option<DriveDisk>>) {
        self.screen = Screen::Drive(Box::new(DriveScreen::new(self.size, disks)));
    }

    /// 换上处理后的盘位状态。驱动器窗口没开着时什么也不做。
    pub fn set_drive_disks(&mut self, disks: Vec<Option<DriveDisk>>) {
        if let Screen::Drive(s) = &mut self.screen {
            s.set_disks(disks);
        }
    }
}
