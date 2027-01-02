//! 各维度的区块来源：读存档，没有时按钉选的生成器生成。

use anyhow::{ensure, Context, Result};
use mw_save::DirStore;
use mw_world::{BlockDef, BlockId, BlockRegistry, Chunk, ChunkPos, Registry, WaterTones};
use mw_worldgen::versioning::read_pin;
use mw_worldgen::water_tone::chunk_water_tones;
use mw_worldgen::{decode_overrides, Palette, WorldGen};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

mod deposit_extractor;
#[cfg(test)]
mod home_ores_tests;
mod names;
mod presets;
mod rare;
mod tones;

/// 仅在 `"frontier"` 预设下查询小屋宝箱的确定性战利品；默认预设返回空列表。
#[allow(dead_code)]
pub(in crate::authority) fn frontier_hut_loot(
    preset: &str,
    seed: i64,
    site_id: u64,
    chest_tag: u16,
) -> Vec<mw_sites::LootEntry> {
    if preset == mw_sites::FRONTIER_PRESET {
        mw_sites::hut_chest_loot(seed, mw_sites::SITE_VERSION, site_id, chest_tag)
    } else {
        Vec::new()
    }
}

/// 一个维度的区块来源：先读该维度存档里的区块，没有就按钉选的生成器生成。
pub(in crate::authority) struct Loader {
    dir: PathBuf,
    registry: Arc<Registry>,
    /// 固定位置的宿主没有可用的生成器：存档里没有的区块就是空区块。
    generator: Option<WorldGen>,
    flat: bool,
    remap: Vec<BlockId>,
    /// 额外维度的存档命名空间；主维度为空。
    slug: Option<String>,
    seed: i64,
    tones: tones::ToneColumns,
}

impl Loader {
    /// 居民入住复用实际生成村庄的高度源与大陆缓存。
    pub(in crate::authority) fn mountain_height(
        &self,
    ) -> Option<&dyn mw_worldgen::terrain::HeightSource> {
        let height = self.generator.as_ref()?.height.as_ref();
        height.mountains().map(|_| height)
    }

    pub(in crate::authority) fn open(dir: PathBuf) -> Result<Self> {
        Self::open_dim(dir, None, true)
    }

    /// 打开额外维度的区块来源：生成器版本与预设取自定义里的钉选，种子由世界种子派生，
    /// 不带主维度的地形覆盖。
    pub(in crate::authority) fn open_dim(
        dir: PathBuf,
        def: Option<&mw_worldgen::dimension::DimensionDef>,
        generate: bool,
    ) -> Result<Self> {
        let meta = mw_save::read_world_meta(&dir)?;
        Self::from_meta(dir, &meta, def, generate)
    }

    /// 一次开服挂载多个维度时，共用一致性读取取得的原始名称表与生成器记录。
    pub(in crate::authority) fn from_meta(
        dir: PathBuf,
        meta: &mw_save::WorldMeta,
        def: Option<&mw_worldgen::dimension::DimensionDef>,
        generate: bool,
    ) -> Result<Self> {
        crate::save_read::validate_save_metadata(&dir, meta)?;
        let registry = names::registry(meta.names.names())?;
        let seed = match def {
            Some(d) => mw_worldgen::dimension::derive_seed(meta.seed, &d.id),
            None => meta.seed,
        };
        if !generate {
            return Ok(Self {
                dir,
                registry,
                generator: None,
                flat: false,
                remap: Vec::new(),
                slug: def.map(|d| d.id.file_slug()),
                seed,
                tones: tones::ToneColumns::default(),
            });
        }
        let mut original = Registry::new();
        let palette = Palette::register(&mut original).map_err(anyhow::Error::msg)?;
        // 小村、前沿站点与底座主线用到的额外方块按名字补进生成器的编号表；缺哪种就按各自回退策略处理。
        for name in mw_hamlet::BLOCKS
            .into_iter()
            .skip(1)
            .chain(mw_sites::EXTRA_BLOCKS.iter().copied())
            .chain(mw_mainline::MAINLINE_BLOCKS.iter().copied())
        {
            if original.lookup(name).is_none() && registry.lookup(name).is_some() {
                original
                    .register(BlockDef::solid(name, 1))
                    .map_err(anyhow::Error::msg)?;
            }
        }
        let hamlet_ids: BTreeMap<&'static str, BlockId> = mw_hamlet::BLOCKS
            .into_iter()
            .filter_map(|n| original.lookup(n).map(|id| (n, id)))
            .collect();
        let mainline_blocks = mw_worldgen::mainline::MainlineBlocks::from_registry(&original);
        let pin = match def {
            Some(d) => d.pin.clone(),
            None => read_pin(&meta.records).map_err(anyhow::Error::msg)?,
        };
        // 固定地图的方块同样不在调色板里，只在钉了这个预设时补。
        let district = pin.preset == mw_packs::expedition::EXPEDITION_PRESET;
        if district {
            for name in mw_packs::expedition::STAGE_BLOCKS {
                if original.lookup(name).is_none() {
                    original
                        .register(BlockDef::solid(name, 1))
                        .map_err(anyhow::Error::msg)?;
                }
            }
        }
        let palette = rare::with_pack_ores(meta, &mut original, palette)?;
        // 放在稀有矿之后补，免得扩展矿石表连带改了别的预设。
        for name in mw_worldgen::home_ores::HOME_ORE_BLOCKS {
            if original.lookup(name).is_none() && registry.lookup(name).is_some() {
                original
                    .register(BlockDef::solid(name, 1))
                    .map_err(anyhow::Error::msg)?;
            }
        }
        let site_ids = crate::authority::frontier_loot::collect_site_ids(&mut original, &registry)
            .map_err(anyhow::Error::msg)?;
        let landscape = if def.is_none() {
            mw_worldgen::versioning::read_landscape(&meta.records).map_err(anyhow::Error::msg)?
        } else {
            None
        };
        // 旧世界没有松散表层的名字，仅平缓预设把它们纳入续生成映射。
        let palette = if landscape
            .as_ref()
            .is_some_and(|d| d.surface_mode == mw_worldgen::landscape::SurfaceMode::Smooth)
        {
            palette
                .with_loose_layers(&mut original)
                .map_err(anyhow::Error::msg)?
        } else {
            palette
        };
        let mut remap = Vec::new();
        for i in 0..original.len() {
            let name = &original
                .def(BlockId(i as u32))
                .context("missing generator block")?
                .name;
            remap.push(
                registry
                    .lookup(name)
                    .with_context(|| format!("generator block unavailable: {name}"))?,
            );
        }
        let overrides = match def {
            Some(_) => Default::default(),
            None => meta
                .records
                .get("overrides")
                .map(|v| decode_overrides(v).context("invalid world overrides"))
                .transpose()?
                .unwrap_or_default(),
        };
        let home_ores = mw_worldgen::home_ores::HOME_ORE_BLOCKS.map(|n| original.lookup(n));
        let flat_palette = palette.clone();
        let catalog = presets::build_catalog(presets::PresetDeps {
            landscape,
            palette,
            hamlet_ids,
            site_ids,
            mainline_blocks,
            home_ores,
            overrides,
        })?;
        let mut generator = if district {
            WorldGen::flat(seed, flat_palette)
        } else {
            catalog.create(&pin, seed).map_err(anyhow::Error::msg)?
        };
        if district {
            let stage = mw_packs::expedition::district_stage(&original);
            generator.stages.push(stage.map_err(anyhow::Error::msg)?);
        }
        Ok(Self {
            dir,
            registry,
            generator: Some(generator),
            flat: pin.preset == mw_worldgen::FLAT_PRESET,
            remap,
            slug: def.map(|d| d.id.file_slug()),
            seed,
            tones: tones::ToneColumns::default(),
        })
    }
    /// 远景只读实际区块生成所用的地表包络，不挂载区块。
    pub(in crate::authority) fn far_surface(
        &self,
        x: mw_coord::Coord,
        z: mw_coord::Coord,
    ) -> Option<(mw_coord::Coord, &str)> {
        let gen = self.generator.as_ref()?;
        if self.flat {
            return Some((mw_worldgen::FLAT_SURFACE, "base:grass"));
        }
        let (y, id) = mw_worldgen::envelope::column_envelope(&gen.ctx(), x, z).base_top;
        let saved = *self.remap.get(id.0 as usize)?;
        Some((y, self.registry.def(saved)?.name.as_str()))
    }

    /// 这一块的水色与降水标记。一列要算 256 次气候，算过的列记着：
    /// 工作线程载入时先算好，模拟线程发布时直接取。
    pub(in crate::authority) fn tones(&self, p: ChunkPos) -> Option<WaterTones> {
        self.tones
            .get_or_sample(p, || chunk_water_tones(self.seed, p))
    }

    pub(in crate::authority) fn load(&self, p: ChunkPos) -> Result<Chunk> {
        self.load_in(&mut self.open_store()?, p)
    }

    /// 只读打开该维度的存档。要连续读很多区块时只开一次，再用 [`Self::load_in`]：
    /// 每次重新打开要重读区域文件，万台规模的区域一次就要两百多毫秒。
    pub(in crate::authority) fn open_store(&self) -> Result<DirStore> {
        let store = DirStore::open_readonly(&self.dir, self.registry.as_ref())?;
        // 只挡读到旧内容的情况：更早的代有问题不影响最新一代。
        ensure!(!store.fell_back(), "最新一次存档读不出，只剩更早的版本");
        Ok(store)
    }

    /// 同 [`Self::load`]，复用已打开的存档。
    pub(in crate::authority) fn load_in(&self, store: &mut DirStore, p: ChunkPos) -> Result<Chunk> {
        let read = |store: &mut DirStore| match &self.slug {
            Some(slug) => store.in_dimension(slug, |s| s.read_checked(p)),
            None => store.read_checked(p),
        };
        let saved = match read(store) {
            Ok(saved) => saved,
            // 打开之后又提交过两代，手里这代的区域文件已被回收：重开再读一次。
            Err(_) => {
                *store = self.open_store()?;
                read(store)?
            }
        };
        if let Some(chunk) = saved {
            return Ok(chunk);
        }
        let Some(generator) = &self.generator else {
            return Ok(Chunk::default());
        };
        let mut generated = generator.chunk(p);
        ensure!(
            generated
                .palette()
                .iter()
                .all(|b| (b.0 as usize) < self.remap.len()),
            "unknown generator block"
        );
        // 只换调色板里的编号，不逐格重写。
        generated.remap_blocks(|b| self.remap[b.0 as usize]);
        generated.compact();
        Ok(generated)
    }
}

#[cfg(test)]
mod tests;
