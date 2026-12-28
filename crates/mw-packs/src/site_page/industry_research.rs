//! 工业研究看板页：进行中的研究、缺哪件样品、已完成的研究。

use super::{SitePage, SiteValue};
use mw_mod_research::ResearchSnapshot;
use mw_runtime::{Coord, World};

pub(super) fn describe(sim: &World, pos: [Coord; 3]) -> Option<SitePage> {
    let (_, view) = sim.snapshot::<ResearchSnapshot>()?;
    view.terminals.binary_search(&pos).ok()?;
    // 一项一行：挤成一行会被窗口截断，看不到要放什么样品。
    let mut rows = Vec::new();
    let mut add = |key: &'static str, parts: Vec<String>| {
        if parts.is_empty() {
            rows.push((key.into(), SiteValue::Key("empty".into())));
        }
        for text in parts {
            rows.push((key.into(), SiteValue::Text(text)));
        }
    };
    let jobs = view
        .active_jobs
        .iter()
        .zip(&view.active_names)
        .map(|(job, (name, cost))| {
            // 进度是千分算力点，总量是算力点。
            let percent = job.progress_milli / cost.saturating_mul(10).max(1);
            format!("{name} {percent}%")
        })
        .collect();
    add("ir_job", jobs);
    let wanted = view
        .wanted
        .iter()
        .map(|w| {
            let sample = mw_content::shard_names::zh_name(&w.sample).unwrap_or(&w.sample);
            format!("{}（放入{sample}，研究台 {} 档起）", w.name, w.tier)
        })
        .collect();
    add("ir_next", wanted);
    add("ir_done", view.done_names.clone());
    Some(SitePage {
        kind: "industry_research".into(),
        rows,
        actions: Vec::new(),
    })
}
