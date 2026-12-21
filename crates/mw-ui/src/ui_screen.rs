//! 当前显示的屏，[`crate::Ui`] 持有其中一个。
use crate::creative_screen::CreativeScreen;
use crate::inventory_screen::InventoryScreen;
use crate::label_screen::LabelScreen;
use crate::list_screen::ListScreen;
use crate::machine::MachineScreen;
use crate::menu::Menu;
use crate::recipe_view::RecipeScreen;
use crate::route_screen::RouteScreen;
use crate::vault_screen::VaultScreen;
use crate::{drive_screen::DriveScreen, site_screen::SiteScreen, tank_screen::TankScreen};

pub enum Screen {
    /// 只有快捷栏和准星，鼠标由游戏接管。
    Hud,
    Inventory(Box<InventoryScreen>),
    /// 创造模式的物品栏：分类标签页，“背包”标签里是普通背包。
    Creative(Box<CreativeScreen>),
    Machine(Box<MachineScreen>),
    Recipes(Box<RecipeScreen>),
    Label(Box<LabelScreen>),
    List(Box<ListScreen>),
    Route(Box<RouteScreen>),
    Frequency(Box<crate::frequency::FrequencyScreen>),
    Tank(Box<TankScreen>),
    Site(Box<SiteScreen>),
    Disposal(Box<crate::disposal_screen::Screen>),
    Vault(Box<VaultScreen>),
    Drive(Box<DriveScreen>),
    Menu(Box<Menu>),
}
