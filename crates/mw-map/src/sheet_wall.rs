//! 物品展示框与无边框无缝拼接墙面地图画：记录挂墙槽位并合成为连续拼图图像。
//!
//! 展示框朝向约定：0 北（面朝 `-Z`）、1 东（`+X`）、2 南（`+Z`）、3 西（`-X`）。

use crate::render::Image;
use crate::sheet::SHEET_SIZE;
use crate::sheet_store::MapSheetStore;
use mw_coord::Coord;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const WALL_MAGIC: [u8; 4] = *b"MWFW";
const WALL_VERSION: u8 = 1;

/// 单个已放置物品展示框里的内容。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameEntry {
    /// 展示框朝向（0 北、1 东、2 南、3 西）。
    pub facing: u8,
    /// 放入的物品标识（如 `filled_map`）。
    pub item_key: String,
    /// 若放入的是编号地图，记录其地图编号。
    pub map_id: Option<u64>,
    /// 顺时针旋转步数（0..=3）。
    pub rotation: u8,
}

/// 墙面上一块携带编号地图的展示框节点。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WallTile {
    /// 展示框世界格子坐标。
    pub pos: [Coord; 3],
    /// 展示框朝向（0..=3）。
    pub facing: u8,
    /// 绑定的地图编号。
    pub map_id: u64,
    /// 旋转步数（0..=3）。
    pub rotation: u8,
}

/// 一组同平面且上下左右相邻的无缝地图画墙。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MosaicGroup {
    /// 朝向（0..=3）。
    pub facing: u8,
    /// 墙面列数。
    pub cols: usize,
    /// 墙面行数。
    pub rows: usize,
    /// 按 `(col, row)` 映射的地图瓦片，左上角为 `(0, 0)`。
    pub tiles: BTreeMap<(usize, usize), WallTile>,
}

/// 把任意一组墙面坐标投影到面对该墙时的 `(右向 U, 上向 V, 平面法向轴 W)`。
fn wall_axes(pos: [Coord; 3], facing: u8) -> (Coord, Coord, Coord) {
    match facing & 3 {
        // 面朝 -Z：面对墙站立时右侧为 -X，上方为 +Y，平面固定在 z。
        0 => (pos[0].wrapping_neg(), pos[1], pos[2]),
        // 面朝 +X：面对墙站立时右侧为 -Z，上方为 +Y，平面固定在 x。
        1 => (pos[2].wrapping_neg(), pos[1], pos[0]),
        // 面朝 +Z：面对墙站立时右侧为 +X，上方为 +Y，平面固定在 z。
        2 => (pos[0], pos[1], pos[2]),
        // 面朝 -X：面对墙站立时右侧为 +Z，上方为 +Y，平面固定在 x。
        _ => (pos[2], pos[1], pos[0]),
    }
}

/// 将同朝向、同平面且四邻连通的地图展示框分组为无缝拼接地图画墙。
pub fn mosaic_groups(tiles: &[WallTile]) -> Vec<MosaicGroup> {
    let mut by_plane: BTreeMap<(u8, Coord), BTreeMap<(Coord, Coord), WallTile>> = BTreeMap::new();
    for &tile in tiles {
        let (u, v, plane) = wall_axes(tile.pos, tile.facing);
        by_plane
            .entry((tile.facing & 3, plane))
            .or_default()
            .insert((u, v), tile);
    }
    let mut groups = Vec::new();
    for ((facing, _), cells) in by_plane {
        let mut seen: BTreeSet<(Coord, Coord)> = BTreeSet::new();
        for &(start_u, start_v) in cells.keys() {
            if !seen.insert((start_u, start_v)) {
                continue;
            }
            let mut queue = VecDeque::from([(start_u, start_v)]);
            let mut comp = Vec::new();
            while let Some((u, v)) = queue.pop_front() {
                comp.push((u, v));
                for (du, dv) in [(-1_i64, 0), (1, 0), (0, -1), (0, 1)] {
                    let (Some(nu), Some(nv)) = (u.checked_add(du), v.checked_add(dv)) else {
                        continue;
                    };
                    let n = (nu, nv);
                    if cells.contains_key(&n) && seen.insert(n) {
                        queue.push_back(n);
                    }
                }
            }
            let min_u = comp.iter().map(|&(u, _)| u).min().unwrap_or(start_u);
            let max_u = comp.iter().map(|&(u, _)| u).max().unwrap_or(start_u);
            let max_v = comp.iter().map(|&(_, v)| v).max().unwrap_or(start_v);
            let min_v = comp.iter().map(|&(_, v)| v).min().unwrap_or(start_v);
            let mut placed = BTreeMap::new();
            for (u, v) in comp {
                let col = (i128::from(u) - i128::from(min_u)) as usize;
                let row = (i128::from(max_v) - i128::from(v)) as usize;
                if let Some(&tile) = cells.get(&(u, v)) {
                    placed.insert((col, row), tile);
                }
            }
            groups.push(MosaicGroup {
                facing,
                cols: (i128::from(max_u) - i128::from(min_u) + 1) as usize,
                rows: (i128::from(max_v) - i128::from(min_v) + 1) as usize,
                tiles: placed,
            });
        }
    }
    groups
}

fn rotated_pixel(pixels: &[u8], px: usize, py: usize, rotation: u8) -> [u8; 4] {
    let last = SHEET_SIZE - 1;
    let (sx, sy) = match rotation & 3 {
        1 => (py, last - px),
        2 => (last - px, last - py),
        3 => (last - py, px),
        _ => (px, py),
    };
    let i = (sy * SHEET_SIZE + sx) * 4;
    [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
}

/// 将一组地图画墙无边框拼合为一张连续 RGBA 图像，不插入任何分隔线或边框像素。
pub fn composite_mosaic(store: &MapSheetStore, group: &MosaicGroup) -> Image {
    let width = group.cols * SHEET_SIZE;
    let height = group.rows * SHEET_SIZE;
    let mut rgba = vec![0u8; width * height * 4];
    for (&(col, row), tile) in &group.tiles {
        let Some(sheet) = store.get(tile.map_id) else {
            continue;
        };
        for py in 0..SHEET_SIZE {
            for px in 0..SHEET_SIZE {
                let color = rotated_pixel(&sheet.pixels, px, py, tile.rotation);
                let dx = col * SHEET_SIZE + px;
                let dy = row * SHEET_SIZE + py;
                let di = (dy * width + dx) * 4;
                rgba[di..di + 4].copy_from_slice(&color);
            }
        }
    }
    Image {
        width: width as u32,
        height: height as u32,
        rgba,
    }
}

/// 持久化的展示框集合，按 `[Coord; 3]` 索引。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WallFrameStore {
    frames: BTreeMap<[Coord; 3], FrameEntry>,
}

impl WallFrameStore {
    /// 写入或更新一个展示框。
    pub fn set(&mut self, pos: [Coord; 3], entry: FrameEntry) {
        self.frames.insert(pos, entry);
    }

    /// 读取指定坐标的展示框。
    pub fn get(&self, pos: [Coord; 3]) -> Option<&FrameEntry> {
        self.frames.get(&pos)
    }

    /// 可变借用指定坐标的展示框。
    pub fn get_mut(&mut self, pos: [Coord; 3]) -> Option<&mut FrameEntry> {
        self.frames.get_mut(&pos)
    }

    /// 移除展示框并返还其记录。
    pub fn remove(&mut self, pos: [Coord; 3]) -> Option<FrameEntry> {
        self.frames.remove(&pos)
    }

    /// 列出所有当前装着编号地图的展示框，供拼图墙分组使用。
    pub fn map_tiles(&self) -> Vec<WallTile> {
        self.frames
            .iter()
            .filter_map(|(&pos, e)| {
                e.map_id.map(|map_id| WallTile {
                    pos,
                    facing: e.facing,
                    map_id,
                    rotation: e.rotation,
                })
            })
            .collect()
    }

    /// 展示框总数。
    pub fn len(&self) -> usize {
        self.frames.len()
    }

    /// 是否为空。
    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    /// 计算当前全部地图画墙分组。
    pub fn mosaics(&self) -> Vec<MosaicGroup> {
        mosaic_groups(&self.map_tiles())
    }

    /// 序列化展示框集合。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(9 + self.frames.len() * 48);
        out.extend_from_slice(&WALL_MAGIC);
        out.push(WALL_VERSION);
        out.extend_from_slice(&(self.frames.len() as u32).to_le_bytes());
        for (&pos, e) in &self.frames {
            for axis in pos {
                out.extend_from_slice(&axis.to_le_bytes());
            }
            out.push(e.facing);
            out.push(e.rotation);
            match e.map_id {
                Some(id) => {
                    out.push(1);
                    out.extend_from_slice(&id.to_le_bytes());
                }
                None => out.push(0),
            }
            let key = e.item_key.as_bytes();
            out.extend_from_slice(&(key.len() as u16).to_le_bytes());
            out.extend_from_slice(key);
        }
        out
    }

    /// 从 [`Self::encode`] 字节流解码。
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < 9 || bytes[..4] != WALL_MAGIC || bytes[4] != WALL_VERSION {
            return None;
        }
        let count = u32::from_le_bytes(bytes[5..9].try_into().ok()?) as usize;
        let mut pos: usize = 9;
        let mut frames = BTreeMap::new();
        for _ in 0..count {
            let mut take = |n: usize| -> Option<&[u8]> {
                let end = pos.checked_add(n)?;
                let s = bytes.get(pos..end)?;
                pos = end;
                Some(s)
            };
            let x = i64::from_le_bytes(take(8)?.try_into().ok()?);
            let y = i64::from_le_bytes(take(8)?.try_into().ok()?);
            let z = i64::from_le_bytes(take(8)?.try_into().ok()?);
            let facing = take(1)?[0];
            let rotation = take(1)?[0];
            if facing >= 4 || rotation >= 4 {
                return None;
            }
            let has_map = take(1)?[0];
            let map_id = match has_map {
                0 => None,
                1 => Some(u64::from_le_bytes(take(8)?.try_into().ok()?)),
                _ => return None,
            };
            let key_len = u16::from_le_bytes(take(2)?.try_into().ok()?) as usize;
            let item_key = std::str::from_utf8(take(key_len)?).ok()?.to_owned();
            frames.insert(
                [x, y, z],
                FrameEntry {
                    facing,
                    item_key,
                    map_id,
                    rotation,
                },
            );
        }
        if pos != bytes.len() {
            return None;
        }
        Some(Self { frames })
    }
}
