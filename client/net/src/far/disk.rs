//! 远景缓存按证书身份与维度隔离，文件名不受服务端字符串控制。命中后仍须向权威端验证摘要。
use super::{Key, Tile};
use mw_network::far_stream::MAX_BYTES;
use std::fs::{self, File};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

const SERVERS: usize = 4;
const FILES: usize = 192;
const MAX_ID: usize = 1024;

fn hash(t: impl Hash) -> String {
    let mut h = DefaultHasher::new();
    t.hash(&mut h);
    format!("{:016x}", h.finish())
}

// 锁内按访问顺序保存定宽文件名，不依赖空文件重写是否更新时间、文件系统精度或系统时钟。
type Tag = [u8; 16];

fn order(dir: &Path) -> Vec<Tag> {
    let mut raw = Vec::new();
    let Ok(file) = File::open(dir.join("seen")) else {
        return Vec::new();
    };
    if file
        .take((FILES * 16 + 1) as u64)
        .read_to_end(&mut raw)
        .is_err()
        || !raw.len().is_multiple_of(16)
    {
        return Vec::new();
    }
    raw.chunks_exact(16)
        .map(|part| part.try_into().unwrap())
        .collect()
}

fn remember(dir: &Path, child: &Path, limit: usize) -> io::Result<()> {
    let name: Tag = child
        .file_name()
        .unwrap()
        .as_encoded_bytes()
        .try_into()
        .unwrap();
    let mut recent = order(dir);
    recent.retain(|tag| *tag != name);
    if limit > 0 {
        recent.push(name);
        recent.drain(..recent.len().saturating_sub(limit));
    }
    fs::write(dir.join("seen"), recent.as_flattened())
}

/// 只清理本格式的直接子文件，其他文件和符号链接不跟随。
fn entries(dir: &Path, folders: bool) -> io::Result<Vec<(usize, PathBuf)>> {
    let recent = order(dir);
    let mut all = Vec::new();
    for f in fs::read_dir(dir)? {
        let f = f?;
        let name = f.file_name();
        let name = name.to_string_lossy();
        if name.len() != 16 || !name.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        let kind = f.file_type()?;
        if (folders && kind.is_dir()) || (!folders && kind.is_file()) {
            let rank = recent
                .iter()
                .position(|tag| tag.as_slice() == name.as_bytes())
                .map_or(0, |i| i + 1);
            all.push((rank, f.path()));
        }
    }
    all.sort_unstable();
    Ok(all)
}

fn clear(path: &Path) -> io::Result<()> {
    for (_, f) in entries(path, false)? {
        fs::remove_file(f)?;
    }
    for name in ["seen", "new"] {
        let _ = fs::remove_file(path.join(name));
    }
    fs::remove_dir(path)
}

/// 多服缓存。每服跨维度合计最多 192 个压缩瓦片，最近使用的四个服务器留下。
pub struct Disk {
    root: PathBuf,
    server: PathBuf,
    identity: Vec<u8>,
}

impl Disk {
    /// 在调用方的专用缓存目录中按身份与维度分区。
    pub fn new(root: PathBuf, server: &str, dimension: &str) -> Self {
        let path = root.join(hash(server));
        let identity = format!("far1:{}:{server}{dimension}", server.len()).into_bytes();
        Self {
            root,
            server: path,
            identity,
        }
    }

    fn file(&self, key: Key) -> PathBuf {
        self.server.join(hash((&self.identity, key)))
    }

    fn touch(&self, file: &Path) -> io::Result<()> {
        remember(&self.server, file, FILES)?;
        remember(&self.root, &self.server, SERVERS)
    }
    fn lock(&self) -> io::Result<File> {
        fs::create_dir_all(&self.root)?;
        let lock = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.root.join("lock"))?;
        lock.try_lock().map_err(io::Error::other)?;
        Ok(lock)
    }

    /// 移除该服全部维度的远景，其他身份的缓存保持不动。
    pub fn invalidate(&self) -> io::Result<()> {
        let _lock = self.lock()?;
        if self.server.try_exists()? {
            clear(&self.server)?;
            remember(&self.root, &self.server, 0)?;
        }
        Ok(())
    }

    /// 损坏、锁繁忙或缓存未命中时重新向服务端请求整片。
    pub fn load(&self, key: Key) -> Option<Tile> {
        let _lock = self.lock().ok()?;
        if self.identity.len() > MAX_ID {
            return None;
        }
        let file = self.file(key);
        let mut raw = Vec::new();
        File::open(&file)
            .ok()?
            .take((MAX_BYTES + MAX_ID + 1) as u64)
            .read_to_end(&mut raw)
            .ok()?;
        let tile = Tile::decode(key, raw.strip_prefix(self.identity.as_slice())?).ok()?;
        self.touch(&file).ok()?;
        Some(tile)
    }

    /// 先写临时文件再发布，配额满时淘汰最久没有访问的项。
    pub fn store(&self, tile: &Tile) -> io::Result<()> {
        let _lock = self.lock()?;
        if self.identity.len() > MAX_ID {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let file = self.file(tile.key());
        if !self.server.try_exists()? {
            let old = entries(&self.root, true)?;
            for (_, path) in old.iter().take((old.len() + 1).saturating_sub(SERVERS)) {
                clear(path)?;
            }
            fs::create_dir(&self.server)?;
        }
        if !file.try_exists()? {
            let old = entries(&self.server, false)?;
            for (_, path) in old.iter().take((old.len() + 1).saturating_sub(FILES)) {
                fs::remove_file(path)?;
            }
        }
        let temp = self.server.join("new");
        let mut out = File::create(&temp)?;
        out.write_all(&self.identity)?;
        out.write_all(&tile.encode())?;
        drop(out);
        fs::rename(temp, &file)?;
        self.touch(&file)
    }
}
