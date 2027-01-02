//! 远景磁盘缓存。固定数量的槽按世界身份和块坐标分组，组满就替换最旧的一槽。

use super::cache::{Tile, SIDE};
use super::cache_codec::{decode, encode, BYTES};
use mw_horizon::CELL;
use mw_world::Coord;
use std::fs::{self, File};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::time::SystemTime;

const GROUPS: u64 = 128;
const WAYS: u64 = 4;
const PAYLOAD: usize = SIDE * SIDE * BYTES;
const HEADER: usize = 61;
const CHECKSUM: usize = 8;
const FILE_BYTES: usize = HEADER + PAYLOAD + CHECKSUM;
// 修改原始地表取样语义或编码时递增，包括自然小村、树和颜色的变动。
const FORMAT: &[u8; 8] = b"MWHZN\x03\0\0";

#[derive(Clone, Copy)]
pub(super) struct Key {
    seed: i64,
    version: u32,
    flat: bool,
    colors: u64,
    definition: Option<u64>,
}

impl Key {
    pub(super) fn new((seed, version, flat): (i64, u32, bool), colors: u64) -> Self {
        Self {
            seed,
            version,
            flat,
            colors,
            definition: None,
        }
    }

    pub(super) fn with_definition(mut self, definition: Option<u64>) -> Self {
        self.definition = definition;
        self
    }

    fn header(self, at: [Coord; 2]) -> [u8; HEADER] {
        let mut header = [0; HEADER];
        header[..8].copy_from_slice(FORMAT);
        header[8..16].copy_from_slice(&self.seed.to_le_bytes());
        header[16..20].copy_from_slice(&self.version.to_le_bytes());
        header[20] = b'M'; // 当前只有主世界提供远景取样。
        header[21] = u8::from(self.flat);
        header[22..30].copy_from_slice(&self.colors.to_le_bytes());
        header[30..38].copy_from_slice(&at[0].to_le_bytes());
        header[38..46].copy_from_slice(&at[1].to_le_bytes());
        header[46..50].copy_from_slice(&CELL.to_le_bytes());
        header[50..52].copy_from_slice(&(SIDE as u16).to_le_bytes());
        if let Some(digest) = self.definition {
            header[52] = 1;
            header[53..].copy_from_slice(&digest.to_le_bytes());
        }
        header
    }
}

fn hash(value: impl Hash) -> u64 {
    let mut hash = DefaultHasher::new();
    value.hash(&mut hash);
    hash.finish()
}

pub(super) struct Disk {
    root: PathBuf,
    key: Key,
}

impl Disk {
    pub(super) fn new(root: PathBuf, key: Key) -> Self {
        Self { root, key }
    }

    /// 同目录里的客户端共用锁和暂存名。锁繁忙或磁盘不可用时直接取样。
    pub(super) fn lock(&self) -> Option<File> {
        fs::create_dir_all(&self.root).ok()?;
        let guard = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.root.join("lock"))
            .ok()?;
        guard.try_lock().ok()?;
        Some(guard)
    }

    fn slots(&self, header: &[u8; HEADER]) -> impl Iterator<Item = PathBuf> + '_ {
        let group = hash(header) % GROUPS;
        (0..WAYS).map(move |way| self.root.join(format!("{}.sample", group * WAYS + way)))
    }

    pub(super) fn load(&self, at: [Coord; 2]) -> Option<Tile> {
        let header = self.key.header(at);
        let mut matches = self.slots(&header).filter_map(|path| {
            let mut file = File::open(path).ok()?;
            let mut found = [0; HEADER];
            file.read_exact(&mut found).ok()?;
            (found == header).then_some(file)
        });
        matches.find_map(|mut file| {
            if file.metadata().ok()?.len() != FILE_BYTES as u64 {
                return None;
            }
            let mut payload = vec![0; PAYLOAD];
            let mut checksum = [0; CHECKSUM];
            file.read_exact(&mut payload).ok()?;
            file.read_exact(&mut checksum).ok()?;
            if hash((&header, payload.as_slice())) != u64::from_le_bytes(checksum) {
                return None;
            }
            let mut tile = Tile::empty(at);
            for (cell, bytes) in tile.cells.iter_mut().zip(payload.chunks_exact(BYTES)) {
                *cell =
                    decode(bytes)?.map_or_else(std::sync::OnceLock::new, std::sync::OnceLock::from);
            }
            Some(tile)
        })
    }

    pub(super) fn save<'a>(&self, tiles: impl Iterator<Item = &'a Tile>) {
        let mut payload = vec![0; PAYLOAD];
        for tile in tiles {
            if self.write(tile, &mut payload).is_err() {
                return;
            }
        }
    }

    fn write(&self, tile: &Tile, payload: &mut [u8]) -> io::Result<()> {
        let header = self.key.header(tile.at);
        let path = self.slot_for_write(&header);
        for (bytes, cell) in payload.chunks_exact_mut(BYTES).zip(tile.cells.iter()) {
            encode(cell.get(), bytes);
        }
        let temporary = self.root.join("pending");
        let mut file = File::create(&temporary)?;
        file.write_all(&header)?;
        file.write_all(payload)?;
        file.write_all(&hash((&header, &*payload)).to_le_bytes())?;
        drop(file);
        fs::rename(temporary, path)
    }

    fn slot_for_write(&self, header: &[u8; HEADER]) -> PathBuf {
        let mut oldest = None;
        let mut vacant = None;
        for path in self.slots(header) {
            let Ok(mut file) = File::open(&path) else {
                vacant.get_or_insert(path);
                continue;
            };
            let mut found = [0; HEADER];
            if file.read_exact(&mut found).is_err() {
                vacant.get_or_insert(path);
            } else if found == *header {
                return path;
            } else {
                let time = file
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(SystemTime::UNIX_EPOCH);
                if oldest.as_ref().is_none_or(|(earlier, _)| time < *earlier) {
                    oldest = Some((time, path));
                }
            }
        }
        vacant.unwrap_or_else(|| oldest.expect("a cache group has slots").1)
    }
}
