//! 额外维度实例的造法：按维度定义造生成器与玩法包配置，种子由世界种子和维度标识派生。

use crate::dimension::DimensionInstance;
use crate::pack_factory::PackFactory;
use crate::saving::Saving;
use crate::saving_meta::generator_catalog;
use mw_stream::{SharedCleanCache, SlotMap, StreamConfig};
use mw_world::Registry;
use mw_worldgen::dimension::{derive_seed, DimensionDef};
use mw_worldgen::Palette;
use std::sync::Arc;

/// 造额外维度所需的、不随维度变化的材料。
pub(crate) struct DimMaker {
    palette: Palette,
    packs: PackFactory,
    seed: i64,
    cfg: StreamConfig,
    slot_of: SlotMap,
    clean_cache: SharedCleanCache,
}

impl DimMaker {
    pub(crate) fn new(
        palette: Palette,
        packs: PackFactory,
        seed: i64,
        cfg: StreamConfig,
        slot_of: SlotMap,
    ) -> Self {
        let clean_cache = SharedCleanCache::new(cfg.clean_cache_bytes);
        Self {
            palette,
            packs,
            seed,
            cfg,
            slot_of,
            clean_cache,
        }
    }

    /// 供主维度与各额外维度共用的干净区块缓存句柄。
    pub(crate) fn clean_cache(&self) -> &SharedCleanCache {
        &self.clean_cache
    }

    /// 按 `def` 造一个实例。有存档时从该维度的命名空间读已存的状态；没存过的维度是全新的。
    pub(crate) fn build(
        &self,
        registry: &Arc<Registry>,
        saving: Option<&Saving>,
        def: &DimensionDef,
    ) -> Result<DimensionInstance, String> {
        let seed = derive_seed(self.seed, &def.id);
        // 保底记录只属于主维度的出生点，额外维度不带。
        let gen = generator_catalog(self.palette.clone(), Vec::new()).create(&def.pin, seed)?;
        let slug = def.id.file_slug();
        let (source, mut scoped) = match saving {
            Some(s) => (s.dimension_source(gen, &slug), Some(s.scoped(&slug))),
            None => (Arc::new(gen) as _, None),
        };
        // 工厂只给开关和额外包；内置包要在这里挂载，否则物品表比主世界短，编号对不上。
        let (config, _, _) =
            crate::pack_manifest::prepare_pack_config(self.packs.config_for(def.id.as_str()))?;
        let mut made = DimensionInstance::open(
            registry,
            seed,
            def.id.as_str(),
            scoped.as_mut(),
            config,
            source,
            self.cfg.clone(),
            self.slot_of.clone(),
        )?;
        made.streamer
            .bind_clean_cache(def.id.as_str(), seed, &self.clean_cache);
        made.install_container_guards();
        Ok(made)
    }
}
