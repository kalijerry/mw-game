//! 灶台站点：炊具装在灶台上，食材放进灶台的料仓，按菜单做菜，成菜进出货盘。
//!
//! 由工厂宿主按坐标托管，单机与服务端同一份。命令：`store 物品 件数`、`unload 物品 件数`、
//! `kind`／`back`（换一类菜）、`cook 菜`、`prep 半成品`、`strip`（卸下炊具）、`empty`（取回料仓）。
//! 物品名一律不带 `base:`。配方里的水暂不计。

use mw_diet::{menu::menu, Need, PROVIDES};
use mw_runtime::sites::world_link::Stocked;
use mw_runtime::sites::SiteViews;
use std::collections::{BTreeMap, BTreeSet};

/// 站点系统与存档域标识。
pub const KITCHEN_SITES_ID: &str = "base:kitchen_sites";
/// 灶台方块。
pub const STOVE_BLOCK: &str = "base:stove_hub";
/// 按坐标访问灶台站点。
pub type KitchenSnapshot = SiteViews<KitchenView>;

/// 料仓里每种食材最多放几件。
const PANTRY_CAP: u32 = 64;

/// 灶台上现切现磨的备料：成品、原料、用量、需要的工序。
pub const PREPS: &[(&str, &str, u32, &str)] = &[
    ("flour_wheat", "produce_wheat", 1, "切"),
    ("flour_rye", "produce_rye", 1, "切"),
    ("flour_rice", "produce_rice", 1, "切"),
    ("flour_maize", "produce_maize", 1, "切"),
    ("flour_barley", "produce_barley", 1, "切"),
    ("tofu", "produce_bean", 2, "榨"),
    ("cream", "milk", 1, "榨"),
    ("butter", "cream", 1, "切"),
    ("cheese", "milk", 2, "发酵"),
    ("vinegar", "berry", 2, "发酵"),
    ("dried_grape", "produce_grape", 1, "烤"),
    ("tea_dried", "produce_tea", 1, "烤"),
    ("cocoa_powder", "produce_cocoa", 1, "切"),
    ("chocolate", "cocoa_powder", 2, "煮"),
    ("salt", "sand", 4, "煮"),
    ("fish_raw", "raw_fish", 1, "切"),
    ("smoked_meat", "raw_meat", 1, "烤"),
    ("salted_meat", "raw_meat", 1, "发酵"),
    ("salted_fish", "raw_fish", 1, "发酵"),
    ("smoked_fish", "raw_fish", 1, "烤"),
    ("dried_berry", "berry", 2, "烤"),
    ("dried_mushroom", "produce_shroom", 2, "烤"),
];

/// 一样备料要扣的全部料：主料，腌货再加一份盐。
pub fn prep_inputs(made: &str, raw: &'static str, n: u32) -> Vec<(&'static str, u32)> {
    let salt = made.starts_with("salted_").then_some(("salt", 1));
    [(raw, n)].into_iter().chain(salt).collect()
}

fn bare(key: &str) -> &str {
    key.strip_prefix("base:").unwrap_or(key)
}

/// 能装上灶台的炊具（含后期扩展的蒸笼与冰盒）。
pub fn cookware() -> impl Iterator<Item = &'static str> {
    PROVIDES
        .iter()
        .chain(crate::EXTRA_COOKWARE.iter())
        .map(|p| bare(p.0))
        .filter(|k| k.starts_with("cookware_"))
}

/// 菜的分类：`dish_<类>_…` 中间那一段。
pub fn kind_of(dish: &str) -> &str {
    let rest = bare(dish).strip_prefix("dish_").unwrap_or(dish);
    rest.split_once('_').map_or(rest, |p| p.0)
}

/// 一道菜要用的食材（不带 `base:`）与件数。
pub fn parts(need: &Need) -> impl Iterator<Item = (&str, u32)> {
    need.items.iter().map(|(id, n)| (bare(id), *n))
}

fn is_ingredient(item: &str) -> bool {
    static SET: std::sync::OnceLock<BTreeSet<&'static str>> = std::sync::OnceLock::new();
    SET.get_or_init(|| {
        menu()
            .values()
            .flat_map(|(_, need)| parts(need).map(|p| p.0))
            .chain(
                PREPS
                    .iter()
                    .flat_map(|p| prep_inputs(p.0, p.1, p.2))
                    .map(|p| p.0),
            )
            .collect()
    })
    .contains(item)
}

/// 灶台的只读视图。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KitchenView {
    /// 装着的炊具。
    pub cookware: BTreeSet<String>,
    /// 料仓里的食材。
    pub pantry: BTreeMap<String, u32>,
    /// 做好还没进出货盘的东西。
    pub out: BTreeMap<String, u32>,
    /// 正在看的菜类序号。
    pub kind: u8,
}

impl KitchenView {
    fn can(&self, process: &str) -> bool {
        PROVIDES
            .iter()
            .chain(crate::EXTRA_COOKWARE.iter())
            .any(|(id, ps)| self.cookware.contains(bare(id)) && ps.contains(&process))
    }

    /// 现有炊具能做的菜类，顺序固定。
    pub fn kinds(&self) -> Vec<&'static str> {
        let set: BTreeSet<&'static str> = self.dishes_all().map(|d| kind_of(d.0)).collect();
        set.into_iter().collect()
    }

    fn dishes_all(&self) -> impl Iterator<Item = (&'static str, &'static Need)> + '_ {
        menu()
            .iter()
            .filter(|(_, (_, need))| need.processes.iter().all(|p| self.can(p)))
            .map(|(id, (_, need))| (bare(id), need))
    }

    /// 当前菜类里现有炊具做得出的菜。
    pub fn dishes(&self) -> Vec<(&'static str, &'static Need)> {
        let kinds = self.kinds();
        let Some(&kind) = kinds.get(usize::from(self.kind) % kinds.len().max(1)) else {
            return Vec::new();
        };
        self.dishes_all().filter(|d| kind_of(d.0) == kind).collect()
    }

    /// 料仓里的料够不够做这道菜。
    pub fn ready(&self, need: &Need) -> bool {
        parts(need).all(|(item, n)| self.pantry.get(item).is_some_and(|h| *h >= n))
    }

    /// 现有炊具能做的备料。
    pub fn preps(
        &self,
    ) -> impl Iterator<Item = &'static (&'static str, &'static str, u32, &'static str)> + '_ {
        PREPS.iter().filter(|p| self.can(p.3))
    }

    fn take(&mut self, wanted: &[(&str, u32)]) -> Result<(), String> {
        for &(item, n) in wanted {
            if self.pantry.get(item).copied().unwrap_or(0) < n {
                return Err(format!("料仓里 {item} 不够"));
            }
        }
        for &(item, n) in wanted {
            if let Some(have) = self.pantry.get_mut(item) {
                *have -= n;
            }
        }
        self.pantry.retain(|_, n| *n > 0);
        Ok(())
    }

    fn store(&mut self, item: &str, n: u32) -> Result<(), String> {
        if u64::from(n) > self.accepts(item) || n == 0 {
            return Err("灶台放不下这个".into());
        }
        if cookware().any(|c| c == item) {
            self.cookware.insert(item.into());
        } else {
            *self.pantry.entry(item.into()).or_default() += n;
        }
        Ok(())
    }

    pub(crate) fn apply(&mut self, op: &str, args: &[&str]) -> Result<(), String> {
        let number = |s: &str| s.parse::<u32>().map_err(|_| "件数不对".to_string());
        match (op, args) {
            ("store", [item, n]) => self.store(item, number(n)?),
            ("unload", [item, n]) => {
                let n = number(n)?;
                let have = self.out.get_mut(*item).filter(|h| **h >= n);
                *have.ok_or("没有这么多")? -= n;
                self.out.retain(|_, n| *n > 0);
                Ok(())
            }
            ("kind" | "back", []) => {
                let count = self.kinds().len().max(1);
                let step = if op == "kind" { 1 } else { count - 1 };
                self.kind = ((usize::from(self.kind) + step) % count) as u8;
                Ok(())
            }
            ("cook", [dish]) => {
                let (id, need) = self
                    .dishes_all()
                    .find(|d| d.0 == *dish)
                    .ok_or("炊具不够做这道菜")?;
                self.take(&parts(need).collect::<Vec<_>>())?;
                *self.out.entry(id.into()).or_default() += 1;
                Ok(())
            }
            ("prep", [want]) => {
                let &(made, raw, n, _) = self
                    .preps()
                    .find(|p| p.0 == *want)
                    .ok_or("炊具不够做这样备料")?;
                self.take(&prep_inputs(made, raw, n))?;
                // 熏晒腌做出来就是成品，进出货盘；别的备料留在料仓接着用。
                let shelf = if mw_diet::preserved_index(made).is_some() {
                    &mut self.out
                } else {
                    &mut self.pantry
                };
                *shelf.entry(made.into()).or_default() += 1;
                Ok(())
            }
            ("strip", []) => {
                for ware in std::mem::take(&mut self.cookware) {
                    *self.out.entry(ware).or_default() += 1;
                }
                self.kind = 0;
                Ok(())
            }
            ("empty", []) => {
                for (item, n) in std::mem::take(&mut self.pantry) {
                    *self.out.entry(item).or_default() += n;
                }
                Ok(())
            }
            _ => Err("灶台不认这个操作".into()),
        }
    }
}

fn counted(map: &BTreeMap<String, u32>) -> impl Iterator<Item = (String, u64)> + '_ {
    map.iter().map(|(k, n)| (k.clone(), u64::from(*n)))
}

impl Stocked for KitchenView {
    fn stock(&self) -> Vec<(String, u64)> {
        counted(&self.out).collect()
    }
    fn accepts(&self, item: &str) -> u64 {
        if cookware().any(|c| c == item) {
            return u64::from(!self.cookware.contains(item));
        }
        if !is_ingredient(item) {
            return 0;
        }
        u64::from(PANTRY_CAP.saturating_sub(self.pantry.get(item).copied().unwrap_or(0)))
    }
    fn held(&self) -> Vec<(String, u64)> {
        counted(&self.out)
            .chain(counted(&self.pantry))
            .chain(self.cookware.iter().map(|c| (c.clone(), 1)))
            .collect()
    }
}
