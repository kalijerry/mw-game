//! `mw-diag/1` 文本：一行一条“记录类型 键=值”，结论在前，有长度上限。
//! 写法见总单 #3843；公共部分日后换用 `mw-optrace` 的实现。

use crate::stack::{Stack, StackFrame};
use std::fmt::Write as _;

const MAX_LINES: usize = 200;
const MAX_BYTES: usize = 16 * 1024;

/// 含空格、引号或为空的值加双引号；换行压成空格。
fn value(text: &str) -> String {
    let flat = text.replace(['\r', '\n'], " ");
    if flat.is_empty() || flat.contains([' ', '"', '=']) {
        format!("\"{}\"", flat.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        flat
    }
}

/// 去掉编译机的目录前缀：仓库里的从顶层目录起，依赖库从库名起。认不出的只留文件名。
fn short_path(path: &str) -> String {
    let path = path.replace('\\', "/");
    if let Some((_, rest)) = path.split_once("/registry/src/") {
        return rest.split_once('/').map_or(rest, |(_, r)| r).to_owned();
    }
    if let Some((_, rest)) = path.split_once("/rustc/") {
        return rest.split_once('/').map_or(rest, |(_, r)| r).to_owned();
    }
    let top = ["/crates/", "/client/", "/network/", "/apps/"]
        .iter()
        .filter_map(|dir| path.find(dir))
        .min();
    match top {
        Some(at) => path[at + 1..].to_owned(),
        None => path.rsplit('/').next().unwrap_or_default().to_owned(),
    }
}

/// 出事的那一行：跳过抓栈和 panic 自身的帧之后，第一个有源码位置的帧。
fn culprit(frames: &[StackFrame]) -> Option<&StackFrame> {
    let inside_panic = |f: &StackFrame| {
        f.location
            .as_ref()
            .and_then(|l| l.function.as_deref())
            .is_some_and(|n| {
                n.contains("panicking::")
                    || n.contains("rust_begin_unwind")
                    || n.contains("begin_panic")
            })
    };
    let after = frames.iter().rposition(inside_panic).map_or(0, |i| i + 1);
    frames[after..].iter().find(|f| {
        f.location
            .as_ref()
            .and_then(|l| l.file.as_deref())
            .is_some_and(|p| {
                let p = short_path(p);
                ["crates/", "client/", "network/", "apps/"]
                    .iter()
                    .any(|top| p.starts_with(top))
            })
    })
}

fn frame_lines(frame: &StackFrame, with_source: bool) -> Vec<String> {
    let mut line = format!(
        "frame i={} module={} offset={:#x}",
        frame.index,
        value(&frame.module),
        frame.offset
    );
    match &frame.location {
        None => line.push_str(" no_data reason=\"没有这一帧的符号\""),
        Some(place) => {
            if let Some(name) = &place.function {
                let _ = write!(line, " function={}", value(name));
            }
            if let Some(file) = &place.file {
                let _ = write!(line, " file={}", value(&short_path(file)));
            }
            if let Some(number) = place.line {
                let _ = write!(line, " line={number}");
            }
            let inline = if frame.inline { "yes" } else { "no" };
            let _ = write!(line, " inline={inline}");
        }
    }
    let mut out = vec![line];
    for source in frame
        .source
        .iter()
        .filter(|_| with_source)
        .flat_map(|s| s.lines())
    {
        let current = source.starts_with('>');
        if let Some((number, text)) = source.get(1..).and_then(|s| s.split_once(" | ")) {
            let cur = if current { "yes" } else { "no" };
            out.push(format!(
                "src line={} cur={cur} text={}",
                number.trim(),
                value(text)
            ));
        }
    }
    out
}

impl Stack {
    /// 写成 `mw-diag/1` 文本，默认不超过 200 行和 16 KiB。
    pub fn text(&self) -> String {
        let h = &self.header;
        let field = |v: &Option<String>| v.as_deref().map_or("unknown".into(), value);
        let mut lines = vec![
            format!("mw-diag/1 build={} os={}", field(&h.build), field(&h.os)),
            "== summary ==".into(),
        ];
        let culprit = culprit(&self.frames);
        let mut finding = format!(
            "finding severity=high code=crash basis=measured thread={} location={} message={}",
            field(&h.thread),
            h.location
                .as_deref()
                .map_or("unknown".into(), |l| value(&short_path(l))),
            field(&h.message),
        );
        if let Some(frame) = culprit {
            let _ = write!(finding, " see=frame:{}", frame.index);
        }
        lines.push(finding);
        for problem in &self.problems {
            lines.push(format!("no_data reason={}", value(problem)));
        }
        lines.push("== stack ==".into());
        let mut bytes: usize = lines.iter().map(|l| l.len() + 1).sum();
        let mut shown = 0;
        for frame in &self.frames {
            // 源码只附在出事的那一帧，其余一帧一行，栈能完整放下。
            let with_source = culprit.is_some_and(|c| std::ptr::eq(c, frame));
            let block = frame_lines(frame, with_source);
            let size: usize = block.iter().map(|l| l.len() + 1).sum();
            if lines.len() + block.len() >= MAX_LINES || bytes + size + 128 > MAX_BYTES {
                break;
            }
            bytes += size;
            shown += 1;
            lines.extend(block);
        }
        if shown < self.frames.len() {
            lines.push(format!(
                "truncated shown={shown} total={} next=\"加 --all\"",
                self.frames.len()
            ));
        }
        lines.join("\n") + "\n"
    }

    /// 不设上限的全部帧。
    pub fn all_frames(&self) -> String {
        self.frames
            .iter()
            .flat_map(|f| frame_lines(f, true))
            .map(|l| l + "\n")
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_and_paths() {
        assert_eq!(value("a b\n\"c\""), r#""a b \"c\"""#);
        assert_eq!(
            short_path(r"D:\a\mw-game\mw-game\client\desktop\src\lib.rs"),
            "client/desktop/src/lib.rs"
        );
        assert_eq!(
            short_path("/home/u/.cargo/registry/src/idx/wgpu-1/src/a.rs"),
            "wgpu-1/src/a.rs"
        );
        assert_eq!(short_path("/opt/x/y.c"), "y.c");
    }
}
