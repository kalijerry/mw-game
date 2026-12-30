//! 热点函数的反汇编：每条指令旁标采样占比和对应源码行。只支持 x86-64。

use crate::dir::SymbolDir;
use crate::file::base_of;
use crate::hot::{lookup_offset, Hotspots};
use crate::source::excerpt;
use crate::text::{short_path, source_lines};
use iced_x86::{Decoder, DecoderOptions, Formatter, Instruction, IntelFormatter};
use mw_optrace::text::{percent, Limits, Line, Redactor, Report};
use object::read::{Object, ObjectSection};
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// 默认只列有样本的指令和它前后这么多条。
pub(crate) const AROUND: usize = 3;
/// 一个函数读的字节上限。
pub(crate) const MAX_BYTES: u64 = 256 * 1024;

pub(crate) fn intel_formatter() -> IntelFormatter {
    let mut formatter = IntelFormatter::new();
    let options = formatter.options_mut();
    options.set_branch_leading_zeros(false);
    options.set_hex_prefix("0x");
    options.set_hex_suffix("");
    formatter
}

/// 读出程序里从模块偏移 `start` 起的机器码。
fn code(binary: &Path, start: u64, end: u64) -> Result<Vec<u8>, String> {
    let data = std::fs::read(binary).map_err(|e| format!("读不了程序文件：{e}"))?;
    let file = object::File::parse(&*data).map_err(|e| format!("认不出程序文件：{e}"))?;
    if file.architecture() != object::Architecture::X86_64 {
        return Err("反汇编目前只支持 x86-64 的程序".into());
    }
    let address = base_of(&file) + start;
    let size = end.saturating_sub(start).min(MAX_BYTES);
    file.sections()
        .find_map(|s| s.data_range(address, size).ok().flatten())
        .map(<[u8]>::to_vec)
        .ok_or_else(|| "程序文件里没有这段代码".into())
}

impl Hotspots {
    /// 反汇编名字含 `wanted` 的最热函数（`wanted` 是数字时按热点表名次）。
    /// `binary` 是出数据的那个程序文件或放它的目录，编号不符时报错。
    pub fn disassemble(
        &self,
        wanted: &str,
        dir: &SymbolDir,
        binary: &Path,
        source: Option<&Path>,
        all: bool,
    ) -> Result<String, String> {
        let rows = self.ranking();
        let found = match wanted.parse::<usize>() {
            Ok(rank) => rows.get(rank.wrapping_sub(1)),
            Err(_) => rows
                .iter()
                .find(|r| r.0 == wanted)
                .or_else(|| rows.iter().find(|r| r.0.contains(wanted))),
        };
        let name = &found.ok_or_else(|| format!("热点里没有 {wanted}"))?.0;
        let has = |frame, depth| self.names(frame, depth).contains(name);
        // 样本最多的一处决定看哪段机器码（内联的函数可能散在好几处）。
        let leaf = self
            .profile()
            .samples
            .iter()
            .filter_map(|s| s.frames.first().map(|f| (f, s.count)))
            .filter(|(f, _)| has(f, 0))
            .max_by_key(|(_, count)| *count);
        let at = leaf
            .map(|(f, _)| (*f, 0))
            .or_else(|| {
                self.profile().samples.iter().find_map(|s| {
                    let mut frames = s.frames.iter().enumerate();
                    frames.find(|(d, f)| has(f, *d)).map(|(d, f)| (*f, d))
                })
            })
            .ok_or("这个函数没有样本")?;
        let module = at.0.module.ok_or("这个地址认不出模块")?;
        let info = &self.profile().modules[module];
        let binary = if binary.is_dir() {
            binary.join(&info.name)
        } else {
            binary.to_owned()
        };
        if info.id.is_some() && mw_stack::build_id(&binary) != info.id {
            return Err("程序文件和采样时的不是同一次构建".into());
        }
        let symbols = dir
            .open(&info.name, info.id.as_deref())
            .map_err(|e| e.to_string())?;
        let (start, end) = symbols
            .function_range(lookup_offset(&at.0, at.1))
            .map_err(|e| e.to_string())?
            .ok_or("符号里查不到这段代码的起止")?;
        let bytes = code(&binary, start, end)?;
        let mut decoder = Decoder::with_ip(64, &bytes, start, DecoderOptions::NONE);
        let instructions: Vec<Instruction> =
            std::iter::from_fn(|| decoder.can_decode().then(|| decoder.decode())).collect();

        let (mut own, mut under) = (HashMap::new(), HashMap::new());
        for sample in &self.profile().samples {
            for (depth, frame) in sample.frames.iter().enumerate() {
                if frame.module != Some(module) || !(start..end).contains(&frame.offset) {
                    continue;
                }
                let table = if depth == 0 { &mut own } else { &mut under };
                *table.entry(frame.offset).or_insert(0u64) += sample.count;
            }
        }
        let offsets: Vec<u64> = instructions.iter().map(Instruction::ip).collect();
        let places = symbols.resolve(&offsets).map_err(|e| e.to_string())?;

        let total = self.profile().total().max(1);
        let share = |n: u64| percent(n as f64 / total as f64);
        // 采样记的地址落在指令开头；返回地址记在调用指令的下一条上。
        let weights: Vec<(u64, u64)> = instructions
            .iter()
            .map(|i| {
                let get = |t: &HashMap<u64, u64>, at| t.get(&at).copied().unwrap_or(0);
                (get(&own, i.ip()), get(&under, i.next_ip()))
            })
            .collect();
        let mut keep = HashSet::new();
        for (index, (own, under)) in weights.iter().enumerate() {
            if own + under > 0 {
                keep.extend(index.saturating_sub(AROUND)..=index + AROUND);
            }
        }
        let inside: u64 = own.values().sum();
        let mut report = Report::new(self.header());
        report.summary(
            Line::new("finding")
                .field("code", "disassembly")
                .field("function", name)
                .field("self_in_range", share(inside))
                .field("instructions", instructions.len())
                .field("start", format!("{start:#x}"))
                .field("basis", "measured"),
        );
        let mut formatter = intel_formatter();
        let mut last = None;
        for (index, instruction) in instructions.iter().enumerate() {
            if !all && !keep.contains(&index) {
                continue;
            }
            let place = places.get(index).and_then(|p| p.first());
            let here = place.and_then(|p| Some((p.file.clone()?, p.line?)));
            if here != last {
                if let Some((file, line)) = &here {
                    report.push(
                        "asm",
                        Line::new("at")
                            .field("file", short_path(file))
                            .field("line", line)
                            .maybe("function", place.and_then(|p| p.function.as_ref())),
                    );
                    let text = source.and_then(|root| excerpt(root, file, *line));
                    for src in text.iter().flat_map(|t| source_lines(t)) {
                        if src.get("cur") == Some("yes") {
                            report.push("asm", src);
                        }
                    }
                }
                last = here;
            }
            let mut text = String::new();
            formatter.format(instruction, &mut text);
            let (own, under) = weights[index];
            let line = Line::new("insn")
                .field("addr", format!("{:#x}", instruction.ip()))
                .field("self", share(own))
                .field("calls", share(under))
                .field("text", text);
            report.push("asm", if own > 0 { line.important() } else { line });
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
        Ok(report.render(&limits, &Redactor::local(Vec::new())))
    }
}
