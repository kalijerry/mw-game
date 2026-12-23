//! 一份报告：文件头、摘要、分节和截断。

use super::{quoted, secs, Line, Redactor};

/// 摘要最多几行。
pub const SUMMARY_LINES: usize = 20;

/// 文件头。不知道的项留空，写成 `unknown`。
#[derive(Clone, Debug, Default)]
pub struct Header {
    /// 版本或提交号。
    pub build: String,
    /// 操作系统。
    pub os: String,
    /// 显卡。
    pub gpu: String,
    /// 连的是远端服务端。
    pub remote: bool,
    /// 记录起点（[`super::utc`]）。
    pub start_utc: String,
    /// 覆盖时长（微秒）。
    pub span_us: u64,
}

/// 默认最多 200 行且不超过 16 KiB。
#[derive(Clone, Debug)]
pub struct Limits {
    /// 全文行数上限。
    pub lines: usize,
    /// 全文字节上限。
    pub bytes: usize,
    /// 截断时告诉读者加什么参数能看到其余部分。
    pub next: String,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            lines: 200,
            bytes: 16 * 1024,
            next: "--where key=value --from 秒 --to 秒".to_owned(),
        }
    }
}

/// 要导出的内容。
#[derive(Clone, Debug)]
pub struct Report {
    header: Header,
    summary: Vec<Line>,
    sections: Vec<(&'static str, Vec<Line>)>,
}

impl Report {
    /// 空报告。
    pub fn new(header: Header) -> Self {
        Self {
            header,
            summary: Vec::new(),
            sections: Vec::new(),
        }
    }

    /// 给摘要加一行结论。
    pub fn summary(&mut self, line: Line) {
        self.summary.push(line);
    }

    /// 给 `== name ==` 分节加一行；分节按第一次出现的顺序排。
    pub fn push(&mut self, name: &'static str, line: Line) {
        match self.sections.iter_mut().find(|(n, _)| *n == name) {
            Some((_, lines)) => lines.push(line),
            None => self.sections.push((name, vec![line])),
        }
    }

    /// 只留这一节（摘要总是留着）。
    pub fn only_section(&mut self, name: &str) {
        self.sections.retain(|(n, _)| *n == name);
    }

    /// 只留分节里 `key` 等于 `value` 的记录。
    pub fn only_where(&mut self, key: &str, value: &str) {
        for (_, lines) in &mut self.sections {
            lines.retain(|l| l.get(key) == Some(value));
        }
    }

    /// 写成文本。
    pub fn render(&self, limits: &Limits, redactor: &Redactor) -> String {
        let h = &self.header;
        let known = |v: &str| quoted(if v.is_empty() { "unknown" } else { v });
        let head = format!(
            "mw-diag/1 build={} os={} gpu={} mode={} start_utc={} span={}\n",
            known(&h.build),
            known(&h.os),
            known(&h.gpu),
            if h.remote { "remote" } else { "local" },
            known(&h.start_utc),
            secs(h.span_us),
        );
        let summary: Vec<String> = std::iter::once("== summary ==".to_owned())
            .chain(
                self.summary
                    .iter()
                    .take(SUMMARY_LINES)
                    .map(|l| l.render(redactor)),
            )
            .collect();
        let total: usize =
            self.sections.iter().map(|(_, l)| l.len()).sum::<usize>() + self.summary.len();
        let tail_room = 40 + limits.next.len();
        let mut lines = 1 + summary.len() + 1;
        let mut bytes = head.len() + summary.iter().map(|s| s.len() + 1).sum::<usize>() + tail_room;
        let mut chosen: Vec<Vec<Option<String>>> = self
            .sections
            .iter()
            .map(|(_, l)| vec![None; l.len()])
            .collect();
        // 先放失败和异常的，再按原顺序填其余的。
        for important in [true, false] {
            for (s, (name, list)) in self.sections.iter().enumerate() {
                for (i, line) in list.iter().enumerate() {
                    if line.is_important() != important {
                        continue;
                    }
                    let text = line.render(redactor);
                    let title = chosen[s].iter().all(Option::is_none);
                    let need_lines = 1 + usize::from(title);
                    let need_bytes = text.len() + 1 + if title { name.len() + 7 } else { 0 };
                    if lines + need_lines <= limits.lines && bytes + need_bytes <= limits.bytes {
                        lines += need_lines;
                        bytes += need_bytes;
                        chosen[s][i] = Some(text);
                    }
                }
            }
        }
        let mut out = head;
        for line in &summary {
            out.push_str(line);
            out.push('\n');
        }
        let mut shown = summary.len() - 1;
        for ((name, _), picked) in self.sections.iter().zip(chosen) {
            let mut picked = picked.into_iter().flatten().peekable();
            if picked.peek().is_some() {
                out.push_str(&format!("== {name} ==\n"));
            }
            for line in picked {
                shown += 1;
                out.push_str(&line);
                out.push('\n');
            }
        }
        if shown < total {
            out.push_str(&format!(
                "truncated shown={shown} total={total} next={}\n",
                quoted(&limits.next)
            ));
        }
        out
    }
}
