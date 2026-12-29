//! 创造快捷栏预设的本地持久化：固定写在数据目录的 `hotbar_presets.txt`。
//! 读取前强校验文件字节上限防畸形文件 OOM，写入采用临时文件原子替换。
#![forbid(unsafe_code)]

use super::{directory, reason};
use mw_play::{HotbarPresets, MAX_PRESET_FILE_BYTES};
use mw_ui::i18n::tr_args;
use std::{fs, io, path::Path};

const FILE: &str = "hotbar_presets.txt";

/// 从数据目录加载 9 套快捷栏预设；缺失返回空库，超限或损坏返回空库与可读提示。
pub fn load_hotbar_presets() -> (HotbarPresets, Option<String>) {
    let Ok(dir) = directory() else {
        return (HotbarPresets::empty(), None);
    };
    load_from(&dir)
}

pub(crate) fn load_from(dir: &Path) -> (HotbarPresets, Option<String>) {
    let path = dir.join(FILE);
    let meta = match fs::metadata(&path) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return (HotbarPresets::empty(), None),
        Err(e) => return (HotbarPresets::empty(), Some(reason(&e))),
    };
    if meta.len() > MAX_PRESET_FILE_BYTES as u64 {
        return (
            HotbarPresets::empty(),
            Some("hotbar_presets.txt exceeds size limit".into()),
        );
    }
    let text = match fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) => return (HotbarPresets::empty(), Some(reason(&e))),
    };
    match HotbarPresets::decode(&text) {
        Ok(presets) => (presets, None),
        Err(e) => (HotbarPresets::empty(), Some(e)),
    }
}

/// 将 9 套快捷栏预设原子写入数据目录。
pub fn save_hotbar_presets(presets: &HotbarPresets) -> Result<(), String> {
    let dir = directory()?;
    save_to(&dir, presets)
}

pub(crate) fn save_to(dir: &Path, presets: &HotbarPresets) -> Result<(), String> {
    let text = presets.encode()?;
    write_atomic(dir, &text)
        .map_err(|e| tr_args("build_qol.preset.save_failed", &[("error", &reason(&e))]))
}

fn write_atomic(dir: &Path, json: &str) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let temp = dir.join(format!("hotbar_presets-{}.tmp", std::process::id()));
    fs::write(&temp, json)?;
    let res = fs::rename(&temp, dir.join(FILE));
    if res.is_err() {
        let _ = fs::remove_file(&temp);
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mw-presets-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn oversized_and_malformed_preset_files_are_rejected_safely() {
        let dir = temp_dir("bounds");
        let path = dir.join(FILE);
        fs::write(&path, vec![b' '; MAX_PRESET_FILE_BYTES + 1]).unwrap();
        let (loaded, err) = load_from(&dir);
        assert!(err.is_some());
        assert!(loaded.is_empty_preset(0));

        fs::write(&path, r#"{"version":1,"presets":[]}"#).unwrap();
        let (loaded, err) = load_from(&dir);
        assert!(err.is_some());
        assert!(loaded.is_empty_preset(0));
        let _ = fs::remove_dir_all(&dir);
    }
}
