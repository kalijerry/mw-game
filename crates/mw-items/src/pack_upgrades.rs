//! 背包升级：六种可装可取的升级件，记在背部槽那件背包自己的附加数据里，跟着背包走。
//! 这里只有纯规则；单机和联机都由服务端调用。所有操作只在玩家自己的格子之间搬运，
//! 唯一改变物品总量的是满九压缩（按配方九换一）。

use crate::item::{ItemId, ItemRegistry, ItemStack};
use crate::player::PlayerInv;
use crate::tools_backpacks::{Pack, FILTER_MAX};
use crate::Expand;

mod codec;
mod effects;
mod slots;

pub use effects::{compaction_pairs, MAGNET_RADIUS};

/// 存放升级清单的附加数据键。
pub const DATA_KEY: &str = "pack.upgrades";

/// 六种升级，各对应一件物品，同种不叠加。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpgradeKind {
    /// 拾取筛选：名单决定哪些地面物品会自动入包。
    Pickup,
    /// 磁吸：扩大自动拾取的半径。
    Magnet,
    /// 自动喂食：饿了就从身上取一份食物吃掉。
    Feed,
    /// 快捷栏补货：手上这堆用完时从背包里换上同种的一堆。
    Refill,
    /// 一键存入：把身上与箱子里同种的物品存进打开的箱子。
    Deposit,
    /// 满九压缩：能原样拆回的九合一自动合成。
    Compact,
}

impl UpgradeKind {
    /// 全部升级，顺序即编码号。
    pub const ALL: [Self; 6] = [
        Self::Pickup,
        Self::Magnet,
        Self::Feed,
        Self::Refill,
        Self::Deposit,
        Self::Compact,
    ];

    /// 升级件的物品标识。
    pub fn key(self) -> &'static str {
        match self {
            Self::Pickup => "pack_up_pickup",
            Self::Magnet => "pack_up_magnet",
            Self::Feed => "pack_up_feed",
            Self::Refill => "pack_up_refill",
            Self::Deposit => "pack_up_deposit",
            Self::Compact => "pack_up_compact",
        }
    }

    /// 由物品标识反查。
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.key() == key)
    }
}

/// 一件装着的升级和它的设置。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Upgrade {
    /// 种类。
    pub kind: UpgradeKind,
    /// 是否启用。
    pub enabled: bool,
    /// 名单含义：假为“只限名单内”，真为“名单内除外”。空名单一律放行。
    pub except: bool,
    /// 名单，物品标识，至多 [`FILTER_MAX`] 项。
    pub filter: Vec<String>,
}

impl Upgrade {
    /// 刚装上的默认设置：启用、空名单。
    pub fn new(kind: UpgradeKind) -> Self {
        Self {
            kind,
            enabled: true,
            except: false,
            filter: Vec::new(),
        }
    }

    /// 名单是否放行这种物品。
    pub fn allows(&self, reg: &ItemRegistry, item: ItemId) -> bool {
        self.filter.is_empty() || self.filter.contains(&reg.get(item).key) != self.except
    }
}

/// 这件背包能装几件升级；不是背包为 0。
pub fn upgrade_slots(reg: &ItemRegistry, item: ItemId) -> usize {
    match reg.get(item).expand {
        Some(Expand::Pack { slots }) if slots >= Pack::Reinforced.slots() => 6,
        Some(Expand::Pack { slots }) if slots >= Pack::Leather.slots() => 4,
        Some(Expand::Pack { .. }) => 2,
        _ => 0,
    }
}

/// 一件背包上装着的升级，数据损坏时当作没有。
pub fn upgrades_of(reg: &ItemRegistry, stack: ItemStack) -> Vec<Upgrade> {
    reg.entry(stack, DATA_KEY)
        .and_then(|raw| codec::decode(&raw))
        .unwrap_or_default()
}

/// 返回记下这份清单的背包；空清单等于去掉数据。
pub fn with_upgrades(reg: &ItemRegistry, stack: ItemStack, list: &[Upgrade]) -> ItemStack {
    let raw = (!list.is_empty()).then(|| codec::encode(list));
    reg.with_entry(stack, DATA_KEY, raw)
}

impl PlayerInv {
    /// 背在身上的背包里装着的升级。
    pub fn pack_upgrades(&self, reg: &ItemRegistry) -> Vec<Upgrade> {
        self.back
            .get(0)
            .map_or_else(Vec::new, |s| upgrades_of(reg, s))
    }

    /// 某种升级装着且启用时返回它。
    pub fn upgrade(&self, reg: &ItemRegistry, kind: UpgradeKind) -> Option<Upgrade> {
        let list = self.pack_upgrades(reg);
        list.into_iter().find(|u| u.kind == kind && u.enabled)
    }
}
