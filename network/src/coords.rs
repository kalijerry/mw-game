//! 区块坐标的线上读写和毫米坐标的换算。线上格式同 `mw_world` 的 `put_coord`：32 位时定长，64 位时变长。
use anyhow::{Context, Result};
use mw_world::{coord, floor_to_coord, take_coord, ChunkPos, Coord, CHUNK_SIZE, WIDE};
use tokio::io::{AsyncRead, AsyncReadExt};

/// 变长坐标最多占的字节数。
const LONGEST: usize = 10;
/// 世界边界以内的区块坐标最多占的字节数，用来估请求长度的上限：1000 亿格以内一根轴不过五字节。
pub(crate) const CHUNK_MAX: usize = if WIDE { 15 } else { 12 };

/// 以格为单位的位置换成毫米，向下取整；不是数或坐标类型装不下时为空。
pub(crate) fn to_mm(at: [f64; 3]) -> Option<[Coord; 3]> {
    let [x, y, z] = at.map(|v| floor_to_coord(v * 1000.0));
    Some([x?, y?, z?])
}

/// 毫米位置所在的区块。
pub(crate) fn chunk_of_mm(at: [Coord; 3]) -> ChunkPos {
    let [x, y, z] = at.map(|v| v.div_euclid(coord(CHUNK_SIZE * 1000)));
    ChunkPos::new(x, y, z)
}

/// 写一个区块坐标。
pub(crate) fn put_chunk(out: &mut Vec<u8>, c: ChunkPos) {
    for v in [c.x, c.y, c.z] {
        mw_world::put_coord(out, v);
    }
}

/// 从已收齐的字节开头读一个区块坐标，并把 `input` 移到其后。
pub(crate) fn take_chunk(input: &mut &[u8]) -> Result<ChunkPos> {
    let mut next = || take_coord(input).context("bad chunk position");
    Ok(ChunkPos::new(next()?, next()?, next()?))
}

/// 把连接上的一个区块坐标原样接到 `out` 后面，内容留给 [`take_chunk`] 校验。
pub(crate) async fn copy_chunk(
    reader: &mut (impl AsyncRead + Unpin),
    out: &mut Vec<u8>,
) -> Result<()> {
    if !WIDE {
        let mut raw = [0; 12];
        reader.read_exact(&mut raw).await?;
        out.extend(raw);
        return Ok(());
    }
    for _ in 0..3 {
        for _ in 0..LONGEST {
            let b = reader.read_u8().await?;
            out.push(b);
            if b < 0x80 {
                break;
            }
        }
    }
    Ok(())
}

/// 从连接上读一个区块坐标。
pub(crate) async fn read_chunk(reader: &mut (impl AsyncRead + Unpin)) -> Result<ChunkPos> {
    let mut raw = Vec::with_capacity(3 * LONGEST);
    copy_chunk(reader, &mut raw).await?;
    let mut rest = &raw[..];
    let chunk = take_chunk(&mut rest)?;
    anyhow::ensure!(rest.is_empty(), "bad chunk position");
    Ok(chunk)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::HORIZONTAL_LIMIT;

    #[tokio::test]
    async fn chunks_survive_the_wire_at_both_ends_of_the_range() {
        let ends = [
            ChunkPos::new(Coord::MIN, -1, Coord::MAX),
            ChunkPos::new(0, 7, -300),
        ];
        let mut out = Vec::new();
        ends.iter().for_each(|&c| put_chunk(&mut out, c));
        let edge = ChunkPos::new(
            HORIZONTAL_LIMIT as Coord / 16,
            -4096,
            -HORIZONTAL_LIMIT as Coord / 16,
        );
        let mut far = Vec::new();
        put_chunk(&mut far, edge);
        assert!(far.len() <= CHUNK_MAX);
        let (mut slice, mut stream) = (&out[..], &out[..]);
        for want in ends {
            assert_eq!(take_chunk(&mut slice).unwrap(), want);
            assert_eq!(read_chunk(&mut stream).await.unwrap(), want);
        }
        assert!(slice.is_empty() && stream.is_empty());
        assert!(read_chunk(&mut &out[..2]).await.is_err());
        assert!(take_chunk(&mut &out[..2]).is_err());
    }
}
