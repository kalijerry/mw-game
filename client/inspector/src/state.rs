//! 打开了什么、选中了什么。界面只读写这里，不直接碰文件。

use crate::alerts::Alerts;
use crate::bundle::BundleData;
use crate::chunks::Chunks;
use crate::inspect::Inspect;
use crate::live::Live;
use crate::netsim::NetSim;
use crate::ops::Ops;
use crate::profile::Sampled;
use crate::source::{self, Loaded};
use crate::view::View;
use mw_trace_model::{
    alerts::AlertTarget, compare, states::Report, Blame, Change, SiteStats, Timeline,
};
use std::path::{Path, PathBuf};

/// 下半部分显示哪张表。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Blame,
    Stats,
    Compare,
    /// 显存、内存、区块数等随时间变化的数值。
    Values,
}

#[derive(Default)]
pub struct State {
    pub time: Timeline,
    /// 正在看的文件名。
    pub title: String,
    pub view: View,
    /// 能看的最大范围。
    pub limit: View,
    /// 选中的帧，[`Timeline::frames`] 的下标。
    pub frame: Option<usize>,
    pub blame: Vec<Blame>,
    /// 看得见的范围内的统计，和它对应的范围。
    stats: (View, Vec<SiteStats>),
    pub base: Option<(String, Timeline)>,
    pub changes: Vec<Change>,
    pub tab: Tab,
    /// 正在看的状态比对；有它时不画时间线。
    pub states: Option<Report>,
    /// 正在看的采样结果；有它时不画时间线。
    pub sampled: Option<Sampled>,
    /// 正在看的联机操作；有它时不画时间线。
    pub ops: Option<Ops>,
    /// 正在看的区块流水线平面图；有它时不画时间线。
    pub chunks: Option<Chunks>,
    /// 正在看的现场快照包；有它时不画时间线。
    pub bundle: Option<BundleData>,
    /// 打包现场时的可选附件开关（默认关闭）。
    pub bundle_include_save: bool,
    pub bundle_include_mem: bool,
    /// 正在看的状态检查与改动来源；有它时不画时间线。
    pub inspect: Option<Inspect>,
    /// 正在看的自动报警列表；不清空已打开的录制以便一键跳回。
    pub alerts: Option<Alerts>,
    /// 鼠标在“数值”曲线上指着的时刻。
    pub mark: Option<u64>,
    pub files: Vec<PathBuf>,
    /// 连着正在运行的游戏时有它。
    pub live: Option<Live>,
    /// 弱网模拟页面状态。
    pub netsim: NetSim,
    /// 右边画实时数据还是打开的录制。
    pub watching: bool,
    /// 右边画弱网模拟控件。
    pub show_netsim: bool,
    /// 最近一次操作失败的原因。
    pub notice: Option<String>,
}

fn short(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

impl State {
    /// 打开一份录制并选中最慢的一帧，或打开一份状态比对。
    pub fn open(&mut self, path: &Path) -> Result<(), String> {
        let loaded = source::load(path)?;
        self.clear_views();
        match loaded {
            Loaded::Trace(time) => self.show(short(path), time),
            Loaded::States(report) => {
                self.title = short(path);
                self.states = Some(report);
            }
            Loaded::Profile(profile) => {
                self.title = short(path);
                self.sampled = Some(Sampled::new(*profile));
            }
            Loaded::Ops(capture) => {
                self.title = short(path);
                self.ops = Some(Ops::new(capture));
            }
            Loaded::Chunks(capture) => {
                self.title = short(path);
                self.chunks = Some(Chunks::new(capture));
            }
            Loaded::Bundle(bundle) => {
                self.title = short(path);
                self.bundle = Some(BundleData::from_bundle(*bundle));
            }
            Loaded::Inspect(snapshot) => {
                self.title = short(path);
                self.inspect = Some(Inspect::new(snapshot));
            }
        }
        Ok(())
    }

    /// 打开一份旧录制作对比。
    pub fn open_base(&mut self, path: &Path) -> Result<(), String> {
        let Loaded::Trace(old) = source::load(path)? else {
            return Err("只有时间线录制能作对比".into());
        };
        self.base = Some((short(path), old));
        self.tab = Tab::Compare;
        self.refresh_changes();
        Ok(())
    }

    fn show(&mut self, title: String, time: Timeline) {
        self.limit = View::fit(time.start..time.end);
        self.view = self.limit;
        self.stats = Default::default();
        self.title = title;
        self.time = time;
        self.frame = None;
        self.mark = None;
        self.blame.clear();
        self.refresh_changes();
        if let Some(&slow) = self.time.slowest(1).first() {
            self.select(slow);
        }
    }

    fn refresh_changes(&mut self) {
        let base = self.base.as_ref();
        self.changes = base.map_or(Vec::new(), |(_, old)| compare(old, &self.time));
    }

    /// 选中一帧，时间线放大到它前后各一帧。
    pub fn select(&mut self, frame: usize) {
        let Some(&f) = self.time.frames.get(frame) else {
            return;
        };
        self.frame = Some(frame);
        self.blame = self.time.blame(frame);
        let around = (f.end - f.start) / 2;
        self.view = View::fit(f.start.saturating_sub(around)..f.end + around);
    }

    /// 选中前一帧或后一帧。
    pub fn step(&mut self, by: isize) {
        let next = self.frame.unwrap_or(0).saturating_add_signed(by);
        self.select(next.min(self.time.frames.len().saturating_sub(1)));
    }

    /// 看得见的范围内的统计，范围没变就用上次的。
    pub fn stats(&mut self) -> &[SiteStats] {
        if self.stats.0 != self.view {
            self.stats = (self.view, self.time.stats(self.view.range()));
        }
        &self.stats.1
    }

    /// 向正在运行的游戏要一份。
    pub fn grab(&mut self) -> Result<(), String> {
        let path = source::grab()?;
        self.files = source::recent();
        self.open(&path)
    }

    /// 向正在运行的游戏要联机操作记录。
    pub fn grab_ops(&mut self) -> Result<(), String> {
        let path = source::grab_ops()?;
        self.files = source::recent();
        self.open(&path)
    }

    /// 从运行中的游戏读取当前 `mw-diag/1` 并解析区块流水线平面图。
    pub fn grab_chunks(&mut self) -> Result<(), String> {
        let text = crate::live::fetch()?;
        let chunks = Chunks::from_diag_text(&text)?;
        self.clear_views();
        self.title = "实时区块流水线".into();
        self.chunks = Some(chunks);
        Ok(())
    }

    pub(crate) fn clear_views(&mut self) {
        self.watching = false;
        self.show_netsim = false;
        self.alerts = None;
        self.states = None;
        self.sampled = None;
        self.ops = None;
        self.chunks = None;
        self.bundle = None;
        self.inspect = None;
    }

    /// 供 `bundle::open_timeline` 调用：切换并展示内嵌时间线。
    pub(crate) fn show_timeline(&mut self, title: String, time: Timeline) {
        self.clear_views();
        self.show(title, time);
    }

    /// 打开自动报警视图，基于当前已打开的数据重算。
    pub fn open_alerts(&mut self) {
        self.watching = false;
        self.show_netsim = false;
        self.alerts = Some(Alerts::from_state(self));
    }

    /// 从运行中的游戏读取当前 `mw-diag/1` 并解析自动报警列表。
    pub fn grab_alerts(&mut self) -> Result<(), String> {
        let text = crate::live::fetch()?;
        self.watching = false;
        self.show_netsim = false;
        self.alerts = Some(Alerts::from_diag_text(&text));
        Ok(())
    }

    /// 按报警目标跳转到对应页面并选中具体记录。
    pub fn jump_to_alert(&mut self, target: &AlertTarget) -> Result<(), String> {
        self.watching = false;
        self.show_netsim = false;
        self.bundle = None;
        self.inspect = None;
        match target {
            AlertTarget::Op { trace, .. } => {
                let ops = self
                    .ops
                    .as_mut()
                    .ok_or("当前未打开联机操作记录（.mwop），无法跳转到该操作")?;
                let idx = ops
                    .rows
                    .iter()
                    .position(|r| r.client.trace == *trace)
                    .ok_or_else(|| format!("未在当前操作记录中找到 #{trace}"))?;
                ops.filter = Default::default();
                ops.picked = Some(idx);
                (self.alerts, self.states, self.sampled, self.chunks) = (None, None, None, None);
            }
            AlertTarget::Chunk { pos } => {
                let chunks = self
                    .chunks
                    .as_mut()
                    .ok_or("当前未打开区块快照（.mwchunks），请先抓区块状态")?;
                chunks.filter = None;
                chunks.layer_y = pos[1];
                chunks.selected = Some(*pos);
                (self.alerts, self.states, self.sampled, self.ops) = (None, None, None, None);
            }
            AlertTarget::Frame { number } => {
                let idx = self
                    .time
                    .frames
                    .iter()
                    .position(|f| f.number == *number)
                    .ok_or("当前未打开包含该帧的时间线录制（.mwtrace）")?;
                (
                    self.alerts,
                    self.states,
                    self.sampled,
                    self.ops,
                    self.chunks,
                ) = (None, None, None, None, None);
                self.select(idx);
            }
            AlertTarget::State { .. } => {
                if self.states.is_none() {
                    return Err("当前未打开状态比对文件（.mwstates）".into());
                }
                (self.alerts, self.sampled, self.ops, self.chunks) = (None, None, None, None);
            }
        }
        Ok(())
    }

    /// 执行一步操作，失败时把原因留给界面显示。
    pub fn attempt(&mut self, f: impl FnOnce(&mut Self) -> Result<(), String>) {
        self.notice = f(self).err();
    }
}
