//! 区域零散矿点生成阶段，按深度带在岩石中确定性散布微量矿石方块。

use crate::{RegionTable, TableError};
use mw_worldgen::{
    access::SIZE,
    hash::{below, hash3},
    palette::BlockId,
    ChunkAccess, GenCtx, Stage,
};
use std::collections::BTreeMap;

/// 柱坐标使用区块单位。只记录洗牌中被交换的槽，不用按整个深度带分配内存。
pub fn scatter_points(
    seed: i64,
    salt: u32,
    col: [i64; 2],
    y: (i64, i64),
    count: u32,
) -> Vec<[i64; 3]> {
    let [cx, cz] = col;
    let (Some(x0), Some(z0)) = (cx.checked_mul(SIZE), cz.checked_mul(SIZE)) else {
        return vec![];
    };
    let area = (SIZE * SIZE) as u64;
    let Ok(cap) = u64::try_from((i128::from(y.1) - i128::from(y.0) + 1) * i128::from(area)) else {
        return vec![];
    };
    let mut swap = BTreeMap::new();
    let mut out = Vec::new();
    for i in 0..u64::from(count).min(cap) {
        let end = cap - i - 1;
        let j = below(hash3(seed, salt, cx, i as i64, cz), end + 1);
        let slot = swap.remove(&j).unwrap_or(j);
        if j != end {
            let last = swap.remove(&end).unwrap_or(end);
            swap.insert(j, last);
        }
        out.push([
            x0 + (slot % SIZE as u64) as i64,
            y.0 + (slot / area) as i64,
            z0 + ((slot % area) / SIZE as u64) as i64,
        ]);
    }
    out
}

/// 深度带分层标识，用于为各层派生独立的散点盐值。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Band {
    /// 浅层深度带。
    Shallow,
    /// 中层深度带。
    Mid,
    /// 深层深度带。
    Deep,
}

/// 按区域表的零散矿配置向区块写入矿石方块的生成阶段。
#[derive(Clone, Debug)]
pub struct ScatterStage {
    /// 各深度带的 `(层标识, 每区块柱点数, 高度闭区间)` 配置。
    pub tables: Vec<(Band, u32, (i64, i64))>,
    /// 放置的矿石方块编号。
    pub block: BlockId,
    /// 区域级散点盐值基数。
    pub salt: u32,
}

impl ScatterStage {
    /// 校验区域表并构建对应的零散矿生成阶段；表无 `scatter` 配置时阶段表为空。
    pub fn from_table(t: &RegionTable, block: BlockId) -> Result<Self, TableError> {
        t.check()?;
        let mut tables = vec![];
        if let Some(sc) = &t.scatter {
            let (b, c) = (&t.bands, &sc.counts);
            tables.extend([
                (Band::Shallow, c.shallow, b.shallow),
                (Band::Mid, c.mid, b.mid),
                (Band::Deep, c.deep, b.deep),
            ]);
        }
        Ok(Self {
            tables,
            block,
            salt: t.salt() + 64,
        })
    }
}

impl Stage for ScatterStage {
    fn name(&self) -> &'static str {
        "region-scatter"
    }
    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let col = [ox.div_euclid(SIZE), oz.div_euclid(SIZE)];
        for &(band, n, y_range) in &self.tables {
            if oy > y_range.1 || oy + SIZE <= y_range.0 {
                continue;
            }
            let salt = self.salt.wrapping_add(band as u32);
            for [x, y, z] in scatter_points(ctx.seed, salt, col, y_range, n) {
                if (oy..oy + SIZE).contains(&y)
                    && chunk.get(x, y, z).is_some_and(|id| ctx.palette.is_rock(id))
                {
                    chunk.set(x, y, z, self.block);
                }
            }
        }
    }
}
