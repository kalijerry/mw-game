//! 调用栈地址在崩溃报告里的文本格式：写与读放在一处。

use std::fmt::Write as _;

/// 报告里这一节的标题行。
pub const SECTION: &str = "--- Stack Addresses ---";

/// 调用栈涉及的一个程序或动态库。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Module {
    /// 文件名，不含目录。
    pub name: String,
    /// 构建编号，见 [`crate::build_id`]。
    pub id: Option<String>,
}

/// 一帧返回地址。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    /// 所在模块在 [`Capture::modules`] 里的下标；认不出时为 `None`。
    pub module: Option<usize>,
    /// 相对模块加载起点的偏移；认不出模块时是原始地址。
    pub offset: u64,
}

/// 一次抓取的结果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Capture {
    /// 出现过的模块。
    pub modules: Vec<Module>,
    /// 帧，最内层在前。
    pub frames: Vec<Frame>,
}

impl Capture {
    /// 写成报告里的一节，含标题行。
    pub fn section(&self) -> String {
        let mut out = format!("{SECTION}\n");
        for (index, module) in self.modules.iter().enumerate() {
            let id = module.id.as_deref().unwrap_or("-");
            let name = module.name.replace(['\r', '\n'], " ");
            let _ = writeln!(out, "module {index} {id} {name}");
        }
        for frame in &self.frames {
            let module = frame.module.map_or("-".into(), |m| m.to_string());
            let _ = writeln!(out, "frame {module} {:#x}", frame.offset);
        }
        out
    }

    /// 从整份报告里读出最后一个地址节；没有时返回 `None`。认不出的行跳过。
    pub fn parse(report: &str) -> Option<Capture> {
        // 宿主在日志和 panic 文本之后追加实录，前面的自由文本也可能出现同名标题。
        let at = report.rmatch_indices(SECTION).find_map(|(at, _)| {
            ((at == 0 || report[..at].ends_with('\n'))
                && report[at..].lines().next() == Some(SECTION))
            .then_some(at)
        })?;
        let lines = report[at..].lines().skip(1);
        let mut out = Capture::default();
        for line in lines.take_while(|line| !line.starts_with("---")) {
            let mut parts = line.splitn(2, ' ');
            match (parts.next(), parts.next()) {
                (Some("module"), Some(rest)) => {
                    let mut f = rest.splitn(3, ' ');
                    let (index, id, name) = (f.next(), f.next(), f.next());
                    if index.and_then(|i| i.parse().ok()) != Some(out.modules.len()) {
                        continue;
                    }
                    out.modules.push(Module {
                        name: name.unwrap_or_default().into(),
                        id: id.filter(|i| *i != "-").map(Into::into),
                    });
                }
                (Some("frame"), Some(rest)) => {
                    let Some((module, offset)) = rest.split_once(' ') else {
                        continue;
                    };
                    let Some(offset) = offset
                        .strip_prefix("0x")
                        .and_then(|h| u64::from_str_radix(h, 16).ok())
                    else {
                        continue;
                    };
                    out.frames.push(Frame {
                        module: module.parse().ok().filter(|m| *m < out.modules.len()),
                        offset,
                    });
                }
                _ => {}
            }
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn section_round_trips() {
        let capture = Capture {
            modules: vec![Module {
                name: "a b.exe".into(),
                id: None,
            }],
            frames: vec![
                Frame {
                    module: Some(0),
                    offset: 0x1234,
                },
                Frame {
                    module: None,
                    offset: 7,
                },
            ],
        };
        let report = format!("x\n{}--- Recent Logs ---\nframe 0 0x1\n", capture.section());
        assert_eq!(Capture::parse(&report), Some(capture));
        assert_eq!(Capture::parse("没有这一节"), None);
    }
}
