//! 勘探图层接线。个人路标、名称、颜色和删除操作归地图维护，本模块只按场地键投影。
//!
//! 身份由底座传入。宿主在确认发现或开采后提交 `discover deposit|field|ruin x y z`
//! 或 `mined x y z`。探测器用 `scan 等级 x y z`，区块可见性用 `reveal 区块x 区块z 半径`。
//! `mark x y z 1|2` 写入遗迹档案给出的矿床知识等级。
//! `probe 格…` 读探岩杆前方至多 8 格（solid|water|void|ore），返回首个非岩块的内容码与距离；
//! `reset 1` 清除自己的图层；`drill 0|1` 报告矿根钻机是否在运转，连续满十分钟发 `DrillTrophy`。
//! `share 玩家号` 只把自己的勘探层合并给目标玩家，不复制地图或个人路标。
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod later;
pub use later::*;
use mw_runtime::{BuildError, Builder, Context, Module, Persist, Reader, System, Wake, Writer};
use mw_survey::{scan, SurveySave, SurveyWorld};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
mod system_survey_system;

/// 世界勘探层标识。
pub const SURVEY_ID: &str = "base:survey";
type Source = Arc<dyn SurveyWorld + Send + Sync>;

/// 宿主可接入当前存档的矿床和田查询。未接入时仍能记录实际发现、开采和已见区域。
#[derive(Default)]
pub struct SurveyModule(Option<Source>);
impl SurveyModule {
    /// 传入只读世界查询器。田格坐标由查询器投影成方块坐标。
    pub fn with_world(source: impl SurveyWorld + Send + Sync + 'static) -> Self {
        Self(Some(Arc::new(source)))
    }
}
impl Module for SurveyModule {
    fn id(&self) -> &'static str {
        SURVEY_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("item");
        reg.ids(
            "item",
            [
                "base:survey_scroll",
                "base:tool_pick_survey",
                "base:survey_map_item",
            ]
            .map(str::to_owned),
        )?;
        reg.kind("block");
        reg.ids(
            "block",
            ["base:survey_table", "base:outcrop_generic"].map(str::to_owned),
        )?;
        b.system(SurveySystem {
            world: self.0.clone(),
            ..Default::default()
        })
    }
}

/// 本轮勘探层或可见区块已更新，地图可按玩家编号刷新。
#[derive(Clone, Copy, Debug)]
pub struct SurveyChanged {
    /// 图层的所有者。
    pub player: u64,
}

/// 只读勘探层，地图按自己的路标坐标查询，不保存路标本身。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurveySnapshot(SurveySave);
impl SurveySnapshot {
    /// 已经建立勘探层的玩家，按编号排列。不含个人路标数据。
    pub fn players(&self) -> impl Iterator<Item = u64> + '_ {
        self.0.layers.keys().copied()
    }
    /// 统计指定玩家已经发现的场地。
    pub fn count(&self, player: u64, kind: SiteKind) -> usize {
        self.0
            .layers
            .get(&player)
            .map_or(0, |layer| layer.count_at_least(kind, 1))
    }
    /// 查询一个已发现位置的等级和最后一次观测读数。
    pub fn project(&self, player: u64, key: SiteKey) -> Option<Entry> {
        self.0.layers.get(&player)?.get(&key).copied()
    }
    /// 可由地图显示为候选抽取点的矿床。
    pub fn extractors(&self, player: u64) -> Vec<SiteKey> {
        self.0
            .layers
            .get(&player)
            .map_or_else(Vec::new, |l| l.eligible_for_extractor())
    }
    /// 该玩家是否已经看过这一区块。
    pub fn seen(&self, player: u64, chunk: [mw_runtime::Coord; 2]) -> bool {
        self.0.seen.get(&player).is_some_and(|s| s.contains(chunk))
    }
    /// 导出一份勘探卷。地图路标和已见区块不随卷传递。
    pub fn scroll(&self, player: u64, now_ms: u64) -> Option<Vec<u8>> {
        Some(self.0.layers.get(&player)?.to_scroll(now_ms))
    }
}

#[derive(Default)]
struct SurveySystem {
    data: SurveySave,
    world: Option<Source>,
    changed: BTreeSet<u64>,
    drill_since: BTreeMap<u64, u64>,
    trophies: BTreeSet<u64>,
    fresh: BTreeSet<u64>,
}
fn position(nums: &[&str]) -> Result<[i64; 3], String> {
    let mut at = [0; 3];
    for (out, x) in at.iter_mut().zip(nums) {
        *out = x.parse().map_err(|_| "坐标不合法")?;
    }
    Ok(at)
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "survey",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["survey"],
    domains: &[SURVEY_ID],
};
