//! 采样结果按函数归总。
//!
//! `self` 是样本停在这个函数自己代码里的占比（内联进来的算内联的那个函数），
//! `total` 是栈里出现它的占比，含它调用的。

use crate::dir::SymbolDir;
use crate::file::Location;
use crate::text::short_path;
use mw_optrace::text::{percent, Header, Limits, Line, Redactor, Report};
use mw_stack::{Frame, Profile};
use std::collections::{HashMap, HashSet};

/// 热点表最多几行。
const TOP: usize = 40;
/// 调用路径最多几条、每条几层。
const PATHS: usize = 10;
const DEPTH: usize = 12;

/// 去掉函数名里的泛型实参，省得一个名字占掉几百字节。开头的 `<类型 as 接口>` 保留一层。
fn shorten(name: &str) -> String {
    let keep = usize::from(name.starts_with('<'));
    let (mut depth, mut out, mut last) = (0usize, String::new(), ' ');
    for c in name.chars() {
        // `->` 里的尖括号不是收尾。
        let close = c == '>' && last != '-';
        if c == '<' {
            depth += 1;
        }
        if depth <= keep {
            out.push(c);
        }
        if close {
            depth = depth.saturating_sub(1);
        }
        last = c;
    }
    out.trim_end_matches("::").to_owned()
}

/// 解析过地址的采样结果。
pub struct Hotspots {
    profile: Profile,
    places: HashMap<(usize, u64), Vec<Location>>,
    /// 缺符号、编号不符等问题。
    pub problems: Vec<String>,
}

/// 查符号用的偏移：第一帧是正在执行的地址，其余是返回地址，退一个字节落在调用指令上。
pub(crate) fn lookup_offset(frame: &Frame, depth: usize) -> u64 {
    frame.offset.saturating_sub(u64::from(depth > 0))
}

impl Hotspots {
    /// 用 `dir` 里的符号解析 `profile` 的全部地址。
    pub fn new(profile: Profile, dir: &SymbolDir) -> Self {
        let mut wanted: Vec<HashSet<u64>> = vec![HashSet::new(); profile.modules.len()];
        for sample in &profile.samples {
            for (depth, frame) in sample.frames.iter().enumerate() {
                if let Some(module) = frame.module {
                    wanted[module].insert(lookup_offset(frame, depth));
                }
            }
        }
        let mut places = HashMap::new();
        let mut problems = Vec::new();
        for (index, (module, offsets)) in profile.modules.iter().zip(wanted).enumerate() {
            let offsets: Vec<u64> = offsets.into_iter().collect();
            let resolved = dir
                .open(&module.name, module.id.as_deref())
                .and_then(|s| s.resolve(&offsets));
            match resolved {
                Ok(all) => places.extend(offsets.iter().map(|o| (index, *o)).zip(all)),
                Err(e) => problems.push(e.to_string()),
            }
        }
        Hotspots {
            profile,
            places,
            problems,
        }
    }

    /// 一帧对应的各层位置，最内层在前。
    pub(crate) fn places(&self, frame: &Frame, depth: usize) -> &[Location] {
        frame
            .module
            .and_then(|m| self.places.get(&(m, lookup_offset(frame, depth))))
            .map_or(&[], Vec::as_slice)
    }

    fn module_name(&self, frame: &Frame) -> &str {
        frame
            .module
            .and_then(|m| self.profile.modules.get(m))
            .map_or("?", |m| m.name.as_str())
    }

    /// 一帧里各层的名字；没有符号时用“模块+偏移”。
    pub(crate) fn names(&self, frame: &Frame, depth: usize) -> Vec<String> {
        let mut names: Vec<String> = self
            .places(frame, depth)
            .iter()
            .filter_map(|p| p.function.as_deref().map(shorten))
            .collect();
        // 闭包只有短名时各处重名，带上它实际所在的函数。
        if let Some(outer) = names.last().cloned() {
            for name in names.iter_mut().rev().skip(1) {
                if name.starts_with("{closure") {
                    *name = format!("{name} in {outer}");
                }
            }
        }
        if names.is_empty() {
            vec![format!("{}+{:#x}", self.module_name(frame), frame.offset)]
        } else {
            names
        }
    }

    /// 按自身占比从高到低的函数：名字、自身次数、总次数、样本里第一处的位置。
    pub fn ranking(&self) -> Vec<(String, u64, u64, Option<Location>)> {
        let mut table: HashMap<String, (u64, u64, Option<Location>)> = HashMap::new();
        for sample in &self.profile.samples {
            let mut seen = HashSet::new();
            for (depth, frame) in sample.frames.iter().enumerate() {
                for (level, name) in self.names(frame, depth).into_iter().enumerate() {
                    let entry = table.entry(name.clone()).or_default();
                    if depth == 0 && level == 0 {
                        entry.0 += sample.count;
                    }
                    if entry.2.is_none() {
                        entry.2 = self.places(frame, depth).get(level).cloned();
                    }
                    if seen.insert(name) {
                        entry.1 += sample.count;
                    }
                }
            }
        }
        let mut rows: Vec<_> = table
            .into_iter()
            .map(|(name, (own, total, place))| (name, own, total, place))
            .collect();
        rows.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.cmp(&a.2)).then(a.0.cmp(&b.0)));
        rows
    }

    pub(crate) fn header(&self) -> Header {
        Header {
            build: self.profile.build.clone(),
            os: self.profile.os.clone(),
            span_us: self.profile.duration_ms * 1000,
            ..Header::default()
        }
    }

    /// 原始采样。
    pub fn profile(&self) -> &Profile {
        &self.profile
    }

    /// 写成 `mw-diag/1` 文本；`all` 时不设上限。
    pub fn text(&self, all: bool) -> String {
        let total = self.profile.total().max(1);
        let share = |n: u64| percent(n as f64 / total as f64);
        let rows = self.ranking();
        let mut report = Report::new(self.header());
        match rows.first() {
            Some((name, own, _, _)) => report.summary(
                Line::new("finding")
                    .field("code", "hottest_function")
                    .field("function", name)
                    .field("self", share(*own))
                    .field("samples", total)
                    .field("basis", "measured")
                    .field("see", "hot:1"),
            ),
            None => report.summary(Line::no_data(
                "finding",
                "没有采到样本：采样期间线程都在等待",
            )),
        }
        for problem in &self.problems {
            report.summary(Line::new("warning").field("reason", problem));
        }
        let mut threads = vec![0u64; self.profile.threads.len()];
        for sample in &self.profile.samples {
            threads[sample.thread] += sample.count;
        }
        for (name, count) in self.profile.threads.iter().zip(threads) {
            report.push(
                "threads",
                Line::new("thread")
                    .field("name", name)
                    .field("share", share(count))
                    .field("samples", count),
            );
        }
        let top = if all { rows.len() } else { TOP };
        for (rank, (name, own, whole, place)) in rows.iter().take(top).enumerate() {
            let place = place.as_ref();
            report.push(
                "hotspots",
                Line::new("hot")
                    .field("rank", rank + 1)
                    .field("self", share(*own))
                    .field("total", share(*whole))
                    .field("function", name)
                    .maybe(
                        "file",
                        place.and_then(|p| p.file.as_deref()).map(short_path),
                    )
                    .maybe("line", place.and_then(|p| p.line)),
            );
        }
        let paths = if all { usize::MAX } else { PATHS };
        for sample in self.profile.samples.iter().take(paths) {
            let chain: Vec<String> = sample
                .frames
                .iter()
                .enumerate()
                .flat_map(|(depth, frame)| self.names(frame, depth))
                .take(if all { usize::MAX } else { DEPTH })
                .collect();
            report.push(
                "stacks",
                Line::new("path")
                    .field("share", share(sample.count))
                    .field("thread", &self.profile.threads[sample.thread])
                    .field("leaf_first", chain.join(" < ")),
            );
        }
        let limits = if all {
            Limits {
                lines: usize::MAX,
                bytes: usize::MAX,
                ..Limits::default()
            }
        } else {
            Limits {
                next: "加 --all".into(),
                ..Limits::default()
            }
        };
        report.render(&limits, &Redactor::local(Vec::new()))
    }
}

#[cfg(test)]
mod tests {
    use super::shorten;

    #[test]
    fn drops_generic_arguments() {
        assert_eq!(shorten("fold<a::Range<u64>, u64>"), "fold");
        assert_eq!(shorten("a::catch::<fn() -> i32, u8>"), "a::catch");
        assert_eq!(
            shorten("<a::B<u8> as core::Fn<()>>::call"),
            "<a::B as core::Fn>::call"
        );
    }
}
