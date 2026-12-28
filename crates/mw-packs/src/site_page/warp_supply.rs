//! 跃迁门页面上的供货节拍：下一件缺什么、哪几条专用线供，堆场里在等几件。

use super::{SitePage, SiteValue};
use mw_mod_endgame_site::{next_needed, SectorKind, Side, WarpGateReading};

/// 主页要看的两行紧跟在状态后面；堆场件数进读数页。
pub(super) fn rows(p: &mut SitePage, r: &WarpGateReading) {
    if r.activated_at_ms.is_some() {
        return;
    }
    if let Some((side, kind)) = next_needed(&r.ring, r.waiting) {
        let side = Side::key(side).trim_start_matches("warp_");
        let kind = name(kind);
        let next = (
            format!("warp_next_{side}").into(),
            SiteValue::Key(format!("warp_kind_{kind}").into()),
        );
        let from = SiteValue::Key(format!("warp_from_{kind}").into());
        p.rows.splice(1..1, [next, ("warp_from".into(), from)]);
    }
    let [b, s, c] = r.waiting;
    if b + s + c > 0 {
        let yard = format!("{b} / {s} / {c}");
        p.rows.push(("warp_yard".into(), SiteValue::Text(yard)));
    }
}

fn name(kind: SectorKind) -> &'static str {
    match kind {
        SectorKind::Bearing => "bearing",
        SectorKind::Power => "power",
        SectorKind::Control => "control",
    }
}
