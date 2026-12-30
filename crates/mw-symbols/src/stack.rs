//! 把整份崩溃报告里的地址节还原成调用栈。

use crate::dir::SymbolDir;
use crate::file::{Location, Symbols};
use crate::source::excerpt;
use mw_stack::Capture;
use std::path::Path;

/// 还原出的一层。一个地址落在内联代码里时会有多层，`index` 相同。
#[derive(Clone, Debug)]
pub struct StackFrame {
    /// 栈里的第几帧，0 在最内层。
    pub index: usize,
    /// 模块文件名；认不出时为 `?`。
    pub module: String,
    /// 模块内偏移。
    pub offset: u64,
    /// 源码位置；没有符号时为 `None`。
    pub location: Option<Location>,
    /// 这一层是否内联进了下一层。
    pub inline: bool,
    /// 带行号的几行源码，取得到才有。
    pub source: Option<String>,
}

/// 还原结果。[`Stack::text`] 写成给人和 AI 读的 `mw-diag/1` 文本。
#[derive(Clone, Debug)]
pub struct Stack {
    /// 报告里的构建标记、系统、线程、出错位置和消息。
    pub header: Header,
    /// 各帧，最内层在前。
    pub frames: Vec<StackFrame>,
    /// 缺符号、编号不符等问题；非空时结果不完整。
    pub problems: Vec<String>,
}

/// 崩溃报告开头的字段；报告里没有的为 `None`。
#[derive(Clone, Debug, Default)]
pub struct Header {
    /// 构建标记。
    pub build: Option<String>,
    /// 操作系统。
    pub os: Option<String>,
    /// 出事的线程。
    pub thread: Option<String>,
    /// 源码里的出错位置（编译进程序的，不靠符号）。
    pub location: Option<String>,
    /// 出错消息。
    pub message: Option<String>,
}

impl Header {
    pub(crate) fn parse(report: &str) -> Self {
        let field = |key: &str| {
            report
                .lines()
                .take_while(|l| !l.starts_with("--- Backtrace"))
                .find_map(|l| l.strip_prefix(key)?.strip_prefix(": "))
                .map(str::to_owned)
        };
        Header {
            build: field("commit"),
            os: field("os"),
            thread: field("thread"),
            location: field("location"),
            message: field("message"),
        }
    }
}

/// 还原 `report` 里的地址；`source` 给出仓库目录时附上源码。报告没有地址节时返回 `None`。
///
/// 栈里记的是返回地址，查的是它前一个字节，这样落在调用那一行而不是下一行。
pub fn symbolize(report: &str, dir: &SymbolDir, source: Option<&Path>) -> Option<Stack> {
    let capture = Capture::parse(report)?;
    let mut problems = Vec::new();
    let mut found: Vec<Vec<Location>> = vec![Vec::new(); capture.frames.len()];
    for (index, module) in capture.modules.iter().enumerate() {
        let at: Vec<usize> = (0..capture.frames.len())
            .filter(|i| capture.frames[*i].module == Some(index))
            .collect();
        let offsets: Vec<u64> = at
            .iter()
            .map(|i| capture.frames[*i].offset.saturating_sub(1))
            .collect();
        let resolved = dir
            .open(&module.name, module.id.as_deref())
            .and_then(|s: Symbols| s.resolve(&offsets));
        match resolved {
            Ok(all) => {
                for (i, locations) in at.into_iter().zip(all) {
                    found[i] = locations;
                }
            }
            Err(err) => problems.push(err.to_string()),
        }
    }
    let mut frames = Vec::new();
    for (index, (frame, locations)) in capture.frames.iter().zip(found).enumerate() {
        let module = frame
            .module
            .and_then(|m| capture.modules.get(m))
            .map_or("?", |m| m.name.as_str());
        let bare = StackFrame {
            index,
            module: module.into(),
            offset: frame.offset,
            location: None,
            inline: false,
            source: None,
        };
        if locations.is_empty() {
            frames.push(bare);
            continue;
        }
        let depth = locations.len();
        for (level, location) in locations.into_iter().enumerate() {
            let source =
                source.and_then(|root| excerpt(root, location.file.as_deref()?, location.line?));
            frames.push(StackFrame {
                inline: level + 1 < depth,
                location: Some(location),
                source,
                ..bare.clone()
            });
        }
    }
    Some(Stack {
        header: Header::parse(report),
        frames,
        problems,
    })
}
