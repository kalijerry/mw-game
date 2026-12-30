//! 联机页面的状态和文本导出。

use crate::live::Live;
use mw_optrace::text::{Header, Limits, Redactor};
use mw_optrace::{report, Capture, Query};
use mw_trace_model::ops::{rows, Filter, Row};

pub struct Ops {
    pub capture: Capture,
    pub rows: Vec<Row>,
    pub filter: Filter,
    /// 选中的行，[`Self::rows`] 的下标。
    pub picked: Option<usize>,
    /// 剪贴板，和实时页共用同一套写法。
    pub clip: Live,
}

impl Ops {
    /// 打开时选中第一次失败的操作，没有失败就选最慢的。
    pub fn new(capture: Capture) -> Self {
        let rows = rows(&capture);
        let slowest = || (0..rows.len()).max_by_key(|&i| rows[i].measured_total_us());
        let picked = rows.iter().position(Row::failed).or_else(slowest);
        Self {
            capture,
            rows,
            filter: Filter::default(),
            picked,
            clip: Live::default(),
        }
    }

    /// 把整份记录的文本放进剪贴板。
    pub fn copy(&mut self) {
        self.clip.update(text(&self.capture, &[]));
        self.clip.copy();
    }
}

/// 同一份记录的 `mw-diag/1` 文本。`filters` 是 `键=值`。
pub fn text(capture: &Capture, filters: &[String]) -> Result<String, String> {
    let mut query = Query::default();
    for f in filters {
        let (k, v) = f
            .split_once('=')
            .ok_or("筛选写成 键=值，如 result=refused")?;
        query.filters.push((k.to_owned(), v.to_owned()));
    }
    let header = Header {
        remote: true,
        ..Header::default()
    };
    let out = report(capture, header, &query);
    Ok(out.render(&Limits::default(), &Redactor::local(Vec::new())))
}
