//! 全部玩法包方块的完整定义。
//!
//! 存档只记名称，`reference` 只含底座方块，机器这类只有名称的方块在那里查不到。载具要知道它们多重、
//! 能不能右键打开、朝哪边，在这里按名称查。

use anyhow::{anyhow, Result};
use mw_packs::BlockStage;
use mw_runtime::PackPlan;
use mw_world::state::StateInfo;
use mw_world::{BlockId, BlockRegistry, Registry};
use std::sync::LazyLock;

static PACKS: LazyLock<Result<Registry, String>> = LazyLock::new(|| {
    let packs = mw_packs::builtin();
    let ordered = packs.manifests();
    let plan = PackPlan { ordered };
    let mut out = Registry::new();
    for stage in [
        BlockStage::Foundation,
        BlockStage::Structures,
        BlockStage::Packs,
        BlockStage::Tail,
    ] {
        packs.register_blocks_at(&plan, stage, &mut out)?;
    }
    Ok(out)
});

/// 开服时在旁边先建好：现建要不少时间，等到有人第一次出发才建，会把整个服务器卡住一下。
pub(in crate::authority) fn warm_packs() {
    std::thread::spawn(|| LazyLock::force(&PACKS).is_ok());
}

/// 名称到玩法包方块完整定义的登记表，第一次用到时建。编号与存档无关。
pub(in crate::authority) fn packs() -> Result<&'static Registry> {
    PACKS
        .as_ref()
        .map_err(|e| anyhow!("pack block registry: {e}"))
}

/// 放置 `name` 时认朝向用哪张表：参考表里没有的（传送带、机械臂等）看玩法包表。
pub(super) fn facing_table(name: &str) -> Option<&'static Registry> {
    let base = super::reference().ok()?;
    base.lookup(name)
        .map_or_else(|| packs().ok(), |_| Some(base))
}

/// 存档的方块表只记名字，朝向族按玩法包表补回来；否则工厂线认不出传送带、机械臂、
/// 采石机这类按朝向分变体的方块，它们整条不动。编号和名字不变。
pub(in crate::authority) fn learn_facings(blocks: &mut Registry) -> Result<()> {
    let known = packs()?;
    for i in 0..blocks.len() as u32 {
        let id = BlockId(i);
        if blocks.state(id).is_some() {
            continue;
        }
        let def = blocks.def(id).and_then(|d| known.lookup(&d.name));
        let Some(state) = def.and_then(|d| known.state(d)) else {
            continue;
        };
        // 朝向按编号顺序认；存档里同族变体没有挨着时不认，免得指到别的方块。
        let mut first = None;
        let whole = (0..state.kind.variants()).all(|index| {
            let name = known.def(BlockId(state.first.0 + u32::from(index)));
            let at = name.and_then(|d| blocks.lookup(&d.name));
            at.is_some_and(|at| at.0 == first.get_or_insert(at).0 + u32::from(index))
        });
        if let (true, Some(first)) = (whole, first) {
            blocks
                .update(id, |d| d.state = Some(StateInfo { first, ..state }))
                .map_err(|e| anyhow!(e))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::BlockRegistry;

    #[test]
    fn machines_have_their_full_definitions() {
        let all = packs().unwrap();
        for name in ["base:battery", "base:crusher_t4", "base:tank"] {
            let id = all.lookup(name).expect(name);
            assert!(all.is_usable(id), "{name}");
        }
    }

    /// 只有名字的存档方块表：传送带、机械臂、采石机要认得四个朝向，手放时按朝向落块，拆了掉本体。
    #[test]
    fn a_table_of_bare_names_learns_which_way_belts_and_arms_face() {
        let mut names = vec!["base:air".to_owned()];
        for family in ["conveyor", "robot_arm", "quarry"] {
            for suffix in ["", ":east", ":south", ":west"] {
                names.push(format!("base:{family}{suffix}"));
            }
        }
        let mut blocks = Registry::new();
        for name in &names[1..] {
            blocks.register(mw_world::BlockDef::solid(name, 1)).unwrap();
        }
        learn_facings(&mut blocks).unwrap();
        let items = mw_sandbox::builtin().unwrap().0;
        let table = super::super::BlockTable::build(&names, &items).unwrap();
        for family in ["base:conveyor", "base:robot_arm", "base:quarry"] {
            let first = blocks.lookup(family).unwrap();
            let turned: std::collections::BTreeSet<_> = (0..4)
                .map(|i| blocks.variant(first, i).expect(family))
                .collect();
            assert_eq!(turned.len(), 4, "{family}");
            // 朝四个方向看着地面放，落下的应是四个不同的变体。
            let held = table.id(family).unwrap();
            let placed: std::collections::BTreeSet<_> = (0..=u8::MAX)
                .filter(|&look| look != mw_world::LOOK_NONE)
                .filter_map(|look| table.placed(held, 2, look))
                .collect();
            assert_eq!(placed.len(), 4, "{family} 手放的朝向");
        }
    }
}
