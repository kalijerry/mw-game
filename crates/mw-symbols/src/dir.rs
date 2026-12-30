//! 解压出来的符号目录：按模块名和构建编号找文件。

use crate::file::{id_of, Error, Symbols};
use std::fs;
use std::path::{Path, PathBuf};

/// 目录层数上限，够放下 `x.dSYM/Contents/Resources/DWARF/x`。
const MAX_DEPTH: usize = 6;

/// 一个放符号文件的目录。
pub struct SymbolDir(Vec<PathBuf>);

/// `mw-game.exe`、`mw_game.pdb`、`mw-game.debug`、`mw-game.dwarf` 归到同一个名字。
fn stem(name: &str) -> String {
    let name = name.to_ascii_lowercase().replace('_', "-");
    let stem = [".exe", ".dll", ".pdb", ".debug", ".dwarf"]
        .into_iter()
        .find_map(|suffix| name.strip_suffix(suffix))
        .unwrap_or(&name);
    // 独服打包时只给程序改名，符号仍用构建目标名。
    if stem == "mw-server" {
        "mw-network".into()
    } else {
        stem.into()
    }
}

fn walk(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        match entry.file_type() {
            Ok(kind) if kind.is_dir() && depth < MAX_DEPTH => walk(&path, depth + 1, out),
            Ok(kind) if kind.is_file() => out.push(path),
            _ => {}
        }
    }
}

impl SymbolDir {
    /// 列出 `dir` 下的文件。
    pub fn new(dir: &Path) -> Self {
        let mut files = Vec::new();
        walk(dir, 0, &mut files);
        files.sort();
        SymbolDir(files)
    }

    /// 打开 `module` 的符号。给出 `id` 时编号必须一致。
    pub fn open(&self, module: &str, id: Option<&str>) -> Result<Symbols, Error> {
        let wanted = stem(module);
        let named = |path: &&PathBuf| {
            path.file_name()
                .is_some_and(|n| stem(&n.to_string_lossy()) == wanted)
                // 同名的程序文件不带行号，不当符号用。
                && path.extension().is_none_or(|e| !e.eq_ignore_ascii_case("exe"))
        };
        let candidates: Vec<&PathBuf> = self.0.iter().filter(named).collect();
        let Some(first) = candidates.first() else {
            return Err(Error::Missing(module.into()));
        };
        let matching = id.and_then(|id| {
            candidates
                .iter()
                .find(|path| id_of(path).as_deref() == Some(id))
        });
        Symbols::open(matching.unwrap_or(first), id)
    }
}

#[cfg(test)]
mod tests {
    use super::stem;

    #[test]
    fn binary_and_symbol_names_agree() {
        for name in [
            "mw-game.exe",
            "mw_game.pdb",
            "mw-game.debug",
            "mw-game.dwarf",
            "mw-game",
        ] {
            assert_eq!(stem(name), "mw-game");
        }
    }
}
