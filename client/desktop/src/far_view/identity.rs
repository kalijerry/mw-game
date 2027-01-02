//! 控制当前世界的远景复用。城市只在本进程中区分目录，不写自然地形缓存。
use super::{BlockColors, VoxelGame, FALLBACK_COLOR};
use std::hash::{DefaultHasher, Hash, Hasher};

#[derive(PartialEq, Eq)]
pub(super) struct WorldKey {
    pub(super) terrain: Option<(i64, u32, bool)>,
    pub(super) digest: Option<u64>,
    city: Option<u64>,
    pub(super) dimension: u64,
    save: u64,
}

pub(super) fn world_key(game: &VoxelGame) -> WorldKey {
    WorldKey {
        dimension: fingerprint(game.active_dimension().as_str()),
        save: fingerprint(game.horizon_root()),
        terrain: game.far_terrain_cache_identity(),
        digest: game.far_landscape_digest(),
        city: game.city_horizon().map(|path| {
            let mut hash = DefaultHasher::new();
            path.hash(&mut hash);
            hash.finish()
        }),
    }
}

pub(super) fn fingerprint(value: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    value.hash(&mut h);
    h.finish()
}

/// 按当前档位的方块表算颜色，和地图同一套算法。
pub(super) fn colors(game: &VoxelGame) -> (BlockColors, u64) {
    let blocks = game.tile_blocks();
    let (tiles, _) = crate::voxel_pack::tiles_at(Some(32), &blocks, &game.tile_names());
    let colors = BlockColors::for_horizon(&blocks, &tiles);
    let mut names: Vec<_> = blocks.iter().map(|(name, _)| name.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    let mut identity = DefaultHasher::new();
    for name in names {
        (name, colors.get(name).unwrap_or(FALLBACK_COLOR)).hash(&mut identity);
    }
    (colors, identity.finish())
}
