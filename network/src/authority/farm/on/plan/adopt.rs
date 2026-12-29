//! 对着旁边方块的侧面放下的树苗走的是普通放置，这里补记给农耕宿主，否则它永远不长。

use super::*;
use mw_mod_farm::host::{is_sapling_block, is_sapling_soil};

/// 右键提交之后，把点中方块周围落在土上、还没记下的树苗记下来。
pub(in crate::authority) fn adopt_saplings(
    st: &mut AuthorityState,
    cmd: &AuthorityCommand,
    now: u64,
) {
    let AuthorityCommand::Use { pos, .. } = *cmd else {
        return;
    };
    let Some(farm) = st.farm.as_ref() else {
        return;
    };
    let seed = farm.seed;
    let [x, y, z] = pos;
    let around = [
        [x, y + 1, z],
        [x, y - 1, z],
        [x + 1, y, z],
        [x - 1, y, z],
        [x, y, z + 1],
        [x, y, z - 1],
    ];
    let found: Vec<BlockPos> = around
        .into_iter()
        .filter(|&[x, y, z]| {
            block_name(st, [x, y, z]).is_some_and(|n| is_sapling_block(&n))
                && block_name(st, [x, y - 1, z]).is_some_and(|n| is_sapling_soil(&n))
        })
        .map(bp)
        .collect();
    let Some(farm) = st.farm.as_mut() else {
        return;
    };
    for at in found {
        if farm.host.sapling(at).is_none() {
            farm.host.plant_sapling_seeded(at, now, seed);
        }
    }
}
