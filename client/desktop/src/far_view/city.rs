//! 本地城市的 4 米屋顶与地表，只在远景线程读取当前视野覆盖的页。
use super::{BlockColors, Coord, Spot, CELL, FALLBACK_COLOR, REACH};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

const PAGE: usize = 2048;
const EDGE: Coord = 128;

pub(super) struct City {
    file: File,
    origin: [Coord; 2],
    size: [Coord; 2],
    colors: Vec<[u8; 3]>,
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "城市远景格式不符")
}

impl City {
    pub(super) fn open(path: &Path, colors: &BlockColors) -> io::Result<Self> {
        let mut file = File::open(path)?;
        let mut page = [0u8; PAGE];
        file.read_exact(&mut page)?;
        let rest = &page[8..];
        let origin = [0, 8].map(|i| Coord::from_le_bytes(rest[i..i + 8].try_into().unwrap()));
        let size =
            [16, 20].map(|i| Coord::from(u32::from_le_bytes(rest[i..i + 4].try_into().unwrap())));
        let len = usize::from(u16::from_le_bytes([rest[24], rest[25]]));
        let expected = size[0]
            .checked_mul(size[1])
            .and_then(|n| n.checked_add(1))
            .and_then(|n| (n as u64).checked_mul(PAGE as u64))
            .ok_or_else(invalid)?;
        if &page[..8] != b"MWCITY01"
            || size.contains(&0)
            || expected != file.metadata()?.len()
            || origin
                .iter()
                .any(|n| n.unsigned_abs() > u64::from(u32::MAX))
            || CELL != 4
        {
            return Err(invalid());
        }
        let names = std::str::from_utf8(rest.get(26..26 + len).ok_or_else(invalid)?)
            .map_err(|_| invalid())?;
        let colors: Vec<_> = names
            .split_ascii_whitespace()
            .map(|name| colors.get(name).unwrap_or(FALLBACK_COLOR))
            .collect();
        if colors.is_empty() || colors.len() > 128 {
            return Err(invalid());
        }
        Ok(Self {
            file,
            origin,
            size,
            colors,
        })
    }

    /// 每行只寻址一次。按 128 米对齐，4096 米视野最多读 33×33 页。
    pub(super) fn window(
        &mut self,
        start: [Coord; 2],
        expired: impl Fn() -> bool,
    ) -> io::Result<Window<'_>> {
        let span = (REACH * 2.) as Coord;
        let clip = |i: usize, offset: Coord| {
            ((start[i] + offset).div_euclid(EDGE) - self.origin[i]).clamp(0, self.size[i])
        };
        let [x, z] = [0, 1].map(|i| clip(i, 0));
        let [end_x, end_z] = [0, 1].map(|i| clip(i, span + EDGE - 1));
        let width = (end_x - x) as usize;
        let mut rows = Vec::new();
        if width > 0 {
            for rz in z..end_z {
                if expired() {
                    break;
                }
                let offset = (1 + rz * self.size[0] + x) as u64 * PAGE as u64;
                self.file.seek(SeekFrom::Start(offset))?;
                let mut row = vec![0; PAGE * width];
                self.file.read_exact(&mut row)?;
                rows.push(row);
            }
        }
        Ok(Window {
            rows,
            colors: &self.colors,
            origin: [self.origin[0] + x, self.origin[1] + z],
        })
    }
}

pub(super) struct Window<'a> {
    rows: Vec<Vec<u8>>,
    colors: &'a [[u8; 3]],
    origin: [Coord; 2],
}

impl Window<'_> {
    pub(super) fn sample(&self, x: Coord, z: Coord) -> Option<Spot> {
        let row = self
            .rows
            .get((z.div_euclid(EDGE) - self.origin[1]) as usize)?;
        let page = (x.div_euclid(EDGE) - self.origin[0]) as usize;
        if page >= row.len() / PAGE {
            return None;
        }
        let [dx, dz] = [x, z].map(|v| v.rem_euclid(EDGE) as usize);
        let chunk = dz / 16 * 8 + dx / 16;
        let sample = dz % 16 / 4 * 4 + dx % 16 / 4;
        let i = page * PAGE + (chunk * 16 + sample) * 2;
        let value = u16::from_le_bytes([row[i], row[i + 1]]);
        let top = value & 511;
        if !(1..=384).contains(&top) {
            return None;
        }
        let color = *self.colors.get(usize::from(value >> 9))?;
        Some(Spot {
            top: f32::from(top),
            color,
            water: None,
            tree: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_negative_coordinates_and_rejects_invalid_indices() {
        let mut row = vec![0; PAGE * 2];
        row[PAGE - 2..PAGE].copy_from_slice(&(383u16 | 1 << 9).to_le_bytes());
        row[PAGE..PAGE + 2].copy_from_slice(&(16u16 | 2 << 9).to_le_bytes());
        let window = Window {
            rows: vec![row],
            colors: &[[0; 3], [21, 30, 47]],
            origin: [-1, -1],
        };
        let found = window.sample(-2, -2).unwrap();
        assert_eq!((found.top, found.color), (383., [21, 30, 47]));
        assert!(window.sample(-130, -2).is_none());
        assert!(window.sample(-2, 2).is_none());
        assert!(window.sample(2, -126).is_none());
        assert!(window.sample(-8, -8).is_none());
    }

    #[test]
    fn page_window_moves_and_cancels() {
        let path = std::env::temp_dir().join(format!("city-view-{}.bin", std::process::id()));
        let mut bytes = vec![0; PAGE * 4];
        bytes[..8].copy_from_slice(b"MWCITY01");
        bytes[8..16].copy_from_slice(&Coord::from(-1).to_le_bytes());
        bytes[24..28].copy_from_slice(&3u32.to_le_bytes());
        bytes[28..32].copy_from_slice(&1u32.to_le_bytes());
        bytes[32..34].copy_from_slice(&10u16.to_le_bytes());
        bytes[34..44].copy_from_slice(b"base:grass");
        bytes[3 * PAGE] = 114;
        std::fs::write(&path, &bytes).unwrap();
        let mut city = City::open(&path, &BlockColors::default()).unwrap();
        assert!(city.window([-1, 0], || true).unwrap().rows.is_empty());
        let window = city.window([128, 0], || false).unwrap();
        assert_eq!(window.rows[0].len(), PAGE);
        assert_eq!(window.sample(130, 2).unwrap().top, 114.);
        assert!(city.window([-8192, 0], || false).unwrap().rows.is_empty());
        drop(city);
        std::fs::write(&path, &bytes[..PAGE]).unwrap();
        assert!(City::open(&path, &BlockColors::default()).is_err());
        std::fs::remove_file(path).unwrap();
    }
}
