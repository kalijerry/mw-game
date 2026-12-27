//! 谐工作台共用的查询与投料入口。
use super::{SiteAction, SitePage, SiteValue};
use mw_mod_magic::net_lab::{Lab, FEED, ID, PARTS};
use mw_runtime::sites::{world_link::Stocked, SiteViews};
use mw_runtime::{BlockPos, Coord, World};
pub(super) fn describe(sim: &World, [x, y, z]: [Coord; 3]) -> Option<SitePage> {
    let (_, views) = sim.snapshot::<SiteViews<Lab>>()?;
    let s = views.get(&BlockPos::new(x, y, z))?;
    let (tool, raw, out) = s.recipe();
    let (installed, closed, tripped) = s.flags();
    let [a, b, n, cap] = s.levels();
    let mut rows = vec![
        (
            (if installed {
                "lab_installed"
            } else {
                "lab_tool"
            })
            .into(),
            SiteValue::Item(tool.into()),
        ),
        ("lab_raw".into(), SiteValue::Item(raw.into())),
        ("lab_out".into(), SiteValue::Item(out.into())),
        (
            "lab_levels".into(),
            SiteValue::Text(format!("{a} / {b} / {n} / {cap}")),
        ),
    ];
    for (show, key) in [(closed, "lab_closed"), (tripped, "lab_tripped")] {
        if show {
            rows.push((key.into(), SiteValue::Text(a.abs_diff(b).to_string())))
        }
    }
    for &part in PARTS {
        if s.has(part) {
            rows.push(("lab_part".into(), SiteValue::Item(part.into())));
        }
    }
    let choose = !installed && n == 0 && s.stock().is_empty();
    let mut actions = vec![];
    for (enabled, op) in [
        (installed && n == 0 && s.stock().is_empty(), "eject"),
        (choose, "next"),
        (choose, "prev"),
        (choose, "skip"),
        (s.has("essence_valve"), "valve"),
        (s.has("beam_sink") && a != b, "dump"),
    ] {
        if enabled {
            actions.push(SiteAction {
                key: format!("lab_{op}").into(),
                target: ID.into(),
                op: op.into(),
                args: "".into(),
            })
        }
    }
    for k in [tool, raw]
        .into_iter()
        .chain(FEED)
        .chain(PARTS.iter().copied())
    {
        if s.accepts(k) > 0 {
            actions.push(SiteAction {
                key: format!("put:{k}:1").into(),
                target: "".into(),
                op: "".into(),
                args: "".into(),
            })
        }
    }
    Some(SitePage {
        kind: "essence_lab".into(),
        rows,
        actions,
    })
}
