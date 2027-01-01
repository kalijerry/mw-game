//! 离线导出仅需 8 位 RGB、无滤波、无压缩的 PNG。浏览器瓦片库不依赖此模块。
use std::io::{self, Write};

fn chunk(writer: &mut impl Write, kind: &[u8; 4], bytes: &[u8]) -> io::Result<()> {
    writer.write_all(&(bytes.len() as u32).to_be_bytes())?;
    writer.write_all(kind)?;
    writer.write_all(bytes)?;
    let mut crc = u32::MAX;
    for b in kind.iter().chain(bytes) {
        crc ^= u32::from(*b);
        for _ in 0..8 {
            crc = if crc & 1 == 0 {
                crc >> 1
            } else {
                (crc >> 1) ^ 0xedb8_8320
            };
        }
    }
    writer.write_all(&(!crc).to_be_bytes())
}

fn store(raw: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    let mut blocks = raw.chunks(65535).peekable();
    while let Some(block) = blocks.next() {
        let n = block.len() as u16;
        out.push(u8::from(blocks.peek().is_none()));
        out.extend_from_slice(&n.to_le_bytes());
        out.extend_from_slice(&(!n).to_le_bytes());
        out.extend_from_slice(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in raw {
        a = (a + u32::from(x)) % 65521;
        b = (b + a) % 65521;
    }
    out.extend_from_slice(&(b << 16 | a).to_be_bytes());
    out
}

pub fn write(
    mut writer: impl Write,
    side: usize,
    pixel: impl Fn(usize) -> [u8; 3],
) -> io::Result<()> {
    let mut header = Vec::new();
    for _ in 0..2 {
        header.extend_from_slice(&(side as u32).to_be_bytes());
    }
    header.extend_from_slice(&[8, 2, 0, 0, 0]);
    writer.write_all(b"\x89PNG\r\n\x1a\n")?;
    chunk(&mut writer, b"IHDR", &header)?;
    let mut raw = Vec::with_capacity(side * (side * 3 + 1));
    for y in 0..side {
        raw.push(0);
        for x in 0..side {
            raw.extend_from_slice(&pixel(y * side + x));
        }
    }
    chunk(&mut writer, b"IDAT", &store(&raw))?;
    chunk(&mut writer, b"IEND", &[])
}
