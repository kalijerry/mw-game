//! 告诉每个客户端它看得见的人身上穿着什么盔甲：名单变了才发，另外隔一阵补发一次。
use super::{AuthorityState, PlayerId, VisiblePlayer};
use mw_wire::{ArmorList, ARMOR_SLOT_COUNT};

/// 补发间隔。回执丢了时靠它补上。
const REPEAT_MS: u64 = 2000;

/// 上次告诉这个客户端的穿戴名单和时刻。
#[derive(Default)]
pub(super) struct Told {
    list: ArmorList,
    at_ms: u64,
}

impl Told {
    /// 现在的名单是 `now`，该不该发；发就记下。
    fn news(&mut self, now: ArmorList, ms: u64) -> Option<ArmorList> {
        let repeat = !now.is_empty() && ms.saturating_sub(self.at_ms) >= REPEAT_MS;
        if now == self.list && !repeat {
            return None;
        }
        self.at_ms = ms;
        self.list.clone_from(&now);
        Some(now)
    }
}

impl AuthorityState {
    /// 穿戴盔甲取服务端权威背包的四格护甲槽（头盔、胸甲、护腿、靴子）。
    pub(super) fn armor_news(&mut self, id: PlayerId, seen: &[VisiblePlayer]) -> Option<ArmorList> {
        let items = self.players.registry();
        let now: ArmorList = seen
            .iter()
            .filter_map(|p| {
                let core = self.players.core(PlayerId(p.id))?;
                let inv = core.active();
                let slots: [Option<String>; ARMOR_SLOT_COUNT] = std::array::from_fn(|slot| {
                    let stack = inv.armor.get(slot)?;
                    Some(items.get(stack.item).key.clone())
                });
                slots.iter().any(Option::is_some).then_some((p.id, slots))
            })
            .collect();
        let ms = self.server.started.elapsed().as_millis() as u64;
        self.presence.0.get_mut(&id)?.told_armor.news(now, ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::{hash_ticket, PlayerMove, TerrainModule};
    use crate::dimension::DimScope;
    use anyhow::Result;
    use mw_items::ItemStack;
    use mw_runtime::{ModuleSet, WorldConfig};
    use mw_world::{BlockId, Chunk, ChunkPos, LocalPos, NameTable};
    use std::sync::Arc;

    #[test]
    fn armor_list_goes_out_on_change_repeats_and_clears() {
        let mut told = Told::default();
        let chest = vec![(2, [None, Some("iron_chestplate".to_owned()), None, None])];
        assert_eq!(told.news(Vec::new(), 10), None);
        assert_eq!(told.news(chest.clone(), 20), Some(chest.clone()));
        assert_eq!(told.news(chest.clone(), 90), None);
        assert_eq!(
            told.news(chest.clone(), 90 + REPEAT_MS),
            Some(chest.clone())
        );
        // 脱光全部盔甲要发一次空名单，之后不再发。
        assert_eq!(told.news(Vec::new(), 3000), Some(Vec::new()));
        assert_eq!(told.news(Vec::new(), 9000), None);
    }

    #[test]
    fn authority_syncs_worn_armor_equip_and_unequip() -> Result<()> {
        let origin = ChunkPos::new(0, 0, 0);
        let mut terrain = Chunk::default();
        terrain.set(LocalPos::new(0, 0, 0), BlockId(1));
        terrain.set(LocalPos::new(2, 1, 0), BlockId(1));
        let names = Arc::new(NameTable::from_names(vec![
            "base:air".into(),
            "base:stone".into(),
        ]));
        let mut modules = ModuleSet::new();
        modules.add(TerrainModule::new(
            (*names).clone(),
            [(origin, terrain)].into(),
        ));
        let world = modules.build(WorldConfig::default()).unwrap();
        let (items, recipes) = mw_sandbox::builtin()?;
        let items = Arc::new(items);
        let mut st = AuthorityState::for_test(
            world,
            names.clone(),
            names,
            Default::default(),
            Default::default(),
        );
        st.players = crate::authority::players::Players::new(items.clone(), Arc::new(recipes));
        let (a, b) = ([10; 32], [11; 32]);
        for (ticket, id) in [(a, 1), (b, 2)] {
            st.grants
                .grant(hash_ticket(&ticket), PlayerId(id), 1, origin)?;
            let join = st.update_presence(&ticket, &DimScope::main(), PlayerMove::default())?;
            let input = PlayerMove {
                lease: join.lease,
                sequence: 1,
                pose: Some(join.pose),
            };
            st.update_presence(&ticket, &DimScope::main(), input)?;
        }
        st.players.admit(PlayerId(2), None, [0.; 3], 0);
        let chest = items.id("iron_chestplate").unwrap();
        let lease = st.presence.0[&PlayerId(1)].lease;
        let report = |st: &mut AuthorityState, sequence| {
            let input = PlayerMove {
                lease,
                sequence,
                pose: Some(st.presence.0[&PlayerId(1)].pose),
            };
            st.update_presence(&a, &DimScope::main(), input)
        };
        assert_eq!(report(&mut st, 2)?.armor, None);
        let mut core = st.players.state.core(2).unwrap().clone();
        core.active_mut()
            .armor
            .set(1, Some(ItemStack::new(chest, 1)));
        st.players.state.insert(2, core, 0);
        assert_eq!(
            report(&mut st, 3)?.armor,
            Some(vec![(
                2,
                [None, Some("iron_chestplate".into()), None, None]
            )])
        );
        assert_eq!(report(&mut st, 4)?.armor, None);
        let mut core = st.players.state.core(2).unwrap().clone();
        core.active_mut().armor.set(1, None);
        st.players.state.insert(2, core, 0);
        assert_eq!(report(&mut st, 5)?.armor, Some(Vec::new()));
        assert_eq!(report(&mut st, 6)?.armor, None);
        Ok(())
    }
}
