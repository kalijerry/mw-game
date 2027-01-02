//! 无种子远景。一个请求订阅一个步长瓦片并携带上一份摘要，重试或重连可直接续传。
//! 队列只读取权威位置、生成器引用和地形流水，昂贵的地表取样和压缩留在工作线程。

mod budget;
mod cache;
mod host;
mod overlay;
mod watch;
pub(super) use watch::Watch;
pub(crate) use watch::WATCH;
#[cfg(test)]
mod tests;
mod wire;

use anyhow::{ensure, Result};
pub use budget::StreamLimits;
pub(super) use cache::ServerCache;
pub(super) use host::Query;
use mw_coord::Coord;

pub(crate) const REQUEST: &[u8; 4] = b"MWF4";
/// 瓦片每边的采样数。
pub const SIDE: usize = 64;
/// 线上和磁盘单个压缩记录的最大字节数。
pub const MAX_BYTES: usize = 96 * 1024;
const COUNT: usize = SIDE * SIDE;
const MAX_NAMES: usize = 256;
const NAME_BYTES: usize = 128;

/// 格网编号，步长为 1 到 128 之间的二次幂。维度与代次由联机会话携带。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key {
    /// 瓦片坐标，按向下取整划分。
    pub at: [Coord; 2],
    /// 两个样本间隔的方块数。
    pub step: u8,
}

impl Key {
    /// 验证步长及整块世界边界，返回西北角。
    pub fn origin(self) -> Result<[Coord; 2]> {
        ensure!(self.step.is_power_of_two(), "invalid far stride");
        let size = self.span();
        let limit = mw_world::HORIZONTAL_LIMIT / size;
        ensure!(
            self.at.iter().all(|p| (-limit..limit).contains(p)),
            "far tile outside world"
        );
        Ok(self.at.map(|p| p * size))
    }

    /// 每边实际覆盖格数。
    pub fn span(self) -> Coord {
        Coord::from(self.step) * SIDE as Coord
    }

    /// 对齐的样本下标，坐标不在本瓦片时为空。
    pub fn slot(self, x: Coord, z: Coord) -> Option<usize> {
        let size = self.span();
        if size == 0 || [x.div_euclid(size), z.div_euclid(size)] != self.at {
            return None;
        }
        let step = Coord::from(self.step);
        Some((x.rem_euclid(size) / step + z.rem_euclid(size) / step * SIDE as Coord) as usize)
    }
}

/// 建筑叠加后的修订及完整内容摘要。变更、跨服、缓存损坏均不能复用错误基线。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct EditIndex {
    /// 此瓦片在服务端的内容版本。
    pub version: u64,
    /// 完整调色板与地表摘要。
    pub digest: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
struct Column {
    y: Coord,
    paint: u16,
}

/// 已校验的步长地表。调色板仅追加，建筑改动与地形使用同一索引空间。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tile {
    key: Key,
    index: EditIndex,
    palette: Vec<String>,
    columns: Vec<Column>,
}

impl Tile {
    /// 瓦片键。
    pub fn key(&self) -> Key {
        self.key
    }
    /// 下次订阅携带的摘要。
    pub fn index(&self) -> EditIndex {
        self.index
    }
    /// 方块外观名表。
    pub fn palette(&self) -> &[String] {
        &self.palette
    }
    /// 世界坐标所在样本的顶面方块高度和外观。
    pub fn sample(&self, x: Coord, z: Coord) -> Option<(Coord, &str)> {
        let c = self.columns.get(self.key.slot(x, z)?)?;
        Some((c.y, &self.palette[usize::from(c.paint)]))
    }
    /// 生成可独立恢复的有界磁盘记录。
    pub fn encode(&self) -> Vec<u8> {
        wire::full(self)
    }
    /// 校验并恢复磁盘记录。不能接受依赖旧基线的差分。
    pub fn decode(key: Key, bytes: &[u8]) -> Result<Self> {
        match wire::read(key, bytes, None)? {
            Reply::Tile(tile) => Ok(tile),
            _ => anyhow::bail!("expected a complete far tile"),
        }
    }
}

/// 服务端答复。只有首张或无法续传时下发整片。
#[derive(Debug)]
pub enum Reply {
    /// 首次下发或重置基线。
    Tile(Tile),
    /// 校验基线并合入仅增调色板和建筑差分后的结果。
    Edit(Tile),
    /// 摘要仍有效。
    Current,
    /// 已超限，至少等待这么多毫秒。
    Wait(u16),
    /// 没有可用生成器、不在可见范围或尚未入场。
    Unavailable,
}
