//! 配方表之外的“物品从哪来、还能怎么用”：挖掘掉落、世界生成、结构箱子、种植等。
//!
//! 只是一份只读资料，由持有掉落与生成数据的包装配，界面和检查只读。物品都用标识指代。

use std::collections::BTreeMap;

/// 获取方式的大类。顺序就是界面里的排列顺序。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Way {
    /// 挖掉或剪下某个方块。
    Mine,
    /// 世界里直接生成。
    World,
    /// 结构里的箱子。
    Structure,
    /// 生物掉落。
    Mob,
    /// 种植。
    Farm,
    /// 钓鱼、舀取、浇铸等手上操作。
    Interact,
    /// 整座工厂或站点的工序，不走配方表。
    Plant,
    /// 当燃料烧掉（只作为用途出现）。
    Fuel,
}

/// 世界里生成的东西长在哪。文字都是语言条目键。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Habitat {
    /// 哪个世界、哪一层。
    pub place: String,
    /// 出现的最低和最高高度；地表的东西没有。
    pub heights: Option<(i64, i64)>,
    /// 最多的那一段高度。
    pub peak: Option<(i64, i64)>,
    /// 生态；空的表示不限。
    pub biomes: Vec<String>,
    /// `biomes` 列的是“除了这些”。
    pub except: bool,
    /// 至少要用的工具（物品标识）。
    pub tool: Option<String>,
    /// 多常见：平均每个区块竖列里的块数，乘 1000；地表的东西没有。
    pub amount: Option<u32>,
}

/// 一处箱子开出某样东西的几率。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChestOdds {
    /// 哪一处箱子，语言条目键。
    pub place: String,
    /// 每个箱子里有它的万分率。
    pub permyriad: u16,
    /// 有的时候最少几个。
    pub min: u32,
    /// 有的时候最多几个。
    pub max: u32,
}

/// 一种来源。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    /// 大类。
    pub way: Way,
    /// 需要的物品：被挖的方块、手里的工具、种子。没有就是空的。
    pub needs: Vec<String>,
    /// 说明的语言条目键；界面查不到时原样显示。
    pub note: String,
    /// 世界生成的分布；别的来历没有。
    pub habitat: Option<Habitat>,
    /// 箱子来历逐处的几率；别的来历是空的。
    pub chests: Vec<ChestOdds>,
}

/// 一件物品的一种“其他用途”：经由 `source` 得到 `product`；烧掉之类没有产物。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Use<'a> {
    /// 得到的物品。
    pub product: Option<&'a str>,
    /// 经由哪种方式。
    pub source: &'a Source,
}

/// 全部来源，按产出的物品归类。
#[derive(Clone, Debug, Default)]
pub struct SourceBook {
    by_item: BTreeMap<String, Vec<Source>>,
    burns: BTreeMap<String, Source>,
}

impl SourceBook {
    /// 登记 `item` 的一种来源；完全相同的只记一次。
    pub fn add(&mut self, item: &str, way: Way, needs: &[&str], note: &str) {
        let source = Source {
            way,
            needs: needs.iter().map(|&s| s.to_owned()).collect(),
            note: note.to_owned(),
            habitat: None,
            chests: Vec::new(),
        };
        self.push(item, source);
    }

    /// 登记 `item` 在世界里的分布。
    pub fn add_habitat(&mut self, item: &str, note: &str, habitat: Habitat) {
        let source = Source {
            way: Way::World,
            needs: Vec::new(),
            note: note.to_owned(),
            habitat: Some(habitat),
            chests: Vec::new(),
        };
        self.push(item, source);
    }

    /// 登记 `item` 能从哪些箱子里开出来。
    pub fn add_chest(&mut self, item: &str, note: &str, chests: Vec<ChestOdds>) {
        let source = Source {
            way: Way::Structure,
            needs: Vec::new(),
            note: note.to_owned(),
            habitat: None,
            chests,
        };
        self.push(item, source);
    }

    fn push(&mut self, item: &str, source: Source) {
        let way = source.way;
        let list = self.by_item.entry(item.to_owned()).or_default();
        if !list.contains(&source) {
            let at = list.partition_point(|s| s.way <= way);
            list.insert(at, source);
        }
    }

    /// 登记 `item` 可以当燃料。
    pub fn add_fuel(&mut self, item: &str, note: &str) {
        let source = Source {
            way: Way::Fuel,
            needs: vec![item.to_owned()],
            note: note.to_owned(),
            habitat: None,
            chests: Vec::new(),
        };
        self.burns.insert(item.to_owned(), source);
    }

    /// `item` 的全部来源。
    pub fn of(&self, item: &str) -> &[Source] {
        self.by_item.get(item).map_or(&[], Vec::as_slice)
    }

    /// 配方表之外用到 `item` 的地方。
    pub fn uses(&self, item: &str) -> Vec<Use<'_>> {
        let made = self.by_item.iter().flat_map(|(product, list)| {
            list.iter()
                .filter(|s| s.needs.iter().any(|n| n == item))
                .map(move |source| Use {
                    product: Some(product.as_str()),
                    source,
                })
        });
        let burn = self.burns.get(item).map(|source| Use {
            product: None,
            source,
        });
        made.chain(burn).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_book_orders_dedups_and_reverses() {
        let mut b = SourceBook::default();
        b.add("cobble", Way::World, &[], "w");
        b.add("cobble", Way::Mine, &["stone"], "m");
        b.add("cobble", Way::Mine, &["stone"], "m");
        assert_eq!(b.of("cobble").len(), 2);
        assert_eq!(b.of("cobble")[0].way, Way::Mine);
        assert_eq!(b.uses("stone")[0].product, Some("cobble"));
        b.add_fuel("coal", "f");
        assert_eq!(b.uses("coal")[0].product, None);
        assert!(b.of("coal").is_empty());
    }
}
