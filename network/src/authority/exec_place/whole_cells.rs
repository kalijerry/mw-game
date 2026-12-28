//! 占好几格的整机：只写主格的服务端入口（放置命令、`/setblock`）在这里算出要一起写的占位格。
//! 手上右键放置走动作领域，它自己补齐。

use super::super::state::AuthorityState;
use super::super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{ensure, Result};
use mw_coord::{coord, Coord};
use mw_world::{body::fill_name, BlockPos, Body, AIR};

/// 写一批格子的地形载荷，一行一格。整机的主格要放最后：回执里的区块取最后一行。
pub(in crate::authority) fn payload<'a>(
    cells: impl Iterator<Item = ([Coord; 3], &'a str)>,
) -> Vec<u8> {
    let lines: Vec<_> = cells
        .map(|([x, y, z], name)| format!("place {x} {y} {z} {name}"))
        .collect();
    lines.join("\n").into_bytes()
}

/// 一格占位：位置、方块名，以及现在能不能写（区块在且是空气）。
pub(in crate::authority) struct Part {
    pub(in crate::authority) at: [Coord; 3],
    pub(in crate::authority) name: String,
    pub(in crate::authority) free: bool,
}

/// 在 `pos` 放名为 `block` 的方块时整机其余各格。不是整机主格时为空。
pub(in crate::authority) fn parts(
    st: &AuthorityState,
    pos: [Coord; 3],
    block: &str,
) -> Result<Vec<Part>> {
    let id = st.catalog.block_table.id(block);
    let Some(Body::Home(cells)) = id.and_then(|id| st.catalog.block_table.body(id)) else {
        return Ok(Vec::new());
    };
    let terrain = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID);
    let home = BlockPos::new(pos[0], pos[1], pos[2]);
    let part = |cell: &mw_world::body::Cell| {
        let at = home.offset(cell.at);
        let now = terrain
            .as_ref()
            .and_then(|(_, t)| t.chunks.get(&at.chunk()))
            .map(|chunk| chunk.get(at.local()));
        let name = fill_name(cell.link);
        ensure!(st.catalog.block_names.contains(&name), "占位方块未登记");
        Ok(Part {
            at: [at.x, at.y, at.z],
            name,
            free: now == Some(AIR),
        })
    };
    cells.iter().map(part).collect()
}

/// 读取 `pos` 当前在地形快照里的方块编号；区块未载入时返回 `None`。
pub(in crate::authority) fn block_at(
    st: &AuthorityState,
    pos: [Coord; 3],
) -> Option<mw_world::BlockId> {
    let (_, terrain) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID)?;
    let at = BlockPos::new(pos[0], pos[1], pos[2]);
    terrain
        .chunks
        .get(&at.chunk())
        .map(|chunk| chunk.get(at.local()))
}

/// 把主格 `pos` 换成 `new_block` 时，旧整机仍对得上的占位格坐标。
pub(in crate::authority) fn clears(
    st: &AuthorityState,
    pos: [Coord; 3],
    new_block: &str,
) -> Vec<[Coord; 3]> {
    let Some(old_id) = block_at(st, pos) else {
        return Vec::new();
    };
    if st.catalog.block_table.id(new_block) == Some(old_id) {
        return Vec::new();
    }
    let Some(Body::Home(cells)) = st.catalog.block_table.body(old_id) else {
        return Vec::new();
    };
    let home = BlockPos::new(pos[0], pos[1], pos[2]);
    cells
        .iter()
        .filter_map(|cell| {
            let at = home.offset(cell.at);
            let coords = [at.x, at.y, at.z];
            let now = block_at(st, coords)?;
            (st.catalog.block_table.body(now) == Some(Body::Fill(cell.link))).then_some(coords)
        })
        .collect()
}

/// 这一格所在的区块。
pub(in crate::authority) fn chunk_of(at: [Coord; 3]) -> mw_world::ChunkPos {
    let [x, y, z] = at.map(|v| v.div_euclid(coord(mw_world::CHUNK_SIZE)));
    mw_world::ChunkPos::new(x, y, z)
}
