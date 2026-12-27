//! 农场管理器：和边框围出矩形农区，按格子编号顺序自动补种与收获。每个管理器一座独立站点。
//! 规则见 `docs/design/bio/breeding-genome.md` 第 6 节；作物生长沿用 `mw_crops::Plot`。
//!
//! 命令：`store 模块物品 件数`（从背包装模块）、`module remove`（拆下的模块进出货仓）、`zone 区号 名字`（作物或树苗）、
//! `supply 肥料份 水微份`、`take 物品名 数量`。每个模块管一个作物区，农区格子按编号平均分给各区。
//!
//! 暂定：管理器占农区一角，两条相邻边摆满边框，含管理器在内边长 5 至 15 格，内部格子才种东西；
//! 作物与树记在管理器账上，不改世界方块；最多 4 个模块；树 5 分钟成材，收 4 根原木和 1 棵同种树苗。
mod codec;
mod grow;

pub use grow::zone_choices;

use mw_crops::Plot;
use mw_runtime::sites::world_link::{Outbox, Stocked, WorldRequest, WorldRequests};
use mw_runtime::sites::{parse, Site, SiteViews, Sites};
use mw_runtime::{BuildError, Builder, Module};
use std::collections::BTreeMap;
use std::num::NonZeroU64;
mod site_farm_manager;

/// 站点系统与存档域标识。
pub const FARM_MANAGER_ID: &str = "base:farm_managers";
/// 农场管理器方块。
pub const MANAGER_BLOCK: &str = "base:farm_manager_t2";
/// 边框方块。
pub const FRAME_BLOCK: &str = "base:farm_frame";
/// 按坐标访问农场管理器。
pub type FarmManagerSnapshot = SiteViews<FarmManagerView>;

const MAX_MODULES: usize = 4;
const PROBE_MS: u64 = 10_000;
/// 沿一个方向最多看几格边框。
const REACH: i32 = 14;
const DIRS: [[i32; 2]; 4] = [[1, 0], [-1, 0], [0, 1], [0, -1]];

/// 一个模块管的作物区。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Zone {
    /// 是否林木模块。
    pub trees: bool,
    /// 种什么：作物名或树苗名；没选时这一区空着。
    pub choice: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Cell {
    Empty,
    Crop(Plot),
    /// 到期时刻（站点时钟）。
    Tree(u64),
}

/// 农场管理器的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FarmManagerView {
    /// 农区内部格数；边框不合要求时为 0。
    pub cells: usize,
    /// 已种下的格数。
    pub planted: usize,
    /// 各作物区。
    pub zones: Vec<Zone>,
    /// 肥料库存，1/4 份。
    pub fertilizer: u32,
    /// 水库存，微份。
    pub water_micro: u32,
    /// 输出格。
    pub outputs: BTreeMap<String, u64>,
    requests: Vec<WorldRequest>,
}

impl WorldRequests for FarmManagerView {
    fn world_requests(&self) -> Vec<WorldRequest> {
        self.requests.clone()
    }
}

impl Stocked for FarmManagerView {
    fn stock(&self) -> Vec<(String, u64)> {
        self.outputs
            .iter()
            .map(|(k, &n)| (k.strip_prefix("base:").unwrap_or(k).into(), n))
            .collect()
    }
    fn accepts(&self, item: &str) -> u64 {
        module_kind(item).map_or(0, |_| (MAX_MODULES - self.zones.len()) as u64)
    }
    // 装着的模块和没搬走的产物，拆掉管理器时一起掉出来。
    fn held(&self) -> Vec<(String, u64)> {
        let mut held = self.stock();
        held.extend(
            self.zones
                .iter()
                .map(|z| (module_item(z.trees).to_owned(), 1)),
        );
        held
    }
}

/// 两种分区模块的物品名：下标 0 管作物，1 管林木。
const MODULE_ITEMS: [&str; 2] = ["farm_module_crop_t2", "farm_module_tree_t2"];

fn module_item(trees: bool) -> &'static str {
    MODULE_ITEMS[usize::from(trees)]
}

fn module_kind(item: &str) -> Option<bool> {
    MODULE_ITEMS.iter().position(|m| *m == item).map(|i| i == 1)
}

/// 一座农场管理器站点。
#[derive(Clone)]
pub struct FarmManager {
    zones: Vec<Zone>,
    cells: Vec<Cell>,
    fertilizer: u32,
    water_micro: u32,
    outputs: BTreeMap<String, u64>,
    now: u64,
    probe: u64,
    out: Outbox,
}

fn offsets() -> Vec<[i32; 3]> {
    DIRS.into_iter()
        .flat_map(|[x, z]| (1..=REACH).map(move |i| [x * i, 0, z * i]))
        .collect()
}

/// 由四个方向的连续边框数得出内部格数。
fn interior(names: &[String]) -> usize {
    let runs: Vec<usize> = names
        .chunks(REACH as usize)
        .map(|c| c.iter().take_while(|n| *n == FRAME_BLOCK).count())
        .collect();
    let [east, west, south, north] = runs[..] else {
        return 0;
    };
    let (x, z) = (east.max(west) + 1, south.max(north) + 1);
    let ok = |side: usize| (5..=15).contains(&side);
    if ok(x) && ok(z) {
        (x - 2) * (z - 2)
    } else {
        0
    }
}

impl FarmManager {
    fn look(&mut self) {
        if self.out.pending().is_empty() {
            // 请求箱最多挂一条，一定排得进。
            let _ = self.out.read(offsets());
        }
    }
    /// 从背包装进 `n` 个模块。
    fn install(&mut self, item: &str, n: &str) -> Result<(), String> {
        let trees = module_kind(item).ok_or("农场管理器只收作物模块与林木模块")?;
        let n: usize = parse(n)?;
        if n == 0 || n > MAX_MODULES - self.zones.len() {
            return Err("模块已装满".into());
        }
        for _ in 0..n {
            self.zones.push(Zone {
                trees,
                choice: None,
            });
        }
        // 分区变了，原来种下的东西一并清掉。
        self.cells.fill(Cell::Empty);
        Ok(())
    }
    fn module(&mut self, args: &[&str]) -> Result<(), String> {
        let ["remove"] = args else {
            return Err("模块只能拆下；装模块要从背包放进来".into());
        };
        let zone = self.zones.pop().ok_or("没有模块可拆")?;
        let key = format!("base:{}", module_item(zone.trees));
        *self.outputs.entry(key).or_default() += 1;
        self.cells.fill(Cell::Empty);
        Ok(())
    }
    fn choose(&mut self, args: &[&str]) -> Result<(), String> {
        let [i, name] = args else {
            return Err("应给出区号与名字".into());
        };
        let i: usize = parse(i)?;
        let trees = self.zones.get(i).ok_or("没有这个作物区")?.trees;
        let known = if trees {
            grow::tree(name).is_some()
        } else {
            grow::crop(name).is_some()
        };
        if !known {
            return Err("这一区种不了这个".into());
        }
        self.zones[i].choice = Some((*name).into());
        let n = self.zones.len();
        let len = self.cells.len();
        for (c, cell) in self.cells.iter_mut().enumerate() {
            if c * n / len == i {
                *cell = Cell::Empty;
            }
        }
        Ok(())
    }
    fn take(&mut self, args: &[&str]) -> Result<(), String> {
        let [key, n] = args else {
            return Err("应给出物品名与数量".into());
        };
        let n: u64 = parse(n)?;
        let have = self.outputs.get_mut(*key).ok_or("输出格没有这个")?;
        if n == 0 || n > *have {
            return Err("取货数量错误".into());
        }
        *have -= n;
        if *have == 0 {
            self.outputs.remove(*key);
        }
        Ok(())
    }
}

/// 农场管理器模块，供站点宿主装入。
pub struct FarmManagerModule;
