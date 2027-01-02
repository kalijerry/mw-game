//! 两套本地文件。偏好随客户端设置，原生授权只用当前桌面用户的专用目录。
use super::{label, Result};
use serde_json::{json, Value};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

fn fail(e: std::io::Error) -> String {
    e.to_string()
}

pub(super) fn read(path: &Path) -> Result<Value> {
    let mut bytes = vec![];
    File::open(path)
        .map_err(fail)?
        .take(1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(fail)?;
    if bytes.len() > 1024 * 1024 {
        return Err(label("invalid"));
    }
    serde_json::from_slice(&bytes).map_err(|e| e.to_string())
}

pub(super) fn write(path: &Path, v: &Value) -> Result<()> {
    let parent = path.parent().ok_or_else(|| label("invalid"))?;
    fs::create_dir_all(parent).map_err(fail)?;
    let body = serde_json::to_vec_pretty(v).map_err(|e| e.to_string())?;
    if body.len() > 1024 * 1024 {
        return Err(label("invalid"));
    }
    let id = std::process::id();
    let name = path
        .file_name()
        .ok_or_else(|| label("invalid"))?
        .to_string_lossy();
    let tmp = parent.join(format!(".{name}-{id}.tmp"));
    let mut f = File::create_new(&tmp).map_err(fail)?;
    let result = f.write_all(&body).and_then(|_| f.sync_all());
    drop(f);
    let result = result.and_then(|_| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result.map_err(fail)
}

pub(super) fn folder(parent: &Path, name: &str) -> Result<PathBuf> {
    for n in 1..10000 {
        let path = parent.join(format!("{name}-{n:03}"));
        match fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(fail(e)),
        }
    }
    Err(label("invalid"))
}

/// 文件写全并落盘后才准许加载。独占句柄区分其它仍在运行的客户端。
pub(super) struct Running {
    handle: Option<File>,
    file: PathBuf,
}
impl Running {
    pub fn start(root: &Path, info: &Value) -> Result<Self> {
        fs::create_dir_all(root).map_err(fail)?;
        let file = root.join(format!("active-{}.json", std::process::id()));
        let mut handle = OpenOptions::new()
            .create_new(true)
            .write(true)
            .share_mode(0)
            .open(&file)
            .map_err(fail)?;
        handle
            .write_all(info.to_string().as_bytes())
            .and_then(|_| handle.sync_all())
            .map_err(fail)?;
        Ok(Self {
            handle: Some(handle),
            file,
        })
    }

    pub fn previous(root: &Path) -> Option<String> {
        let mut names = vec![];
        for item in fs::read_dir(root).ok()?.flatten() {
            let path = item.path();
            let file = item.file_name();
            let name = file.to_string_lossy();
            if !name.starts_with("active-") || !name.ends_with(".json") {
                continue;
            }
            if File::open(&path).is_err() {
                continue;
            }
            let info = read(&path).unwrap_or(json!({}));
            names.push(info["modules"].as_str().unwrap_or("?").to_owned());
            let _ = fs::remove_file(&path);
        }
        (!names.is_empty()).then(|| names.join(", "))
    }
}
impl Drop for Running {
    fn drop(&mut self) {
        self.handle.take();
        if !std::thread::panicking() {
            let _ = fs::remove_file(&self.file);
        }
    }
}

/// 保留上次有效版本。写入失败时调用方仍有内存草稿可重试。
pub(super) struct Preferences {
    pub root: Result<PathBuf>,
    pub data: Value,
}

impl Preferences {
    pub fn load() -> (Self, String) {
        let mut root = crate::storage::directory().map(|dir| dir.join("lighting-v1.json"));
        let mut data = json!({"format":1,"sources":{},"profiles":{}});
        let mut notice = String::new();
        if let Ok(path) = &root {
            if path.exists() {
                match read(path) {
                    Ok(v)
                        if v["format"] == 1
                            && v["sources"].is_object()
                            && v["profiles"].is_object() =>
                    {
                        data = v
                    }
                    _ => {
                        notice = format!("{} · {}", label("invalid"), path.display());
                        root = Err(notice.clone());
                    }
                }
            }
        }
        (Self { root, data }, notice)
    }
    pub fn save(&mut self, v: Value) -> Result<()> {
        write(self.root.as_ref().map_err(Clone::clone)?, &v)?;
        self.data = v;
        Ok(())
    }
}
