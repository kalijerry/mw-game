//! 终局设备站点（收集器、储能塔、解析炉）的装配与读写档。

use crate::domains::{
    load_domain, BULK_DRILL, CATALYST_FORGE, ENDGAME_SITE, PRESS_LINE, RESOLVER, RIGS, STAR_FORGE,
    VAULT_TOWER,
};
use crate::industry::Industry;
use crate::FactoryState;
use mw_mod_endgame_site::{
    CatalystIds, CatalystSite, DrillSite, EndgameView, Node, ResolverIds, ResolverSite,
    StarForgeIds, StarForgeSite, Vein,
};
use mw_save::StateStore;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, Registry};
use mw_worldgen::ores::ScatteredDeposits;
use mw_worldgen::palette::{Palette, ORE_NAMES};
use std::collections::BTreeMap;

/// 解析出宿主编号，把解析炉客户端装进工厂。
pub(crate) fn install_resolvers(industry: &mut Industry, registry: &Registry) -> ResolverSite {
    let ids = ResolverIds::resolve(
        |k| industry.items().id(k).map(|i| i.0),
        |k| industry.shop.fluid_id(k),
    );
    ResolverSite::install(&mut industry.shop.factory, registry, ids)
}

/// 解析出宿主编号，把催化熔炉客户端装进工厂。
pub(crate) fn install_catalyst_forges(
    industry: &mut Industry,
    registry: &Registry,
) -> CatalystSite {
    let ids = CatalystIds::resolve(
        |k| industry.items().id(k).map(|i| i.0),
        |k| industry.shop.fluid_id(k),
    );
    CatalystSite::install(&mut industry.shop.factory, registry, ids)
}

/// 与 `ORE_NAMES` 同序的矿石掉落物品名。
const ORE_ITEMS: [&str; 8] = [
    "iron_ore",
    "copper_ore",
    "coal",
    "tin_ore",
    "zinc_ore",
    "nickel_ore",
    "ore_sulfur",
    "quartz",
];

/// 扩展本土与外域矿石方块短名（物品键与方块短名相同）。
const EXTENDED_ORE_ITEMS: [&str; 9] = [
    "ore_gold",
    "ore_lead",
    "ore_silver",
    "ore_bauxite",
    "ore_chromium",
    "ore_uranium",
    "ore_titanium",
    "ore_tungsten",
    "ore_iridium",
];

/// 外域矿根成分（对齐 `mw-oredist` 的 `near`/`far`/`deep` 矿表）；主矿在宿主的物品表里不存在时跳过该矿根。
/// 例外：`ore_root_7` 的钻机产物比矿表多一味金（替掉镍）。钻机从矿根深处带出金，地面矿脉里没有。
/// `far.json` 的 `far_uranium` 与 `far_tungsten` 共用 `ore_root_8`，由 [`install_drills`] 按相邻矿块区分。
const FAR_URANIUM_VEIN: &[(&str, u32)] =
    &[("ore_uranium", 7), ("ore_nickel", 2), ("ore_sulfur", 1)];
const OUTER_ROOT_VEINS: [(&str, &[(&str, u32)]); 6] = [
    (
        "base:ore_root_5",
        &[("ore_titanium", 7), ("ore_nickel", 2), ("ore_quartz", 1)],
    ),
    (
        "base:ore_root_6",
        &[("ore_iron", 7), ("ore_copper", 2), ("ore_quartz", 1)],
    ),
    (
        "base:ore_root_7",
        &[("ore_copper", 7), ("ore_iron", 2), ("ore_gold", 1)],
    ),
    (
        "base:ore_root_8",
        &[("ore_tungsten", 7), ("ore_tin", 2), ("ore_quartz", 1)],
    ),
    (
        "base:ore_root_9",
        &[("ore_iron", 7), ("ore_nickel", 2), ("ore_sulfur", 1)],
    ),
    (
        "base:ore_root_10",
        &[("ore_iridium", 7), ("ore_silver", 2), ("ore_quartz", 1)],
    ),
];

/// 矿石方块名（带或不带 `base:`）对应的掉落物品键。
fn ore_item_key(name: &str) -> Option<&'static str> {
    let short = name.strip_prefix("base:").unwrap_or(name);
    if let Some(ore) = short.strip_prefix("ore_") {
        if let Some(at) = ORE_NAMES.iter().position(|&n| n == ore) {
            return Some(ORE_ITEMS[at]);
        }
    }
    EXTENDED_ORE_ITEMS.into_iter().find(|&b| b == short)
}

/// 把外域矿根 `ore_root_5..=10` 的成分追加进 `out`，缺主矿物品键时不登记。
fn extend_outer_veins(industry: &Industry, registry: &Registry, out: &mut BTreeMap<BlockId, Vein>) {
    let item_id = |block: &str| {
        let key = ore_item_key(block)?;
        industry.items().id(key).map(|i| i.0)
    };
    for (root, parts) in OUTER_ROOT_VEINS {
        let (Some(root_id), Some(&(main, _))) = (registry.lookup(root), parts.first()) else {
            continue;
        };
        if item_id(main).is_none() {
            continue;
        }
        let vein: Vein = parts
            .iter()
            .filter_map(|&(b, w)| Some((item_id(b)?, w)))
            .collect();
        out.entry(root_id).or_insert(vein);
    }
}

/// 宿主方块表里各矿根的成分：本土矿根来自默认矿床表，外域矿根来自 `OUTER_ROOT_VEINS`。
fn veins(industry: &Industry, registry: &Registry) -> BTreeMap<BlockId, Vein> {
    let mut probe = Registry::new();
    let Ok(palette) = Palette::register(&mut probe) else {
        return BTreeMap::new();
    };
    let here = |id: BlockId| registry.lookup(&probe.def(id)?.name);
    let item = |ore: BlockId| {
        let name = &probe.def(ore)?.name;
        let key = ore_item_key(name)?;
        industry.items().id(key).map(|i| i.0)
    };
    let mut out: BTreeMap<BlockId, Vein> = ScatteredDeposits::native_default(&palette)
        .kinds
        .iter()
        .filter_map(|k| {
            let parts = std::iter::once(k.main)
                .chain(k.companions.iter().copied())
                .chain(k.trace);
            let vein: Vein = parts.filter_map(|(b, w)| Some((item(b)?, w))).collect();
            Some((here(k.root)?, vein))
        })
        .collect();
    extend_outer_veins(industry, registry, &mut out);
    out
}

/// 把批量钻机客户端装进工厂。
pub(crate) fn install_drills(industry: &mut Industry, registry: &Registry) -> DrillSite {
    let veins = veins(industry, registry);
    let item_id = |b: &str| ore_item_key(b).and_then(|k| industry.items().id(k).map(|i| i.0));
    let u_vein: Vein = item_id("ore_uranium").map_or_else(Vec::new, |_| {
        FAR_URANIUM_VEIN
            .iter()
            .filter_map(|&(b, w)| Some((item_id(b)?, w)))
            .collect()
    });
    let (root8, u_blk, w_blk) = (
        registry.lookup("base:ore_root_8"),
        registry.lookup("base:ore_uranium"),
        registry.lookup("base:ore_tungsten"),
    );
    let site = DrillSite::install(&mut industry.shop.factory, registry, veins);
    let (Some(r8), Some(ub), false) = (root8, u_blk, u_vein.is_empty()) else {
        return site;
    };
    site.with_vein_picker(move |world, root, below| {
        let (mut u, mut w) = (0usize, 0usize);
        for d in [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1], [0, -1, 0]] {
            let b = world.block(root.offset(d));
            u += usize::from(b == Some(ub));
            w += usize::from(w_blk.is_some() && b == w_blk);
        }
        (below == r8 && u > w).then(|| u_vein.clone())
    })
}

/// 解析出宿主编号，把恒星熔炉客户端装进工厂。
pub(crate) fn install_star_forges(industry: &mut Industry, registry: &Registry) -> StarForgeSite {
    let ids = StarForgeIds::resolve(
        |k| industry.items().id(k).map(|i| i.0),
        |k| industry.shop.fluid_id(k),
    );
    StarForgeSite::install(&mut industry.shop.factory, registry, ids)
}

impl FactoryState {
    /// `p` 处成形的储能塔或解析炉的读数。
    pub fn endgame_view(&self, p: BlockPos) -> Option<EndgameView> {
        let f = &self.industry.shop.factory;
        self.vault_towers
            .reading(f, p)
            .map(EndgameView::Tower)
            .or_else(|| self.resolvers.reading(f, p).map(EndgameView::Resolver))
            .or_else(|| self.catalyst_forges.reading(p).map(EndgameView::Catalyst))
            .or_else(|| self.warp_gates.reading(p).map(EndgameView::WarpGate))
    }

    /// 没有配方的机器为什么闲着：熔炉的口（29）由控制器取放料，其余是还没放料（1）。
    pub(crate) fn bare_reason(&self, pos: BlockPos) -> u8 {
        if self.catalyst_forges.is_hatch(pos) {
            29
        } else {
            1
        }
    }

    /// 读回终局设备的各个域；读不出的跳过并打日志。
    pub(crate) fn load_endgame(&mut self, store: &mut dyn StateStore) {
        load_domain(store, ENDGAME_SITE, "终局设备状态", |b| {
            self.endgame.load(b)
        });
        load_domain(store, VAULT_TOWER, "储能塔状态", |b| {
            self.vault_towers.load(b)
        });
        load_domain(store, RESOLVER, "解析炉状态", |b| {
            self.resolvers.load(b)
        });
        load_domain(store, CATALYST_FORGE, "催化熔炉状态", |b| {
            self.catalyst_forges.load(b)
        });
        load_domain(store, BULK_DRILL, "批量钻机状态", |b| {
            self.drills.load(b)
        });
        load_domain(store, PRESS_LINE, "压板线状态", |b| {
            self.press_lines.load(b)
        });
        self.press_lines.relink(&mut self.industry.shop.factory);
        load_domain(store, RIGS, "组件机器状态", |b| {
            self.rigs.load(&mut self.industry.shop.factory, b)
        });
        load_domain(store, STAR_FORGE, "恒星熔炉状态", |b| {
            self.star_forges.load(b)
        });
        self.load_warp_gate(store);
    }

    /// 写出终局设备的各个域，失败的记进 `failed`。
    pub(crate) fn save_endgame(&self, store: &mut dyn StateStore, failed: &mut Vec<String>) {
        let factory = &self.industry.shop.factory;
        for (domain, bytes) in [
            (ENDGAME_SITE, self.endgame.save(factory)),
            (VAULT_TOWER, self.vault_towers.save(factory)),
            (RESOLVER, self.resolvers.save()),
            (CATALYST_FORGE, self.catalyst_forges.save()),
            (BULK_DRILL, self.drills.save(factory)),
            (STAR_FORGE, self.star_forges.save()),
            (PRESS_LINE, self.press_lines.save()),
            (RIGS, self.rigs.save()),
        ] {
            if let Err(e) = store.write_state(domain, &bytes) {
                failed.push(format!("{domain}：{e}"));
            }
        }
        self.save_warp_gate(store, failed);
    }
}
/// 终局页面按钮键的前缀；后面接节点键。
const NODE: &str = "catalyst_node_";

fn node(key: &str) -> Option<Node> {
    let (_, name) = key.strip_prefix(NODE)?.split_once(':')?;
    Node::ALL.into_iter().find(|n| n.key() == name)
}

impl FactoryState {
    /// 终局设备页面上的按钮；不是这类按钮或那里按不了时返回假。
    pub fn press_endgame(&mut self, p: BlockPos, key: &str) -> bool {
        node(key).is_some_and(|n| self.catalyst_forges.toggle_node(p, n))
    }

    /// 那里有没有这个按钮：终局设备或站点。
    pub(crate) fn site_pressable(&self, p: BlockPos, key: &str) -> bool {
        if let Some(n) = node(key) {
            return self
                .catalyst_forges
                .reading(p)
                .is_some_and(|r| r.can_toggle(n));
        }
        self.sites.as_ref().is_some_and(|s| s.pressable(p, key))
    }

    /// 按下 `p` 处页面上的按钮。窗口和进程内布景都走这里。
    pub fn press_site(&mut self, p: BlockPos, key: &str) -> Result<(), String> {
        if self.press_endgame(p, key) {
            return Ok(());
        }
        let sites = self.sites.as_mut().ok_or("工厂线没有装配站点")?;
        sites.press(p, key)
    }
}
