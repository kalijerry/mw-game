//! 光束中继与分流镜页：朝向、接到哪、透镜；按钮换朝向。

use super::{SiteAction, SitePage, SiteValue};
use mw_mod_magic::{BeamKind, BeamView, BEAM_BLOCKS, BEAM_ID};
use mw_runtime::sites::power_link::Conducts;
use mw_runtime::sites::SiteViews;
use mw_runtime::{BlockPos, Coord, World};

const DIRS: [&str; 6] = [
    "beam_east",
    "beam_west",
    "beam_up",
    "beam_down",
    "beam_south",
    "beam_north",
];

pub(super) fn is_block(block: &str) -> bool {
    BEAM_BLOCKS.iter().any(|(b, _)| *b == block)
}

pub(super) fn describe(sim: &World, [x, y, z]: [Coord; 3]) -> Option<SitePage> {
    let (_, views) = sim.snapshot::<SiteViews<BeamView>>()?;
    views.get(&BlockPos::new(x, y, z)).map(|v| page(v))
}

fn page(view: &BeamView) -> SitePage {
    let dir = DIRS[usize::from(view.dir) % 6];
    let hop = view.hop();
    let link = if hop.outputs.is_empty() {
        SiteValue::Key("beam_open".into())
    } else {
        let spans: Vec<String> = hop.outputs.iter().map(|o| o.1.to_string()).collect();
        SiteValue::Text(spans.join(" / "))
    };
    let lens = if view.lens {
        "beam_lens_in"
    } else {
        "beam_lens_none"
    };
    let mut rows = vec![
        ("beam_dir".into(), SiteValue::Key(dir.into())),
        ("beam_link".into(), link),
        ("beam_lens".into(), SiteValue::Key(lens.into())),
    ];
    if view.kind == BeamKind::Detector {
        let level = SiteValue::Text(view.signal.to_string());
        rows.push(("beam_signal".into(), level));
    }
    let mut actions = vec![SiteAction {
        key: "beam_turn".into(),
        target: BEAM_ID.into(),
        op: "turn".into(),
        args: "".into(),
    }];
    if !view.lens {
        actions.push(SiteAction {
            key: "put:beam_lens_long:1".into(),
            target: "".into(),
            op: "".into(),
            args: "".into(),
        });
    }
    SitePage {
        kind: "beam".into(),
        rows,
        actions,
    }
}
