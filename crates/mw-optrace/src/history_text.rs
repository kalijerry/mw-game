//! 把 [`InspectSnapshot`] 渲染为统一 `mw-diag/1` 文本。

use crate::history::{ChangeCause, ChangeRecord, HistoryTarget, InspectSnapshot};
use crate::text::{pos as fmt_pos_f64, Header, Line, Report};

fn format_mm(mm: [i64; 3]) -> String {
    fmt_pos_f64(mm.map(|v| v as f64 / 1000.0))
}

fn matches_filters(rec: &ChangeRecord, filters: &[(String, String)]) -> bool {
    filters.iter().all(|(k, v)| match k.as_str() {
        "cause" => rec.cause.code() == v,
        "target" => rec.target.kind_code() == v,
        _ => true,
    })
}

/// 生成包含 `== summary ==`、`== inspect ==` 与 `== history ==` 的 `mw-diag/1` 报告。
pub fn report(snap: &InspectSnapshot, header: Header, filters: &[(String, String)]) -> Report {
    let mut out = Report::new(header);
    let mut sum = Line::new("finding")
        .field("severity", "info")
        .field("code", "inspect_ok")
        .field("target", snap.target.kind_code())
        .field("history", snap.history.len())
        .field("basis", "measured");
    if let Some(p) = snap.target.pos_text() {
        sum = sum.field("pos", p);
    }
    match snap.target {
        HistoryTarget::Entity(id) | HistoryTarget::Drop(id) => {
            sum = sum.field("id", id);
        }
        HistoryTarget::Block(_) => {}
    }
    out.summary(sum);

    append_sections(snap, filters, &mut out);
    out
}

/// 将检查与改动来源分节追加到已有报告（供桌面探针 `diag` 复用）。
pub fn append_sections(snap: &InspectSnapshot, filters: &[(String, String)], out: &mut Report) {
    match snap.target {
        HistoryTarget::Block(p) => {
            let mut line = Line::new("block")
                .field("pos", format!("({},{},{})", p[0], p[1], p[2]))
                .field("game_ms", format!("{}ms", snap.game_ms));
            for (k, v) in &snap.state_lines {
                line = line.field(leak_key(k), v);
            }
            out.push("inspect", line.field("basis", "measured"));
        }
        HistoryTarget::Entity(id) => {
            if let Some(m) = &snap.mob {
                let mut line = Line::new("mob")
                    .field("id", m.id)
                    .field("kind", &m.kind)
                    .field("pos", format_mm(m.pos_mm))
                    .maybe("hp", m.hp)
                    .maybe("max_hp", m.max_hp)
                    .maybe("cooldown", m.cooldown_left_ms.map(|ms| format!("{ms}ms")))
                    .maybe("target", m.target.as_deref())
                    .field("down", m.down)
                    .field("hurt_seq", m.hurt_seq)
                    .field("game_ms", format!("{}ms", snap.game_ms));
                for (k, v) in &m.extra {
                    line = line.field(leak_key(k), v);
                }
                out.push("inspect", line.field("basis", "measured"));
            } else {
                out.push(
                    "inspect",
                    Line::new("mob")
                        .field("id", id)
                        .field("no_data", "true")
                        .field("reason", "entity_not_found"),
                );
            }
        }
        HistoryTarget::Drop(id) => {
            if let Some(d) = &snap.drop {
                let line = Line::new("drop")
                    .field("id", d.id)
                    .field("item", &d.item_name)
                    .field("item_id", d.item)
                    .field("count", d.count)
                    .field("pos", format_mm(d.pos_mm))
                    .field("age", format!("{}ms", d.age_ms))
                    .field("pickup_delay", format!("{}ms", d.pickup_delay_ms))
                    .field("game_ms", format!("{}ms", snap.game_ms))
                    .field("basis", "measured");
                out.push("inspect", line);
            } else {
                out.push(
                    "inspect",
                    Line::new("drop")
                        .field("id", id)
                        .field("no_data", "true")
                        .field("reason", "drop_not_found"),
                );
            }
        }
    }

    let kept: Vec<_> = snap
        .history
        .iter()
        .filter(|r| matches_filters(r, filters))
        .collect();
    if kept.is_empty() {
        out.push("history", Line::no_data("change", "no_change_records"));
        return;
    }
    for rec in kept {
        let mut line = Line::new("change")
            .field("seq", rec.seq)
            .field("t", format!("{}ms", rec.game_ms))
            .field("cause", rec.cause.code())
            .field("target", rec.target.kind_code());
        match rec.target {
            HistoryTarget::Block(p) => {
                line = line.field("pos", format!("({},{},{})", p[0], p[1], p[2]));
            }
            HistoryTarget::Entity(id) | HistoryTarget::Drop(id) => {
                line = line.field("id", id);
            }
        }
        match &rec.cause {
            ChangeCause::Player { player, op } => {
                line = line.field("player", format!("p{player}")).field("op", op);
            }
            ChangeCause::Machine { pos, kind } => {
                line = line
                    .field("from", format!("({},{},{})", pos[0], pos[1], pos[2]))
                    .field("action", kind);
            }
            ChangeCause::Blast { owner } => {
                let who = if *owner == 0 {
                    "signal".to_owned()
                } else {
                    format!("p{owner}")
                };
                line = line.field("owner", who);
            }
            ChangeCause::Fluid | ChangeCause::Physics => {}
            ChangeCause::System { tag } => {
                line = line.field("tag", tag);
            }
        }
        if !rec.detail.is_empty() {
            line = line.field("detail", &rec.detail);
        }
        out.push("history", line.field("basis", "measured"));
    }
}

/// 常见检查字段名转为 `'static str`（避免为未知自定义键做泄漏分配）。
fn leak_key(key: &str) -> &'static str {
    match key {
        "id" | "block" => "id",
        "chunk_rev" => "chunk_rev",
        "machine" => "machine",
        "state" => "state",
        "power" => "power",
        "progress" => "progress",
        "fluid" => "fluid",
        "reason" => "reason",
        "owner" => "owner",
        "note" => "note",
        "name" => "name",
        _ => "extra",
    }
}
