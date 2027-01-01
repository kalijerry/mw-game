//! 维度只参与选源和缓存隔离，不把每列的世界坐标改成四维。
use super::FarTerrain;
use mw_world::Coord;
use mw_worldgen::dimension::{derive_seed, DimensionId};
use mw_worldgen::versioning::{GeneratorPin, DEFAULT_PRESET};
use mw_worldgen::FLAT_PRESET;
use std::collections::BTreeMap;
use std::sync::Arc;

/// 四叉树瓦片的只读地表来源。实现必须能按任意顺序并发直采，不加载区块。
pub trait FarSource: Send + Sync {
    /// 当前维度海面所在的世界格。
    fn sea(&self) -> Coord;

    /// 在步长为二的幂的格片中心返回显示编码颜色与离海高度，编码同 [FarTerrain::aerial_step]。
    fn aerial_step(&self, x: Coord, z: Coord, step: Coord) -> [u8; 4];

    /// 生成器钉选之外的额外参数摘要，改变时禁止复用此前的瓦片。
    fn definition_digest(&self) -> Option<u64> {
        None
    }
}

impl FarSource for FarTerrain {
    fn sea(&self) -> Coord {
        FarTerrain::sea(self)
    }

    fn aerial_step(&self, x: Coord, z: Coord, step: Coord) -> [u8; 4] {
        FarTerrain::aerial_step(self, x, z, step)
    }

    fn definition_digest(&self) -> Option<u64> {
        FarTerrain::definition_digest(self)
    }
}

/// 缓存分区。即使两个维度使用相同的预设、相同的列坐标，也不得共用瓦片。
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct FarKey {
    /// 世界内的维度标识。
    pub dimension: DimensionId,
    /// 与该维度生成器相同的派生种子。
    pub seed: i64,
    /// 生成器版本。
    pub version: u32,
    /// 存档中的地形预设。
    pub preset: String,
    /// 预设之外的精确参数摘要。
    pub digest: Option<u64>,
}

impl FarKey {
    /// 能用内置地表规则重建时，返回旧版缓存和取样器都可识别的三元组。
    /// 未知预设必须显式绑定数据源，不允许拿主世界代填。
    pub fn natural(
        world_seed: i64,
        id: &DimensionId,
        pin: &GeneratorPin,
    ) -> Option<(i64, u32, bool)> {
        let flat = pin.preset == FLAT_PRESET;
        ((flat || pin.preset == DEFAULT_PRESET) && matches!(pin.version, 1 | 2))
            .then(|| (derive_seed(world_seed, id), pin.version, flat))
    }
}

/// 一局内显式登记的地表。取样线程持有选中的只读来源，换维时重新选择并换缓存。
#[derive(Default)]
pub struct FarSources {
    routes: BTreeMap<DimensionId, (FarKey, Arc<dyn FarSource>)>,
}

impl FarSources {
    /// 按维度绑定或替换一个实现。传入世界种子，派生时与存档维度表保持一致。
    pub fn bind(
        &mut self,
        world_seed: i64,
        id: &DimensionId,
        pin: &GeneratorPin,
        source: Arc<dyn FarSource>,
    ) {
        let key = FarKey {
            dimension: id.clone(),
            seed: derive_seed(world_seed, id),
            version: pin.version,
            preset: pin.preset.clone(),
            digest: source.definition_digest(),
        };
        self.routes.insert(id.clone(), (key, source));
    }

    /// 在创建取样线程前同时取出缓存键和来源。未绑定的维度没有远景。
    pub fn resolve(&self, id: &DimensionId) -> Option<(&FarKey, Arc<dyn FarSource>)> {
        self.routes
            .get(id)
            .map(|(key, source)| (key, Arc::clone(source)))
    }
}
