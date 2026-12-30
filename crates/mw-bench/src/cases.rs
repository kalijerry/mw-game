//! 基准用例注册、计时时钟抽象与确定性执行入口。

use crate::{stats, Stats};
use std::{collections::BTreeMap, time::Instant};
/// 提供单调递增纳秒时间戳的时钟抽象。
pub trait Clock {
    /// 返回当前时间戳（单位：纳秒）。
    fn now_ns(&mut self) -> u64;
}
/// 基于进程单调时钟实现的系统计时器。
pub struct SystemClock {
    origin: Instant,
}
impl Default for SystemClock {
    fn default() -> Self {
        Self::new()
    }
}
impl SystemClock {
    /// 以当前时刻作为零点创建系统时钟。
    pub fn new() -> Self {
        Self {
            origin: Instant::now(),
        }
    }
}
impl Clock for SystemClock {
    fn now_ns(&mut self) -> u64 {
        u64::try_from(self.origin.elapsed().as_nanos()).unwrap_or(u64::MAX)
    }
}
/// 单次基准执行器，每次调用返回本轮状态摘要。
pub trait Runner {
    /// 执行一轮待测逻辑并返回确定性摘要值。
    fn run_once(&mut self) -> u64;
}
/// 可注册进基准注册表的单个测试场景定义。
pub trait Case {
    /// 返回用例名称，格式需包含 `/` 且仅使用小写字母、数字、`_`、`/` 与 `-`。
    fn name(&self) -> &str;
    /// 返回描述用例规模或配置的参数键值对列表。
    fn params(&self) -> Vec<(String, i64)>;
    /// 构建独立的单次执行器实例。
    fn setup(&self) -> Box<dyn Runner>;
}
/// 基准注册、执行、统计或结果解析时返回的错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BenchError {
    /// 尝试注册已存在的用例名称。
    Duplicate(String),
    /// 用例名称不符合格式约定。
    InvalidName(String),
    /// 样本数量或迭代次数为零。
    EmptySamples,
    /// 目标吞吐率 `target_tps` 为零。
    InvalidRate,
    /// 样本耗时累加超出 `u64` 表示范围。
    Overflow,
    /// 结束时间戳小于开始时间戳。
    ClockReversed,
    /// 同一用例在不同迭代间产生了不一致的摘要。
    Nondeterministic {
        /// 出现不一致的用例名称。
        name: String,
        /// 检测到摘要变化时的迭代序号（从 0 起计，含预热轮）。
        iter: u32,
    },
    /// 基准结果 JSON 文本不符合格式或字段约束。
    BadJson,
}
/// 运行基准用例时的预热、采样与目标节拍配置。
#[derive(Debug, Clone)]
pub struct RunConfig {
    /// 预热迭代次数（不计入耗时样本，但参与摘要一致性校验）。
    pub warmup: u32,
    /// 正式计时的迭代次数。
    pub iters: u32,
    /// 可选的目标每秒迭代数，用于计算节拍积压。
    pub target_tps: Option<u64>,
    /// 目标总时长上限（单位：毫秒），用于限制节拍截止时间。
    pub duration_ms: u64,
}
/// 单个基准用例执行完成后的摘要与耗时统计。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaseResult {
    /// 用例名称。
    pub name: String,
    /// 用例参数列表。
    pub params: Vec<(String, i64)>,
    /// 所有迭代共同产生的确定性状态摘要。
    pub digest: u64,
    /// 采样耗时与积压统计结果。
    pub stats: Stats,
}
/// 按用例名称字典序维护的基准用例注册表。
#[derive(Default)]
pub struct Registry {
    cases: BTreeMap<String, Box<dyn Case>>,
}
/// 一次批量基准执行的汇总报告，同时保留成功结果与错误列表。
#[derive(Default, Debug)]
pub struct RunReport {
    /// 成功完成的用例结果列表，按用例名称字典序排列。
    pub results: Vec<CaseResult>,
    /// 配置错误或单个用例执行期间产生的错误列表。
    pub errors: Vec<BenchError>,
}
pub(crate) fn valid_name(name: &str) -> bool {
    name.contains('/')
        && !name.split('/').any(str::is_empty)
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_/-".contains(&b))
}
impl Registry {
    /// 创建空的基准用例注册表。
    pub fn new() -> Self {
        Self::default()
    }
    /// 注册一个基准用例；名称非法或重复时返回错误。
    pub fn register(&mut self, c: Box<dyn Case>) -> Result<(), BenchError> {
        let name = c.name().to_owned();
        if !valid_name(&name) {
            return Err(BenchError::InvalidName(name));
        }
        if self.cases.contains_key(&name) {
            return Err(BenchError::Duplicate(name));
        }
        self.cases.insert(name, c);
        Ok(())
    }
    /// 运行名称包含 `filter` 的用例；若存在错误则返回首个错误，否则返回全部结果。
    pub fn run(
        &self,
        filter: &str,
        cfg: &RunConfig,
        clock: &mut dyn Clock,
    ) -> Result<Vec<CaseResult>, BenchError> {
        let report = self.run_report(filter, cfg, clock);
        if let Some(e) = report.errors.into_iter().next() {
            Err(e)
        } else {
            Ok(report.results)
        }
    }
    /// 运行名称包含 `filter` 的用例并返回完整报告；即使有用例摘要变化，也保留其余成功结果。
    pub fn run_report(&self, filter: &str, cfg: &RunConfig, clock: &mut dyn Clock) -> RunReport {
        let mut report = RunReport::default();
        if cfg.iters == 0 {
            report.errors.push(BenchError::EmptySamples);
            return report;
        }
        if cfg.target_tps == Some(0) {
            report.errors.push(BenchError::InvalidRate);
            return report;
        }
        for (name, c) in &self.cases {
            if !name.contains(filter) {
                continue;
            }
            match measure(name, c.as_ref(), cfg, clock) {
                Ok(r) => report.results.push(r),
                Err(e) => report.errors.push(e),
            }
        }
        report
    }
}
fn measure(
    name: &str,
    case: &dyn Case,
    cfg: &RunConfig,
    clock: &mut dyn Clock,
) -> Result<CaseResult, BenchError> {
    let mut runner = case.setup();
    let mut digest = None;
    let mut samples = Vec::new();
    for iter in 0..u64::from(cfg.warmup) + u64::from(cfg.iters) {
        let timed = iter >= u64::from(cfg.warmup);
        let start = timed.then(|| clock.now_ns());
        let value = runner.run_once();
        if let Some(start) = start {
            samples.push(
                clock
                    .now_ns()
                    .checked_sub(start)
                    .ok_or(BenchError::ClockReversed)?,
            );
        }
        if *digest.get_or_insert(value) != value {
            return Err(BenchError::Nondeterministic {
                name: name.into(),
                iter: iter.try_into().unwrap_or(u32::MAX),
            });
        }
    }
    Ok(CaseResult {
        name: name.into(),
        params: case.params(),
        digest: digest.ok_or(BenchError::EmptySamples)?,
        stats: stats(&samples, cfg.target_tps, cfg.duration_ms)?,
    })
}
