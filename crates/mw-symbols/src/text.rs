//! 崩溃栈写成 `mw-diag/1` 文本，公共写法用 `mw-optrace` 的实现。

use crate::stack::{Stack, StackFrame};
use mw_optrace::text::{Header, Limits, Line, Redactor, Report};

/// 去掉编译机的目录前缀：仓库里的从顶层目录起，依赖库从库名起。认不出的只留文件名。
pub(crate) fn short_path(path: &str) -> String {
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

/// [`crate::excerpt`] 给出的几行源码拆成 `src` 记录。
pub(crate) fn source_lines(excerpt: &str) -> impl Iterator<Item = Line> + '_ {
    excerpt.lines().filter_map(|source| {
        let (number, text) = source.get(1..)?.split_once(" | ")?;
        let cur = if source.starts_with('>') { "yes" } else { "no" };
        Some(
            Line::new("src")
                .field("line", number.trim())
                .field("cur", cur)
                .field("text", text),
        )
    })
}

/// 出事的那一行：跳过抓栈和 panic 自身的帧之后，第一个落在本仓库里的帧。
fn culprit(frames: &[StackFrame]) -> Option<&StackFrame> {
    let inside_panic = |f: &StackFrame| {
        f.location
            .as_ref()
            .and_then(|l| l.function.as_deref())
            .is_some_and(|n| {
                // 调用方一侧的 catch_unwind 也在 panicking 模块里，不算。
                if n.contains("catch_unwind") {
                    return false;
                }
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
                    // 抓栈本身的帧不算出事的地方。
                    && !p.starts_with("crates/mw-stack/")
            })
    })
}

fn frame_line(frame: &StackFrame) -> Line {
    let line = Line::new("frame")
        .field("i", frame.index)
        .field("module", &frame.module)
        .field("offset", format!("{:#x}", frame.offset));
    let Some(place) = &frame.location else {
        return line
            .field("no_data", "true")
            .field("reason", "没有这一帧的符号");
    };
    line.maybe("function", place.function.as_ref())
        .maybe("file", place.file.as_deref().map(short_path))
        .maybe("line", place.line)
        .field("inline", if frame.inline { "yes" } else { "no" })
}

impl Stack {
    fn report(&self) -> Report {
        let h = &self.header;
        let mut report = Report::new(Header {
            build: h.build.clone().unwrap_or_default(),
            os: h.os.clone().unwrap_or_default(),
            ..Header::default()
        });
        let culprit = culprit(&self.frames);
        report.summary(
            Line::new("finding")
                .field("severity", "high")
                .field("code", "crash")
                .field("basis", "measured")
                .maybe("thread", h.thread.as_ref())
                .maybe("location", h.location.as_deref().map(short_path))
                .maybe("message", h.message.as_ref())
                .maybe("see", culprit.map(|f| format!("frame:{}", f.index))),
        );
        for problem in &self.problems {
            report.summary(Line::new("warning").field("reason", problem));
        }
        for frame in &self.frames {
            let here = culprit.is_some_and(|c| std::ptr::eq(c, frame));
            let line = frame_line(frame);
            report.push("stack", if here { line.important() } else { line });
            // 源码只附在出事的那一帧，其余一帧一行，栈能完整放下。
            for source in frame.source.iter().filter(|_| here) {
                for line in source_lines(source) {
                    report.push("stack", line.important());
                }
            }
        }
        report
    }

    /// 写成 `mw-diag/1` 文本，默认不超过 200 行和 16 KiB。
    pub fn text(&self) -> String {
        let limits = Limits {
            next: "加 --all".into(),
            ..Limits::default()
        };
        self.report().render(&limits, &Redactor::local(Vec::new()))
    }

    /// 不设上限的全部内容。
    pub fn all_frames(&self) -> String {
        let limits = Limits {
            lines: usize::MAX,
            bytes: usize::MAX,
            ..Limits::default()
        };
        self.report().render(&limits, &Redactor::local(Vec::new()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_lose_build_machine_prefix() {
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
