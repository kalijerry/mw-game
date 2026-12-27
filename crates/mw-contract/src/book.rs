//! 合同清单：分项、规格、分期和工地要求。

use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

/// 合同的大小。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// 小单：周转快，给原料，想做几次做几次。
    Small,
    /// 大单：在办事处交齐，一张只签一次。
    Large,
    /// 区域建设项目：分期运到工地，每期长出一段实物。
    Project,
}

/// 一种做法：要交的全部货。
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    /// 分项内唯一的名字。
    pub id: String,
    /// 物品键到件数。
    pub items: BTreeMap<String, u64>,
}

/// 一个分项，归一类工厂。
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lot {
    /// 合同内唯一的名字。
    pub id: String,
    /// 可选的做法，至少一种。
    pub specs: Vec<Spec>,
    /// 向别的区域换购要交的货；一张合同最多换购一个分项。
    #[serde(default)]
    pub swap: BTreeMap<String, u64>,
}

/// 工地上长出的一块长方体，相对工地台：x 向右，y 向上，z 向台子背后。
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Brick {
    /// 一角。
    pub from: [i32; 3],
    /// 对角（含）。
    pub to: [i32; 3],
    /// 方块名，带命名空间。
    pub block: String,
}

/// 一期。
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Phase {
    /// 分项。
    pub lots: Vec<Lot>,
    /// 运到工地的成套箱数；就地交货的合同是 0。
    #[serde(default)]
    pub crates: u64,
    /// 这一期在工地长出什么。
    #[serde(default)]
    pub build: Vec<Brick>,
    /// 验收后结的款。
    pub reward: BTreeMap<String, u64>,
}

/// 工地要求。
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SiteRule {
    /// 工地台离办事处的水平距离至少这么多格。
    pub distance: u32,
    /// 工地台旁边要有水。
    #[serde(default)]
    pub water: bool,
    /// 工地台至少要在这个高度（高原选址）。
    #[serde(default)]
    pub altitude: Option<i64>,
    /// 成套件太大：办事处要有运出通道才能封箱。
    #[serde(default)]
    pub oversize: bool,
    /// 成套箱的物品键。
    pub crate_item: String,
}

/// 一张合同。
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contract {
    /// 清单里唯一的名字。
    pub id: String,
    /// 大小。
    pub kind: Kind,
    /// 时代工程：末期给下一时代的工艺图纸，必须是区域项目，任何分项都不能换购。
    #[serde(default)]
    pub era: bool,
    /// 要先办完哪几张（区域权限）。
    #[serde(default)]
    pub requires: Vec<String>,
    /// 区域项目的工地。
    #[serde(default)]
    pub site: Option<SiteRule>,
    /// 分期，至少一期。
    pub phases: Vec<Phase>,
}

/// 清单写错的地方。
#[derive(Debug, PartialEq, Eq)]
pub struct BookError(pub String);

impl std::fmt::Display for BookError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "合同清单有误：{}", self.0)
    }
}

impl std::error::Error for BookError {}

/// 全部合同，按办事处翻看的顺序。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Book {
    contracts: Vec<Contract>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    contracts: Vec<Contract>,
}

fn check(c: &Contract, seen: &BTreeSet<&str>) -> Result<(), String> {
    let id = &c.id;
    if let Some(missing) = c.requires.iter().find(|r| !seen.contains(r.as_str())) {
        return Err(format!("{id} 要求的 {missing} 不在它前面"));
    }
    if (c.kind == Kind::Project) != c.site.is_some() {
        return Err(format!("{id}：只有区域项目有工地，且必须有"));
    }
    if c.phases.is_empty() {
        return Err(format!("{id} 没有分期"));
    }
    let swappable = |p: &Phase| p.lots.iter().any(|l| !l.swap.is_empty());
    if c.era && (c.kind != Kind::Project || c.phases.iter().any(swappable)) {
        return Err(format!("{id}：时代工程要分期建，且不能换购"));
    }
    for phase in &c.phases {
        if c.site.is_some() != (phase.crates > 0) || c.site.is_none() && !phase.build.is_empty() {
            return Err(format!("{id}：成套箱和工地实物只属于区域项目"));
        }
        let mut lots = BTreeSet::new();
        for lot in &phase.lots {
            let empty = lot.specs.is_empty() || lot.specs.iter().any(|s| s.items.is_empty());
            if empty || !lots.insert(&lot.id) {
                return Err(format!("{id} 的分项 {} 重名或没有货", lot.id));
            }
        }
        if lots.is_empty() {
            return Err(format!("{id} 有一期没有分项"));
        }
    }
    Ok(())
}

impl Book {
    /// 读几份 `{"contracts":[…]}`，按给的顺序接起来。
    pub fn parse(files: &[&str]) -> Result<Self, BookError> {
        let mut contracts = Vec::new();
        for text in files {
            let file: File = serde_json::from_str(text).map_err(|e| BookError(e.to_string()))?;
            contracts.extend(file.contracts);
        }
        let mut seen = BTreeSet::new();
        for c in &contracts {
            check(c, &seen).map_err(BookError)?;
            if !seen.insert(c.id.as_str()) {
                return Err(BookError(format!("{} 重名", c.id)));
            }
        }
        Ok(Self { contracts })
    }

    /// 全部合同。
    pub fn contracts(&self) -> &[Contract] {
        &self.contracts
    }

    /// 按名字找。
    pub fn get(&self, id: &str) -> Option<&Contract> {
        self.contracts.iter().find(|c| c.id == id)
    }
}
