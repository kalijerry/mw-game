//! 把各系统此刻会写进存档的内容取到内存里，供开发工具逐刻比对，不碰磁盘。
//! 不含地形、玩家背包、交接日志和玩法包记录。

use super::Scene;
use crate::authority::terrain::TERRAIN_ID;
use anyhow::{anyhow, Result};
use mw_save::{SaveError, StateStore};
use std::collections::BTreeMap;

/// 只留在内存里的存储。
#[derive(Default)]
struct Memory(BTreeMap<String, Vec<u8>>);

impl StateStore for Memory {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        Ok(self.0.get(domain).cloned())
    }

    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.0.insert(domain.to_owned(), bytes.to_vec());
        Ok(())
    }

    fn remove_state(&mut self, domain: &str) -> Result<(), SaveError> {
        self.0.remove(domain);
        Ok(())
    }
}

/// 调度记录：每个模块被调用了几次，和世界内容无关。
const SCHEDULE: &str = "runtime_local";

impl Scene<'_> {
    /// 当前模拟世界的游戏时间（毫秒）。
    pub fn now_ms(&self) -> u64 {
        self.st.world.now_ms()
    }

    /// 主维度里每个系统的状态，键是存档域名。
    ///
    /// 会更新分页存档的记账，所以只用在用完即弃的存档副本上。
    pub fn state_domains(&mut self) -> Result<BTreeMap<String, Vec<u8>>> {
        self.land()?;
        let st = &mut *self.st;
        let mut memory = Memory::default();
        let names = st.catalog.block_names.iter().skip(1).map(String::as_str);
        let reg = crate::save_read::block_registry(std::iter::once("base:air").chain(names))?;
        let store: &mut dyn StateStore = &mut memory;
        st.dim.chests.catch_up_all(st.dim.world.now_ms());
        st.chests.stage_save(store)?;
        st.life.vitals.stage_save(store)?;
        st.life.diets.stage_save(store)?;
        st.server.srv_world.save_rules(store)?;
        st.wildlife.save(store)?;
        st.load_tickets.save(store)?;
        st.circuit.save(store)?;
        st.copper_golems.save(store)?;
        st.tools.area.save(store)?;
        st.decks.save(store, &reg)?;
        st.story.voyage.save(store)?;
        st.tools.casting.save(store)?;
        st.tools.omni.save(store)?;
        st.tools.angling.save(store)?;
        st.tools.relink.save(store)?;
        if let Some(farm) = &st.farm {
            farm.save(store)?;
        }
        if let Some(husbandry) = &st.husbandry {
            husbandry.save(store)?;
        }
        if let Some(combat) = &st.combat {
            combat.save(store)?;
        }
        if let Some(economy) = &st.packs.economy {
            economy.save(store)?;
        }
        if let Some(waypoints) = &st.packs.waypoints {
            waypoints.save(store)?;
        }
        if let Some(claims) = &st.packs.claims {
            claims.save(store)?;
        }
        if let Some(factory) = &mut st.factory {
            factory.save(store)?;
        }
        st.world
            .save_at_boundary(store)
            .map_err(|e| anyhow!("world state {e:?}"))?;
        memory.0.remove(SCHEDULE);
        memory.0.remove(TERRAIN_ID);
        Ok(memory.0)
    }
}
