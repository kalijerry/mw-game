//! 一次回复里每辆载具带哪些方块。先给手里只差几格的，整船分段的排在后面，
//! 一艘大船在分段时不耽误旁边的船挨打掉格。
use crate::authority::state::AuthorityState;
use mw_fleet::{BlockUpdate, Have, Room, SpaceKey, VehicleAsk};
use std::collections::BTreeMap;

/// 一辆载具这次的方块部分。
pub(super) struct Update {
    pub revision: u64,
    pub blocks: Option<BlockUpdate>,
    /// 收下这一份后客户端手里是完整的。
    pub whole: bool,
    /// 客户端这一次才第一次拿全。
    pub newcomer: bool,
}

/// `near` 由近到远。
pub(super) fn updates(
    st: &mut AuthorityState,
    ask: &VehicleAsk,
    near: impl Iterator<Item = SpaceKey>,
) -> BTreeMap<SpaceKey, Update> {
    let known: BTreeMap<u32, u64> = ask.known.iter().copied().collect();
    let mut near: Vec<(SpaceKey, Have)> = near
        .map(|key| {
            let partial = ask.loading.iter().find(|l| l.key == key.0);
            let have = match (partial, known.get(&key.0)) {
                (Some(l), _) => Have::Partial {
                    base: l.base,
                    after: l.after,
                },
                (None, Some(&v)) => Have::At(v),
                (None, None) => Have::Nothing,
            };
            (key, have)
        })
        .collect();
    near.sort_by_key(|(_, have)| !matches!(have, Have::At(_)));
    let names = &st.catalog.block_names;
    let name = |id: mw_world::BlockId| names.get(id.0 as usize).cloned().unwrap_or_default();
    let mut room = Room::default();
    let mut out = BTreeMap::new();
    for (key, have) in near {
        let Some((log, space)) = st.dim.decks.craft_log(key) else {
            continue;
        };
        let blocks = log.update(space, have, &mut room, &name);
        let whole = match &blocks {
            Some(BlockUpdate::Page { last, .. }) => *last,
            Some(BlockUpdate::Changes { .. }) => true,
            None => matches!(have, Have::At(_)),
        };
        let newcomer = whole && !known.contains_key(&key.0);
        let revision = log.revision();
        out.insert(
            key,
            Update {
                revision,
                blocks,
                whole,
                newcomer,
            },
        );
    }
    out
}
