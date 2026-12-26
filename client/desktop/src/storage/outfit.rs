//! 保存本机衣橱的选择。文件只记标识，不把模型、显示名或动画状态写进世界。

use super::{directory, reason};
use mw_scene::voxel::figure::wardrobe::valid_id;
use std::fs;
use std::io::{self, Read};
use std::path::Path;

const FILE: &str = "outfit.txt";

/// 首次运行或偏好损坏时使用默认外观。
pub(crate) fn load_outfit() -> Option<String> {
    read(&directory().ok()?)
}

fn read(dir: &Path) -> Option<String> {
    let mut id = String::new();
    // 多取一个字节，让超长文件整体失效，避免截成另一套外观。
    fs::File::open(dir.join(FILE))
        .ok()?
        .take(49)
        .read_to_string(&mut id)
        .ok()?;
    valid_id(&id).then_some(id)
}

/// 选择立即生效，写入失败时由调用方告知玩家。
pub(crate) fn save_outfit(id: &str) -> Result<(), String> {
    write(&directory()?, id).map_err(|error| reason(&error))
}

fn write(dir: &Path, id: &str) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let temp = dir.join(format!("outfit-{}.tmp", std::process::id()));
    let result = fs::write(&temp, id).and_then(|()| fs::rename(&temp, dir.join(FILE)));
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_choice_survives_switches_and_ignores_corrupt_preferences() {
        let root = std::env::temp_dir().join(format!("mw-outfit-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        assert_eq!(read(&root), None);
        for id in ["smith", "star_02-wind"] {
            write(&root, id).unwrap();
            assert_eq!(read(&root).as_deref(), Some(id));
        }
        let path = root.join(FILE);
        assert!(write(&path, "ranger").is_err());
        for bad in ["", "a/b", &"a".repeat(64)] {
            fs::write(&path, bad).unwrap();
            assert_eq!(read(&root), None);
        }
        fs::remove_dir_all(root).unwrap();
    }
}
