//! 改装舱站点页：显示槽位占用、五种谐质缓存及四个改装项目的装卸按钮。

use super::{SiteAction, SitePage, SiteValue};
use mw_mod_magic::{
    AugmentPodView, AUGMENT_BLOCK, AUGMENT_ESSENCES, AUGMENT_ESSENCE_CAP, AUGMENT_ID, AUGMENT_SLOTS,
};
use mw_runtime::sites::SiteViews;
use mw_runtime::{BlockPos, Coord, World};

pub(super) fn is_block(block: &str) -> bool {
    block == AUGMENT_BLOCK
}

pub(super) fn describe(sim: &World, [x, y, z]: [Coord; 3]) -> Option<SitePage> {
    let (_, views) = sim.snapshot::<SiteViews<AugmentPodView>>()?;
    let view = views.get(&BlockPos::new(x, y, z))?;
    let mut rows = vec![(
        "augment_slots".into(),
        SiteValue::Text(format!("{} / {AUGMENT_SLOTS}", view.used_slots())),
    )];
    for (essence, amount) in AUGMENT_ESSENCES.into_iter().zip(view.stock) {
        rows.push((
            format!("augment_{essence}").into(),
            SiteValue::Text(format!("{amount} / {AUGMENT_ESSENCE_CAP}")),
        ));
    }
    let mut actions = Vec::new();
    for (key, _, installed) in view.slot_states() {
        let state = if installed {
            "augment_on"
        } else {
            "augment_off"
        };
        rows.push((
            format!("augment_{key}").into(),
            SiteValue::Key(state.into()),
        ));
        let (act_key, op) = if installed {
            (format!("augment_remove_{key}"), "remove")
        } else {
            (format!("augment_install_{key}"), "install")
        };
        actions.push(SiteAction {
            key: act_key.into(),
            target: AUGMENT_ID.into(),
            op: op.into(),
            args: key.into(),
        });
    }
    Some(SitePage {
        kind: "augment_pod".into(),
        rows,
        actions,
    })
}
