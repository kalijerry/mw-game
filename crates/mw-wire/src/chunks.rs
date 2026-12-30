//! 区块全量快照、游程增量编解码及帧体选择逻辑。

use crate::{
    codec::{header, put, Input},
    seal, Kind, WireError,
    WireError::*,
    WIRE_VERSION,
};
use mw_world::{BlockId, Chunk, ChunkPos, IdRemap, LocalPos, CHUNK_VOLUME};
use std::collections::{BTreeMap, BTreeSet};

/// 解码后的完整区块快照。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkFull {
    /// 区块坐标。
    pub pos: ChunkPos,
    /// 快照对应的修订号。
    pub rev: u64,
    /// 已重映射为本机方块编号的区块数据。
    pub chunk: Chunk,
}
/// 区块线性下标上的连续同方块游程。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Run {
    /// 起始体素线性下标。
    pub start: u16,
    /// 连续体素数量（须大于 `0`）。
    pub len: u16,
    /// 线上方块编号。
    pub block: u32,
}
/// 两个修订号之间的区块游程增量。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkDelta {
    /// 区块坐标。
    pub pos: ChunkPos,
    /// 增量适用的基准修订号。
    pub base_rev: u64,
    /// 应用增量后的新修订号（须大于 `base_rev`）。
    pub new_rev: u64,
    /// 按起始下标严格递增且不重叠的游程列表。
    pub runs: Vec<Run>,
}

fn width(n: usize) -> usize {
    match n {
        1 => 0,
        2 => 1,
        3..=4 => 2,
        5..=16 => 4,
        17..=256 => 8,
        _ => 16,
    }
}
/// 将完整区块按调色板与位压缩编码为载荷字节；`to_wire` 映射本机方块编号为线上编号。
pub fn encode_full(
    pos: ChunkPos,
    rev: u64,
    chunk: &Chunk,
    to_wire: &dyn Fn(BlockId) -> u32,
) -> Vec<u8> {
    let mut out = header(pos, rev);
    let mut ids = BTreeMap::new();
    let mut palette = Vec::new();
    let mut cells = Vec::with_capacity(CHUNK_VOLUME);
    // 每种方块只在第一次遇到时查一次编号；线上调色板仍按首次出现的顺序排。
    let mut known: Vec<Option<u16>> = vec![None; chunk.palette().len()];
    for i in 0..CHUNK_VOLUME {
        let at = chunk.palette_index(i);
        let ix = *known[at].get_or_insert_with(|| {
            let wire = to_wire(chunk.palette()[at]);
            *ids.entry(wire).or_insert_with(|| {
                palette.push(wire);
                palette.len() as u16 - 1
            })
        });
        cells.push(ix);
    }
    put(&mut out, palette.len() as u64);
    let bits = width(palette.len());
    for block in palette {
        put(&mut out, block.into())
    }
    if bits != 0 {
        out.push(bits as u8);
        for group in cells.chunks_exact(16 / bits) {
            let word = group
                .iter()
                .enumerate()
                .fold(0u16, |v, (i, &n)| v | (n << (bits * i)));
            out.extend(word.to_le_bytes());
        }
    }
    out
}
/// 解码完整区块载荷并校验调色板、位宽与槽位边界；`remap` 将线上编号转换为本机编号。
pub fn decode_full(
    payload: &[u8],
    table_len: u32,
    remap: &IdRemap,
) -> Result<ChunkFull, WireError> {
    let mut input = Input::new(payload)?;
    let (pos, rev) = input.header()?;
    let n = input.small()? as usize;
    if n == 0 || n > CHUNK_VOLUME || n > table_len as usize {
        return Err(BadPalette);
    }
    let mut seen = BTreeSet::new();
    let mut palette = Vec::with_capacity(n);
    for _ in 0..n {
        let wire = input.block(table_len)?;
        if !seen.insert(wire) {
            return Err(BadPalette);
        }
        if !remap.knows(BlockId(wire)) {
            return Err(UnknownBlock(wire));
        }
        palette.push(remap.apply(BlockId(wire)));
    }
    let bits = width(n);
    let mut chunk = Chunk::filled(palette[0]);
    if bits != 0 {
        if input.byte()? as usize != bits {
            return Err(BadPalette);
        }
        let b = input.take(CHUNK_VOLUME * bits / 8)?;
        let mut next = 0;
        for (k, pair) in b.chunks_exact(2).enumerate() {
            let word = u16::from_le_bytes([pair[0], pair[1]]) as usize;
            let span = 16 / bits;
            for i in 0..span {
                let ix = (word >> (bits * i)) & ((1usize << bits) - 1);
                if ix > next || ix >= n {
                    return Err(BadPalette);
                }
                if ix == next {
                    next += 1;
                }
                if ix != 0 {
                    chunk.set(LocalPos::from_index(k * span + i), palette[ix]);
                }
            }
        }
        if next != n {
            return Err(BadPalette);
        }
    }
    input.end()?;
    Ok(ChunkFull { pos, rev, chunk })
}
/// 对比新旧区块在 `to_wire` 映射下的差异，合并为连续游程列表。
pub fn diff(old: &Chunk, new: &Chunk, to_wire: &dyn Fn(BlockId) -> u32) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    for ((_, a), (at, b)) in old.iter().zip(new.iter()) {
        if a == b {
            continue;
        }
        let block = to_wire(b);
        if block == to_wire(a) {
            continue;
        }
        let start = at.index() as u16;
        if let Some(last) = runs.last_mut() {
            if last.start + last.len == start && last.block == block {
                last.len += 1;
                continue;
            }
        }
        runs.push(Run {
            start,
            len: 1,
            block,
        });
    }
    runs
}
/// 将 [`ChunkDelta`] 编码为规范载荷字节；游程乱序、零长或越界时返回空字节数组。
pub fn encode_delta(d: &ChunkDelta) -> Vec<u8> {
    let mut out = header(d.pos, d.base_rev);
    put(&mut out, d.new_rev);
    put(&mut out, d.runs.len() as u64);
    let mut end = 0;
    for run in &d.runs {
        let start = run.start as usize;
        if start < end || run.len == 0 || start + run.len as usize > CHUNK_VOLUME {
            return vec![];
        }
        put(&mut out, (start - end) as u64);
        put(&mut out, run.len.into());
        put(&mut out, run.block.into());
        end = start + run.len as usize;
    }
    out
}
/// 解码区块增量载荷，校验修订号递增、游程顺序与 `table_len` 上界。
pub fn decode_delta(payload: &[u8], table_len: u32) -> Result<ChunkDelta, WireError> {
    let mut input = Input::new(payload)?;
    let (pos, base_rev) = input.header()?;
    let new_rev = input.next_rev(base_rev)?;
    let n = input.small()? as usize;
    if n > CHUNK_VOLUME {
        return Err(BadRun);
    }
    let mut runs = Vec::new();
    let mut end = 0u64;
    for _ in 0..n {
        let start = end.checked_add(input.num()?).ok_or(BadRun)?;
        let len = input.num()?;
        end = start.checked_add(len).ok_or(BadRun)?;
        if len == 0 || end > CHUNK_VOLUME as u64 {
            return Err(BadRun);
        }
        runs.push(Run {
            start: start as u16,
            len: len as u16,
            block: input.block(table_len)?,
        });
    }
    input.end()?;
    Ok(ChunkDelta {
        pos,
        base_rev,
        new_rev,
        runs,
    })
}
/// 校验全部游程合法性后，经 `remap` 映射并写入目标区块；若任意游程非法则整体不修改。
pub fn apply_delta(chunk: &mut Chunk, d: &ChunkDelta, remap: &IdRemap) {
    let mut end = 0;
    for r in &d.runs {
        let start = usize::from(r.start);
        if start < end || r.len == 0 {
            return;
        }
        end = start + usize::from(r.len);
        if end > CHUNK_VOLUME {
            return;
        }
    }
    for r in &d.runs {
        let b = remap.apply(BlockId(r.block));
        for i in r.start..r.start + r.len {
            chunk.set(LocalPos::from_index(i as usize), b);
        }
    }
}
/// 分别封装全量与增量线框并返回较短者；当 `new_rev <= base_rev` 时直接返回全量线框。
pub fn choose(
    old: &Chunk,
    new: &Chunk,
    pos: ChunkPos,
    base_rev: u64,
    new_rev: u64,
    to_wire: &dyn Fn(BlockId) -> u32,
) -> Vec<u8> {
    let full = seal(
        WIRE_VERSION,
        Kind::ChunkFull,
        &encode_full(pos, new_rev, new, to_wire),
    );
    if new_rev <= base_rev {
        return full;
    }
    let d = ChunkDelta {
        pos,
        base_rev,
        new_rev,
        runs: diff(old, new, to_wire),
    };
    let delta = seal(WIRE_VERSION, Kind::ChunkDelta, &encode_delta(&d));
    if delta.len() < full.len() {
        delta
    } else {
        full
    }
}
