//! 超限件发运场的页面：发哪一件、拆几段、走到哪了；发不出去时说清缺什么、卡在哪一格。
//!
//! 按钮键就是要发的设置文本（`hjob:<号>`、`hparts:<段>`），客户端原样发给发运场。

use super::{SiteAction, SitePage, SiteValue};
use mw_mod_haul::{LiftRefusal, Limit, Stall, YardView, JOBS, MAX_PARTS};

/// 发运场的方块名。
const YARD: &str = "base:haul_yard";

pub(super) fn is_block(block: &str) -> bool {
    mw_world::glow::base_name(block) == YARD
}

fn button(prefix: &str, n: u8) -> SiteAction {
    SiteAction {
        key: format!("{prefix}:{n}").into(),
        target: "".into(),
        op: "".into(),
        args: "".into(),
    }
}

fn limit_key(limit: Limit) -> &'static str {
    match limit {
        Limit::TooLong => "haul_too_long",
        Limit::TooHeavy => "haul_too_heavy",
        Limit::WrongMode => "haul_no_route",
        Limit::Width => "haul_too_narrow",
        Limit::Clearance => "haul_too_low",
        Limit::Bend => "haul_bend",
        Limit::Bridge => "haul_bridge",
    }
}

/// 发运场页面。带物品名的行，键是 `前缀:物品键`，客户端换成玩家看的名字。
pub fn haul_page(view: &YardView) -> SitePage {
    let text = SiteValue::Text;
    let key = |k: &str| SiteValue::Key(k.to_owned().into());
    let mut rows: Vec<(std::borrow::Cow<'static, str>, SiteValue)> = Vec::new();
    let mut row = |k: String, v: SiteValue| rows.push((k.into(), v));
    let job = &JOBS[usize::from(view.run.map_or(view.job, |r| r.job))];
    match (view.run, view.stall) {
        (Some(run), None) => {
            row("haul_state".into(), key("haul_on_way"));
            let done = run.elapsed * 100 / run.total.max(1);
            row("haul_progress".into(), text(done.to_string()));
        }
        (_, Some(stall)) => {
            let reason = match stall {
                Stall::Material(item) => {
                    row(format!("haul_need:{item}"), text(String::new()));
                    "haul_no_material"
                }
                Stall::NoCarrier => "haul_no_carrier",
                Stall::NoCradle(n) => {
                    row("haul_cradles".into(), text(n.to_string()));
                    "haul_no_cradle"
                }
                Stall::NoRoute => "haul_no_route",
                Stall::Blocked(why, at) => {
                    row("haul_needs".into(), text(why.need.to_string()));
                    row("haul_has".into(), text(why.have.to_string()));
                    if let Some(p) = at {
                        row(
                            "haul_where".into(),
                            text(format!("{} {} {}", p[0], p[1], p[2])),
                        );
                    }
                    limit_key(why.limit)
                }
                Stall::Lift(LiftRefusal::NoCrane | LiftRefusal::OutOfReach(_)) => "haul_no_crane",
                Stall::Lift(LiftRefusal::Overload { need, have }) => {
                    row("haul_needs".into(), text(need.to_string()));
                    row("haul_has".into(), text(have.to_string()));
                    "haul_overload"
                }
                Stall::Lift(LiftRefusal::TooMany) => "haul_overload",
                Stall::NoJig(need, have) => {
                    row("haul_needs".into(), text(need.to_string()));
                    row("haul_has".into(), text(have.to_string()));
                    "haul_no_jig"
                }
                Stall::PadBusy => "haul_pad_busy",
                Stall::OutputFull => "haul_output_full",
            };
            row("haul_state".into(), key(reason));
        }
        (None, None) => row("haul_state".into(), key("haul_idle")),
    }
    row("haul_job".into(), key(&format!("haul_job_{}", job.key)));
    let piece = job.piece;
    let size = format!("{}×{}×{}", piece.length, piece.width, piece.height);
    row("haul_size".into(), text(size));
    row("haul_tonnes".into(), text(piece.tonnes.to_string()));
    let parts = view.run.map_or(u32::from(view.parts), |r| r.parts);
    row("haul_parts".into(), text(parts.to_string()));
    let mut actions = Vec::new();
    if view.run.is_none() {
        let others = (0..JOBS.len() as u8).filter(|&n| n != view.job);
        actions.extend(others.map(|n| button("hjob", n)));
        let near = [view.parts.wrapping_sub(1), view.parts + 1];
        let near = near
            .into_iter()
            .filter(|&n| n >= 1 && u32::from(n) <= MAX_PARTS);
        actions.extend(near.map(|n| button("hparts", n)));
    }
    SitePage {
        kind: "haul".into(),
        rows,
        actions,
    }
}
