//! 构建编号：链接器写进程序和符号文件里的同一串字节，用来确认两者是一次编译出来的。

use object::read::{Object, ReadCache};
use std::fmt::Write as _;
use std::fs::File;
use std::path::Path;

/// 读 ELF、PE 或 Mach-O 文件的构建编号；读不到时返回 `None`。
///
/// 返回值带格式前缀：`elf:` 是 GNU build-id，`pdb:` 是配对 PDB 的 GUID，`macho:` 是 LC_UUID。
/// PDB 文件本身不是这几种格式，由 `mw-symbols` 读取。
pub fn build_id(path: &Path) -> Option<String> {
    let cache = ReadCache::new(File::open(path).ok()?);
    let file = object::read::File::parse(&cache).ok()?;
    object_build_id(&file)
}

/// 读取已打开的 ELF、PE 或 Mach-O 对象的构建编号，格式同 [`build_id`]。
pub fn object_build_id<'data>(file: &impl Object<'data>) -> Option<String> {
    if let Ok(Some(info)) = file.pdb_info() {
        return Some(format!("pdb:{}", guid_hex(info.guid())));
    }
    if let Ok(Some(uuid)) = file.mach_uuid() {
        return Some(format!("macho:{}", hex(&uuid)));
    }
    if let Ok(Some(id)) = file.build_id() {
        return Some(format!("elf:{}", hex(id)));
    }
    None
}

/// PE 里的 GUID 前三段按小端存放，换成通常的书写顺序，才能和 PDB 里读出的值直接比较。
fn guid_hex(raw: [u8; 16]) -> String {
    let order = [3, 2, 1, 0, 5, 4, 7, 6, 8, 9, 10, 11, 12, 13, 14, 15];
    hex(&order.map(|i| raw[i]))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guid_is_reordered() {
        let raw = std::array::from_fn(|i| i as u8);
        assert_eq!(
            guid_hex(raw),
            "0302010005040706".to_owned() + "08090a0b0c0d0e0f"
        );
    }

    #[test]
    fn own_executable_has_an_id() {
        let exe = std::env::current_exe().unwrap();
        assert!(build_id(&exe).is_some(), "测试程序应带构建编号");
    }
}
