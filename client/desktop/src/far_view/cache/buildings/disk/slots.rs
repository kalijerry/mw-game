//! 每个存档独立的定长槽组。文件名只由固定前缀和槽号构成，不拼入外部路径。
use super::Disk;
use mw_save::fast_checksum64;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const HEADER: usize = 16;
const WAYS: u64 = 4;
const FOLDER: &str = "horizon-buildings";

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Marks,
    Index,
}

impl Kind {
    fn layout(self) -> (&'static str, &'static [u8; 8], usize, u64) {
        // 标记比列差分便宜，保留更多维度。容量含包头和尾校验和。
        match self {
            Self::Marks => ("marks", b"MWMARK\x01\0", 128 * 1024, 16),
            Self::Index => ("index", b"MWDIFF\x01\0", 6 * 1024 * 1024, 2),
        }
    }
}

fn regular(path: &Path) -> Option<fs::Metadata> {
    let info = fs::symlink_metadata(path).ok()?;
    info.is_file().then_some(info)
}

impl Disk {
    fn folder(&self) -> Option<PathBuf> {
        let dir = self.root.join(FOLDER);
        if let Err(e) = fs::create_dir(&dir) {
            if e.kind() != std::io::ErrorKind::AlreadyExists {
                return None;
            }
        }
        // 拒绝符号链接和将目录引出存档的重定向。
        (fs::symlink_metadata(&dir).ok()?.is_dir() && dir.canonicalize().ok()? == dir)
            .then_some(dir)
    }

    fn header(&self, kind: Kind) -> [u8; HEADER] {
        let mut bytes = [0; HEADER];
        bytes[..8].copy_from_slice(kind.layout().1);
        bytes[8..].copy_from_slice(&self.owner.to_le_bytes());
        bytes
    }

    // 优先复用同一世界和维度的槽。换维度只有组满才淘汰最旧的一份。
    pub(super) fn slot(&self, dir: &Path, kind: Kind) -> Option<PathBuf> {
        let (name, _, _, groups) = kind.layout();
        let base = (self.owner % groups) * WAYS;
        let mut victim = None;
        for id in base..base + WAYS {
            let path = dir.join(format!("{name}.{id}"));
            let info = regular(&path);
            let modified = info
                .as_ref()
                .and_then(|m| m.modified().ok())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            let mut header = [0; HEADER];
            if info.is_some()
                && File::open(&path)
                    .and_then(|mut f| f.read_exact(&mut header))
                    .is_ok()
                && header == self.header(kind)
            {
                return Some(path);
            }
            if victim.as_ref().is_none_or(|(when, _)| modified < *when) {
                victim = Some((modified, path));
            }
        }
        victim.map(|(_, path)| path)
    }

    pub(super) fn read(&self, kind: Kind) -> Option<Vec<u8>> {
        let path = self.slot(&self.folder()?, kind)?;
        let len = usize::try_from(regular(&path)?.len()).ok()?;
        if !(HEADER + 8..=kind.layout().2).contains(&len) {
            return None;
        }
        let mut file = File::open(path).ok()?;
        let mut header = [0; HEADER];
        file.read_exact(&mut header).ok()?;
        if header != self.header(kind) {
            return None;
        }
        let mut body = vec![0; len - HEADER - 8];
        file.read_exact(&mut body).ok()?;
        let mut checksum = [0; 8];
        file.read_exact(&mut checksum).ok()?;
        (u64::from_le_bytes(checksum) == fast_checksum64(&body)).then_some(body)
    }

    pub(super) fn write(&self, kind: Kind, body: &[u8]) -> Option<()> {
        if body.len() + HEADER + 8 > kind.layout().2 {
            return None;
        }
        let dir = self.folder()?;
        let lock = dir.join("lock");
        let guard = if regular(&lock).is_some() {
            File::options().read(true).write(true).open(lock).ok()?
        } else {
            File::create_new(lock).ok()?
        };
        guard.try_lock().ok()?;
        let dest = self.slot(&dir, kind)?;
        let temp = dir.join("pending");
        if regular(&temp).is_some() {
            fs::remove_file(&temp).ok()?;
        }
        let mut file = File::create_new(&temp).ok()?;
        file.write_all(&self.header(kind)).ok()?;
        file.write_all(body).ok()?;
        file.write_all(&fast_checksum64(body).to_le_bytes()).ok()?;
        drop(file);
        fs::rename(temp, dest).ok()
    }
}
