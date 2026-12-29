//! 改装舱站点：缓存五种改装用谐质，按 5 个改装槽装卸四个便利改装项目。
//!
//! 槽数与返还规则复用 `mw-gear::magic_body_augment_slots`，成本按设计文档暂定：
//! - `night_vision`（1 槽）：韧 10；
//! - `high_jump`（1 槽）：流 20；
//! - `heat_resist`（1 槽）：炽 20；
//! - `load_ext`（2 槽）：刚 30、铸 10。
//!
//! 供料走 [`Needs`] 接口，从相邻供料站点收 `rigid`、`flow`、`heat`、`tough`、`cast`；
//! 卸下时按每项谐质成本向下取整返还一半到舱内缓存（返还可超过自动补给上限，不丢料）。
//! 站点命令：
//! - `fill 谐质 数量`：宿主或测试供料，输出实际收下的量（4 字节小端）；
//! - `drain 谐质 数量`：从舱内取出指定数量，不够则整条拒绝；
//! - `install 项目键`：扣减对应谐质并装入改装槽；
//! - `remove 项目键`：卸下项目并返还一半谐质成本。

use crate::tuning::AUGMENT_ESSENCE_CAP;
use mw_gear::magic_body_augment_slots::{refund, Augment, AugmentPod, PodError, POD_SLOTS};
use mw_runtime::sites::supply_link::Needs;
use mw_runtime::sites::{next_second, parse, Site};
use mw_runtime::{BuildError, Builder, Module};
use std::num::NonZeroU64;

/// 改装舱站点系统与存档域标识。
pub const AUGMENT_ID: &str = "base:augment_pod_site";

/// 改装舱方块标识。
pub const AUGMENT_BLOCK: &str = "base:augment_pod";

/// 改装舱槽位数（复用 `mw-gear` 常量）。
pub const AUGMENT_SLOTS: u8 = POD_SLOTS;

/// 改装舱缓存的五种谐质键，与 `AugmentPodView::stock` 下标一一对应。
pub const AUGMENT_ESSENCES: [&str; 5] = ["rigid", "flow", "heat", "tough", "cast"];

/// 单个改装项目的描述：`(项目键, 改装枚举, 谐质成本列表)`。
pub type AugmentSpec = (&'static str, Augment, &'static [(usize, u32)]);

/// 四个改装项目键、对应枚举、中文提示用谐质成本（下标对应 [`AUGMENT_ESSENCES`]）。
pub const AUGMENT_SPECS: [AugmentSpec; 4] = [
    ("night_vision", Augment::NightVision, &[(3, 10)]),
    ("high_jump", Augment::HighJump, &[(1, 20)]),
    ("heat_resist", Augment::HeatResist, &[(2, 20)]),
    ("load_ext", Augment::LoadExt, &[(0, 30), (4, 10)]),
];

const ESSENCE_LABELS: [&str; 5] = ["刚", "流", "炽", "韧", "铸"];
const CODEC_VERSION: u8 = 1;

fn spec_by_key(key: &str) -> Option<AugmentSpec> {
    AUGMENT_SPECS.into_iter().find(|(k, _, _)| *k == key)
}

fn spec_by_augment(aug: Augment) -> AugmentSpec {
    AUGMENT_SPECS
        .into_iter()
        .find(|(_, a, _)| *a == aug)
        .expect("all Augment variants are listed in AUGMENT_SPECS")
}

fn essence_index(name: &str) -> Option<usize> {
    AUGMENT_ESSENCES.iter().position(|e| *e == name)
}

fn total_cost(costs: &[(usize, u32)]) -> u32 {
    costs.iter().map(|(_, n)| *n).sum()
}

fn aug_code(aug: Augment) -> u8 {
    match aug {
        Augment::NightVision => 0,
        Augment::HighJump => 1,
        Augment::HeatResist => 2,
        Augment::LoadExt => 3,
    }
}

fn aug_from_code(code: u8) -> Option<Augment> {
    match code {
        0 => Some(Augment::NightVision),
        1 => Some(Augment::HighJump),
        2 => Some(Augment::HeatResist),
        3 => Some(Augment::LoadExt),
        _ => None,
    }
}

/// 改装舱的只读视图，也是站点状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AugmentPodView {
    /// 舱内缓存的刚、流、炽、韧、铸。
    pub stock: [u32; 5],
    /// 已装项目与槽位记账。
    pod: AugmentPod,
    /// 当前轮询补给的谐质下标。
    want: u8,
}

impl AugmentPodView {
    /// 已占用改装槽数。
    pub fn used_slots(&self) -> u8 {
        self.pod.used()
    }

    /// 剩余可用改装槽数。
    pub fn free_slots(&self) -> u8 {
        self.pod.free()
    }

    /// 是否已安装对应键的改装项目（如 `"night_vision"`）。
    pub fn has_key(&self, key: &str) -> bool {
        spec_by_key(key).is_some_and(|(_, a, _)| self.pod.has(a))
    }

    /// 按 [`AUGMENT_ESSENCES`] 顺序返回各项状态：`(键, 槽数, 是否已安装)`。
    pub fn slot_states(&self) -> [(&'static str, u8, bool); 4] {
        std::array::from_fn(|i| {
            let (key, aug, _) = AUGMENT_SPECS[i];
            (key, aug.slots(), self.pod.has(aug))
        })
    }

    fn room(&self, i: usize) -> u32 {
        AUGMENT_ESSENCE_CAP.saturating_sub(self.stock[i])
    }

    fn full(&self) -> bool {
        (0..self.stock.len()).all(|i| self.room(i) == 0)
    }

    fn next_open(&self, from: u8) -> Option<u8> {
        let count = self.stock.len() as u8;
        (0..count)
            .map(|d| (from + d) % count)
            .find(|&i| self.room(usize::from(i)) > 0)
    }

    fn install(&mut self, key: &str) -> Result<(), String> {
        let (_, aug, costs) = spec_by_key(key).ok_or("未知改装项目")?;
        if aug.slots() > self.pod.free() {
            return Err("改装槽已满".into());
        }
        if self.pod.has(aug) {
            return Err("已安装该改装项目".into());
        }
        let mut left = self.stock;
        for &(idx, need) in costs {
            left[idx] = left[idx]
                .checked_sub(need)
                .ok_or_else(|| format!("{}不够", ESSENCE_LABELS[idx]))?;
        }
        self.pod
            .install(aug, total_cost(costs))
            .map_err(|e| match e {
                PodError::NoRoom { .. } => "改装槽已满".to_owned(),
                PodError::NotInstalled => "未安装该改装项目".to_owned(),
            })?;
        self.stock = left;
        Ok(())
    }

    fn remove(&mut self, key: &str) -> Result<(), String> {
        let (_, aug, costs) = spec_by_key(key).ok_or("未知改装项目")?;
        self.pod.remove(aug).map_err(|_| "未安装该改装项目")?;
        for &(idx, paid) in costs {
            self.stock[idx] = self.stock[idx].saturating_add(refund(paid));
        }
        Ok(())
    }
}

impl Needs for AugmentPodView {
    fn need(&self) -> Option<(String, u32)> {
        let idx = usize::from(self.next_open(self.want)?);
        let n = self.room(idx);
        (n > 0).then(|| (AUGMENT_ESSENCES[idx].to_owned(), n))
    }
}

impl Site for AugmentPodView {
    const ID: &'static str = AUGMENT_ID;
    type View = AugmentPodView;

    fn place(args: &[&str]) -> Result<Self, String> {
        if !args.is_empty() {
            return Err("安装改装舱无需参数".into());
        }
        Ok(Self::default())
    }

    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("fill", [e, n]) => {
                let idx = essence_index(e).ok_or("改装舱不收这种谐质")?;
                let got = parse::<u32>(n)?.min(self.room(idx));
                self.stock[idx] = self.stock[idx].saturating_add(got);
                if self.room(idx) == 0 {
                    if let Some(next) = self.next_open(((idx as u8) + 1) % 5) {
                        self.want = next;
                    }
                }
                Ok(got.to_le_bytes().to_vec())
            }
            ("drain", [e, n]) => {
                let idx = essence_index(e).ok_or("改装舱不存这种谐质")?;
                let want: u32 = parse(n)?;
                self.stock[idx] = self.stock[idx].checked_sub(want).ok_or("舱内谐质不够")?;
                Ok(want.to_le_bytes().to_vec())
            }
            ("install", [key]) => {
                self.install(key)?;
                Ok(Vec::new())
            }
            ("remove", [key]) => {
                self.remove(key)?;
                Ok(Vec::new())
            }
            _ => Err("不认识的操作或参数".into()),
        }
    }

    fn delay_ms(&self, now: u64) -> Option<NonZeroU64> {
        (!self.full()).then(|| next_second(now)).flatten()
    }

    fn advance(&mut self, _: u64, _: u64, _: u64) -> bool {
        let Some(next) = self.next_open((self.want + 1) % 5) else {
            return false;
        };
        let changed = self.want != next;
        self.want = next;
        changed
    }

    fn view(&self) -> Self {
        self.clone()
    }

    fn encode(&self) -> Vec<u8> {
        let entries = self.pod.entries();
        let mut out = Vec::with_capacity(23 + entries.len());
        out.push(CODEC_VERSION);
        for n in self.stock {
            out.extend(n.to_le_bytes());
        }
        out.push(self.want);
        out.push(entries.len() as u8);
        for &(aug, _) in entries {
            out.push(aug_code(aug));
        }
        out
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        const BAD: &str = "改装舱存档无效";
        if bytes.len() < 23 || bytes[0] != CODEC_VERSION {
            return Err(BAD.into());
        }
        let word =
            |i: usize| u32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
        let want = bytes[21];
        let count = usize::from(bytes[22]);
        if want >= 5 || count > AUGMENT_SPECS.len() || bytes.len() != 23 + count {
            return Err(BAD.into());
        }
        let stock = std::array::from_fn(|i| word(1 + i * 4));
        let mut pod = AugmentPod::new();
        for &code in &bytes[23..] {
            let aug = aug_from_code(code).ok_or(BAD)?;
            if pod.has(aug) {
                return Err(BAD.into());
            }
            let (_, _, costs) = spec_by_augment(aug);
            pod.install(aug, total_cost(costs)).map_err(|_| BAD)?;
        }
        Ok(Self { stock, pod, want })
    }
}

/// 改装舱站点模块，供单机及联机权威宿主装配。
pub struct AugmentPodModule;

impl Module for AugmentPodModule {
    fn id(&self) -> &'static str {
        AUGMENT_ID
    }

    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(mw_runtime::sites::Sites::<AugmentPodView>::new(b.seed()))
    }
}
