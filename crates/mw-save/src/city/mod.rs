//! 不可变城市配方。每个水平区域的模板在首次访问时校验，并以有界缓存服务区块读取。

mod layout;
mod recipe;
mod region;
mod writer;

pub(crate) use layout::CityFiles;
pub use writer::CityWriter;

use crate::{SaveError, WorldMeta};
use mw_coord::Coord;
use mw_world::{BlockId, BlockRegistry, Chunk, ChunkPos, AIR, CHUNK_VOLUME};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// 城市模板保存时使用的材质键。
pub const PALETTE_KEY: &str = "world.city.palette";
/// 城市模板方案的版本键。
pub const VERSION_KEY: &str = "world.city";
/// 区块柱的垂直格数。
pub const HEIGHT: usize = 384;
/// 每根区块柱的竖向模板索引数。
pub const PILLARS: usize = 256;
const REGION_SIZE: Coord = 8;
const CACHE_REGIONS: usize = 8;
const BASE: [&str; 5] = [
    "base:air",
    "base:bedrock",
    "base:stone",
    "base:dirt",
    "base:grass",
];

fn bad(what: impl std::fmt::Display) -> SaveError {
    SaveError::Corrupt(format!("城市配方：{what}"))
}

fn region_file([x, z]: [Coord; 2]) -> String {
    format!("city.{x}.{z}.mwc")
}

/// 从规范文件名读取城市配方的水平区域坐标。
pub fn region_coords(name: &str) -> Option<[Coord; 2]> {
    let (x, z) = name
        .strip_prefix("city.")?
        .strip_suffix(".mwc")?
        .split_once('.')?;
    let pos = [x.parse().ok()?, z.parse().ok()?];
    (name == region_file(pos)).then_some(pos)
}

fn location(x: Coord, z: Coord) -> ([Coord; 2], usize) {
    let [rx, rz] = [x, z].map(|v| v.div_euclid(REGION_SIZE));
    let [dx, dz] = [x, z].map(|v| v.rem_euclid(REGION_SIZE) as usize);
    ([rx, rz], dz * REGION_SIZE as usize + dx)
}

type Cache = VecDeque<([Coord; 2], Arc<region::Region>)>;

pub(crate) struct CitySource {
    dir: PathBuf,
    bounds: [Coord; 4],
    ids: Vec<BlockId>,
    cache: Mutex<Cache>,
}

impl CitySource {
    pub(crate) fn open(
        dir: &Path,
        meta: &WorldMeta,
        registry: &dyn BlockRegistry,
    ) -> Result<Option<Arc<Self>>, SaveError> {
        let Some(bounds) = layout::bounds(meta)? else {
            return Ok(None);
        };
        let mut names = meta
            .records
            .get(PALETTE_KEY)
            .ok_or_else(|| bad("缺少调色板"))?
            .split_whitespace();
        if names.by_ref().take(5).ne(BASE) {
            return Err(bad("边界材质无效"));
        }
        let ids: Vec<_> = BASE
            .into_iter()
            .chain(names)
            .take(257)
            .map(|name| registry.lookup(name).unwrap_or(AIR))
            .collect();
        if ids.len() > PILLARS {
            return Err(bad("调色板过长"));
        }
        Ok(Some(Arc::new(Self {
            dir: dir.into(),
            bounds,
            ids,
            cache: Mutex::new(Cache::new()),
        })))
    }

    pub(crate) fn validate_files(&self) -> Result<(), SaveError> {
        layout::validate_files(&self.dir, self.bounds)
    }

    pub(crate) fn covers(&self, pos: ChunkPos) -> bool {
        let [x0, z0, x1, z1] = self.bounds;
        (x0.div_euclid(16)..=(x1 - 1).div_euclid(16)).contains(&pos.x)
            && (z0.div_euclid(16)..=(z1 - 1).div_euclid(16)).contains(&pos.z)
    }

    fn cached(&self, key: [Coord; 2]) -> Result<Arc<region::Region>, SaveError> {
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = cache.iter().position(|r| r.0 == key) {
            let found = cache.remove(i).expect("缓存条目");
            let data = Arc::clone(&found.1);
            cache.push_front(found);
            return Ok(data);
        }
        drop(cache);
        let data = Arc::new(region::Region::open(&self.dir, key)?);
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if !cache.iter().any(|r| r.0 == key) {
            cache.push_front((key, Arc::clone(&data)));
            cache.truncate(CACHE_REGIONS);
        }
        Ok(data)
    }

    pub(crate) fn get(&self, pos: ChunkPos) -> Result<Option<Chunk>, SaveError> {
        if !self.covers(pos) {
            return Ok(None);
        }
        if pos.y < 0 {
            // 保持平坦预设的地下基岩，场地边缘的地下也连续。
            return Ok(Some(Chunk::filled(self.ids[1])));
        }
        if pos.y >= (HEIGHT / 16) as Coord {
            return Ok(Some(Chunk::default()));
        }
        let (key, i) = location(pos.x, pos.z);
        let region = self.cached(key)?;
        let bytes = region
            .column(i)?
            .ok_or_else(|| bad(format!("缺少区块柱 {},{}", pos.x, pos.z)))?;
        let base = pos.y as usize * 16;
        let (indices, templates) = recipe::section(bytes, base, self.ids.len())?;
        let [x0, z0, x1, z1] = self.bounds;
        let inside_x = x0..x1;
        let inside_z = z0..z1;
        let origin = [pos.x * 16, pos.z * 16];
        let full = inside_x.contains(&origin[0])
            && inside_x.contains(&(origin[0] + 15))
            && inside_z.contains(&origin[1])
            && inside_z.contains(&(origin[1] + 15));
        let sample = templates[usize::from(indices[0])];
        if (full || (base >= 80 && sample[0] == 0))
            && sample.iter().all(|&slot| slot == sample[0])
            && indices
                .iter()
                .all(|&index| templates[usize::from(index)] == sample)
        {
            return Ok(Some(Chunk::filled(self.ids[usize::from(sample[0])])));
        }
        let mut cells = [AIR; CHUNK_VOLUME];
        for (i, index) in indices.into_iter().enumerate() {
            let x = origin[0] + (i % 16) as Coord;
            let z = origin[1] + (i / 16) as Coord;
            let source = templates[usize::from(index)];
            let inside = full || (inside_x.contains(&x) && inside_z.contains(&z));
            for (dy, &slot) in source.iter().enumerate() {
                let slot = if inside { slot } else { flat_slot(base + dy) };
                cells[dy * PILLARS + i] = self.ids[usize::from(slot)];
            }
        }
        let first = cells[0];
        Ok(Some(if cells.iter().all(|&cell| cell == first) {
            Chunk::filled(first)
        } else {
            Chunk::from_cells(&cells)
        }))
    }
}

pub(crate) fn get(
    source: Option<&Arc<CitySource>>,
    pos: ChunkPos,
) -> Result<Option<Chunk>, SaveError> {
    source.map_or(Ok(None), |source| source.get(pos))
}

fn flat_slot(y: usize) -> u8 {
    match y {
        0 => 1,
        1..=60 => 2,
        61..=63 => 3,
        64 => 4,
        _ => 0,
    }
}
