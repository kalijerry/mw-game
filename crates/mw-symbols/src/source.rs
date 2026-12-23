//! 从本机的仓库里取出符号指向的那几行源码。

use std::fs;
use std::path::Path;

/// 目标行前后各带几行。
const AROUND: u32 = 2;

/// 在 `root` 下找 `file`（编译机上的路径）对应的文件，返回 `line` 附近带行号的几行，
/// 目标行前标 `>`。找不到文件或行号超出范围时返回 `None`。
///
/// 编译机的目录前缀逐段去掉，直到剩下的部分在 `root` 里存在；至少保留两段，
/// 免得只凭文件名对上别的文件。
pub fn excerpt(root: &Path, file: &str, line: u32) -> Option<String> {
    let parts: Vec<&str> = file
        .split(['/', '\\'])
        .filter(|p| !p.is_empty() && *p != "." && *p != "..")
        .collect();
    let path = (0..parts.len().saturating_sub(1))
        .map(|skip| {
            parts[skip..]
                .iter()
                .fold(root.to_owned(), |p, part| p.join(part))
        })
        .find(|p| p.is_file())?;
    let text = fs::read_to_string(path).ok()?;
    let first = line.checked_sub(1)?.saturating_sub(AROUND);
    let mut out = String::new();
    for (index, content) in text.lines().enumerate().skip(first as usize) {
        let number = index as u32 + 1;
        if number > line + AROUND {
            break;
        }
        let mark = if number == line { '>' } else { ' ' };
        out.push_str(&format!("{mark}{number:>5} | {content}\n"));
    }
    out.contains('>').then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_build_machine_prefix() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let found = excerpt(root, r"D:\a\x\x\src\source.rs", 1).unwrap();
        assert!(found.starts_with(">    1 | //!"), "{found}");
        assert_eq!(excerpt(root, "/elsewhere/source.rs", 1), None);
    }
}
