//! 持久编号地图画的 RLE 紧凑字节编解码。

use crate::sheet::{BannerMark, MapSheet, MAX_SCALE, SHEET_PIXELS};

const SHEET_MAGIC: [u8; 4] = *b"MWMS";
const SHEET_VERSION: u8 = 1;

impl MapSheet {
    /// 序列化为带 RLE 像素压缩的紧凑字节流。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(64 + self.banners.len() * 24 + 256);
        out.extend_from_slice(&SHEET_MAGIC);
        out.push(SHEET_VERSION);
        out.extend_from_slice(&self.id.to_le_bytes());
        out.push(self.scale);
        out.push(u8::from(self.locked));
        out.extend_from_slice(&self.center_x.to_le_bytes());
        out.extend_from_slice(&self.center_z.to_le_bytes());
        out.extend_from_slice(&self.version.to_le_bytes());
        put_str(&mut out, &self.dim);
        out.extend_from_slice(&(self.banners.len() as u32).to_le_bytes());
        for b in &self.banners {
            out.extend_from_slice(&b.x.to_le_bytes());
            out.extend_from_slice(&b.z.to_le_bytes());
            out.extend_from_slice(&b.color);
            put_str(&mut out, &b.label);
        }
        let mut runs = self.pixels.chunks_exact(4).peekable();
        while let Some(px) = runs.next() {
            let mut count = 1u16;
            while count < u16::MAX && runs.peek() == Some(&px) {
                runs.next();
                count += 1;
            }
            out.extend_from_slice(&count.to_le_bytes());
            out.extend_from_slice(px);
        }
        out
    }

    /// 从 [`Self::encode`] 的字节流解码。返回 `(地图, 已消费字节数)`。
    pub fn decode(bytes: &[u8]) -> Option<(Self, usize)> {
        let mut cur = Cursor::new(bytes);
        if cur.take(4)? != SHEET_MAGIC || cur.u8()? != SHEET_VERSION {
            return None;
        }
        let id = cur.u64()?;
        let scale = cur.u8()?.min(MAX_SCALE);
        let locked = cur.u8()? != 0;
        let center_x = cur.i64()?;
        let center_z = cur.i64()?;
        let version = cur.u64()?;
        let dim = cur.string()?;
        let banner_len = cur.u32()? as usize;
        if banner_len > 4096 {
            return None;
        }
        let mut banners = Vec::with_capacity(banner_len);
        for _ in 0..banner_len {
            let x = cur.i64()?;
            let z = cur.i64()?;
            let c = cur.take(3)?;
            let label = cur.string()?;
            banners.push(BannerMark {
                x,
                z,
                color: [c[0], c[1], c[2]],
                label,
            });
        }
        let mut pixels = Vec::with_capacity(SHEET_PIXELS * 4);
        while pixels.len() < SHEET_PIXELS * 4 {
            let count = cur.u16()? as usize;
            let px = cur.take(4)?;
            if count == 0 || pixels.len() + count * 4 > SHEET_PIXELS * 4 {
                return None;
            }
            for _ in 0..count {
                pixels.extend_from_slice(px);
            }
        }
        Some((
            Self {
                id,
                dim,
                scale,
                center_x,
                center_z,
                locked,
                version,
                pixels,
                banners,
            },
            cur.pos,
        ))
    }
}

fn put_str(out: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    out.extend_from_slice(&(bytes.len() as u16).to_le_bytes());
    out.extend_from_slice(bytes);
}

struct Cursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(n)?;
        let slice = self.bytes.get(self.pos..end)?;
        self.pos = end;
        Some(slice)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }
    fn i64(&mut self) -> Option<i64> {
        Some(i64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }
    fn string(&mut self) -> Option<String> {
        let len = self.u16()? as usize;
        std::str::from_utf8(self.take(len)?).ok().map(str::to_owned)
    }
}
