//! `mw-diag/1`：调试器给 AI 读的统一文本。一行一条记录，`记录类型 键=值 键=值`。
//!
//! 各页面只管造 [`Line`]、放进 [`Report`] 的分节；文件头、引号、单位、截断和脱敏在这里做。
//! 约定：键和枚举值用小写英文下划线名；数值带单位（用本模块的 [`ms`]、[`secs`]、[`meters`]
//! 等）；量到的和推断的用 `basis=measured|inferred` 分开；没有数据用 [`Line::no_data`]。
//! 聊天内容、世界种子、令牌和票据不要写进任何字段。
//!
//! ```
//! use mw_optrace::text::{Header, Limits, Line, Redactor, Report};
//! let mut report = Report::new(Header::default());
//! report.summary(Line::new("finding").field("code", "attack_refused").field("count", 7));
//! let text = report.render(&Limits::default(), &Redactor::default());
//! assert!(text.starts_with("mw-diag/1 "));
//! assert!(text.contains("finding code=attack_refused count=7"));
//! ```

mod redact;
mod report;
mod units;

pub use redact::Redactor;
pub use report::{Header, Limits, Report, SUMMARY_LINES};
pub use units::{kib, meters, ms, percent, pos, secs, utc};

/// 一条记录。
#[derive(Clone, Debug)]
pub struct Line {
    kind: &'static str,
    fields: Vec<(&'static str, String)>,
    keep: bool,
}

impl Line {
    /// 记录类型，如 `finding`、`op`。
    pub fn new(kind: &'static str) -> Self {
        Self {
            kind,
            fields: Vec::new(),
            keep: false,
        }
    }

    /// 加一个 `键=值`。含空格、引号的值自动加引号，换行压成空格。
    pub fn field(mut self, key: &'static str, value: impl ToString) -> Self {
        self.fields.push((key, value.to_string()));
        self
    }

    /// 有值才加。
    pub fn maybe(self, key: &'static str, value: Option<impl ToString>) -> Self {
        match value {
            Some(value) => self.field(key, value),
            None => self,
        }
    }

    /// 这条该有数据但没有：写明原因。
    pub fn no_data(kind: &'static str, reason: &str) -> Self {
        Self::new(kind)
            .field("no_data", "true")
            .field("reason", reason)
    }

    /// 失败或异常的记录：超出上限时优先保留。
    pub fn important(mut self) -> Self {
        self.keep = true;
        self
    }

    pub(crate) fn is_important(&self) -> bool {
        self.keep
    }

    /// 某个键的值，筛选用。
    pub fn get(&self, key: &str) -> Option<&str> {
        let found = self.fields.iter().find(|(k, _)| *k == key);
        found.map(|(_, v)| v.as_str())
    }

    pub(crate) fn render(&self, redactor: &Redactor) -> String {
        let mut out = self.kind.to_owned();
        for (key, value) in &self.fields {
            out.push(' ');
            out.push_str(key);
            out.push('=');
            out.push_str(&quoted(&redactor.apply(value)));
        }
        out
    }
}

pub(crate) fn quoted(value: &str) -> String {
    let flat = value.replace(['\n', '\r', '\t'], " ");
    let plain = !flat.is_empty() && !flat.contains([' ', '"', '=']);
    if plain {
        flat
    } else {
        format!("\"{}\"", flat.replace('\\', "\\\\").replace('"', "\\\""))
    }
}
