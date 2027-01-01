//! 构建时按路径收集内置地形包，二进制随包分发原文。外置目录由宿主在运行时发现。
use std::{env, fs, io, path::Path};

fn main() -> io::Result<()> {
    let root = Path::new("data/ranges/worldgen_overrides");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut contents = String::new();
    collect(root, root, &mut contents)?;
    let out = env::var_os("OUT_DIR").expect("构建输出目录");
    fs::write(Path::new(&out).join("ranges.txt"), contents)
}

fn collect(root: &Path, dir: &Path, contents: &mut String) -> io::Result<()> {
    let mut entries = fs::read_dir(dir)?.collect::<io::Result<Vec<_>>>()?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            collect(root, &path, contents)?;
            continue;
        }
        assert!(entry.file_type()?.is_file() && path.extension().is_some_and(|x| x == "json"));
        let name = path
            .strip_prefix(root)
            .unwrap()
            .to_str()
            .unwrap()
            .replace('\\', "/");
        let json = fs::read_to_string(&path)?;
        assert!(!json.contains('\0'));
        contents.push_str(name.strip_suffix(".json").unwrap());
        contents.push('\0');
        contents.push_str(&json);
        contents.push('\0');
    }
    Ok(())
}
