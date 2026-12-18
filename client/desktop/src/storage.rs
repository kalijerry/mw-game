use mw_scene::world::World;
use std::{
    env, fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

fn directory() -> Result<PathBuf, String> {
    if let Some(path) = env::var_os("MW_SAVE_DIR") {
        return Ok(path.into());
    }
    let root = if cfg!(windows) {
        env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        env::var_os("HOME").map(|home| PathBuf::from(home).join("Library/Application Support"))
    };
    root.map(|p| p.join("mw-game"))
        .ok_or_else(|| "找不到存档目录".into())
}

fn write(dir: &Path, file_name: &str, contents: &str) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let temp = dir.join(format!("{file_name}-{}.tmp", std::process::id()));
    let mut file = fs::File::create(&temp)?;
    file.write_all(contents.as_bytes())?;
    file.sync_all()?;
    drop(file);
    fs::rename(temp, dir.join(file_name))
}

fn slot(freight: bool) -> &'static str {
    if freight {
        "freight.json"
    } else {
        "workshop.json"
    }
}

pub fn save(w: &World) -> Result<(), String> {
    save_in(&directory()?, w)
}

fn save_in(dir: &Path, w: &World) -> Result<(), String> {
    let freight = w.freight().is_some();
    let name = slot(freight);
    // Different builds can use the same directory. Only replace a file that
    // this build can actually reload into the selected slot.
    let protected = "已有存档无法读取，未覆盖。请先备份并移走原文件";
    match fs::File::open(dir.join(name)) {
        Ok(file) => {
            restore_slot(file, freight).map_err(|_| protected)?;
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(_) => return Err(protected.into()),
    }
    write(dir, name, &w.save()).map_err(|_| "保存失败，请检查磁盘空间和目录权限".into())
}

pub fn load(freight: bool) -> Result<World, String> {
    let file = fs::File::open(directory()?.join(slot(freight)))
        .map_err(|_| "找不到存档或无法读取".to_string())?;
    restore_slot(file, freight)
}

fn restore_slot(file: fs::File, freight: bool) -> Result<World, String> {
    let mut text = String::new();
    file.take(World::MAX_SAVE_BYTES as u64 + 1)
        .read_to_string(&mut text)
        .map_err(|_| "无法读取存档".to_string())?;
    let world = World::restore(&text)?;
    if freight != world.freight().is_some() {
        return Err("存档与当前试场类型不同".into());
    }
    Ok(world)
}

pub fn fonts(ctx: &egui::Context) {
    let mut paths: Vec<PathBuf> = env::var_os("MW_FONT")
        .map(PathBuf::from)
        .into_iter()
        .collect();
    if let Some(root) = env::var_os("WINDIR") {
        let dir = PathBuf::from(root).join("Fonts");
        paths.extend(
            [
                "msyh.ttc",
                "msyh.ttf",
                "simhei.ttf",
                "simsun.ttc",
                "msjh.ttc",
                "YuGothM.ttc",
            ]
            .map(|f| dir.join(f)),
        );
    }
    let dir = PathBuf::from("/System/Library/Fonts");
    paths.extend(
        [
            "PingFang.ttc",
            "STHeiti Light.ttc",
            "Hiragino Sans GB.ttc",
            "STHeiti Medium.ttc",
        ]
        .map(|f| dir.join(f)),
    );
    let Some(bytes) = paths.into_iter().find_map(|p| fs::read(p).ok()) else {
        eprintln!("Set MW_FONT to a font with Chinese characters.");
        return;
    };
    let mut fonts = egui::FontDefinitions::default();
    fonts
        .font_data
        .insert("cjk".to_owned(), egui::FontData::from_owned(bytes).into());
    for family in fonts.families.values_mut() {
        family.push("cjk".to_owned());
    }
    ctx.set_fonts(fonts);
}

#[test]
fn only_replace_readable_saves_in_the_matching_slot() {
    use serde_json::{json, Value};
    use std::time::{SystemTime, UNIX_EPOCH};

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = env::temp_dir().join(format!("mw-slots-{}-{nonce}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let workshop = dir.join("workshop.json");
    let freight = dir.join("freight.json");
    let mut w = World::new(true);
    let mut line = World::transport();
    let mut future: Value = serde_json::from_str(&w.save()).unwrap();
    future["version"] = json!(future["version"].as_u64().unwrap() + 1);
    let future = future.to_string();
    fs::write(&workshop, &future).unwrap();
    assert!(save_in(&dir, &w).unwrap_err().contains("未覆盖"));
    save_in(&dir, &line).unwrap();
    line.advance(1234);
    save_in(&dir, &line).unwrap();
    assert_eq!(fs::read_to_string(&freight).unwrap(), line.save());
    assert_eq!(fs::read_to_string(&workshop).unwrap(), future);

    for invalid in [
        String::from("{"),
        line.save(),
        " ".repeat(World::MAX_SAVE_BYTES + 1),
    ] {
        fs::write(&workshop, &invalid).unwrap();
        assert!(save_in(&dir, &w).is_err());
        assert_eq!(fs::read_to_string(&workshop).unwrap(), invalid);
    }
    // A readable legacy workshop can still be upgraded by a newer build.
    let mut legacy: Value = serde_json::from_str(&w.save()).unwrap();
    legacy["version"] = json!(1);
    legacy.as_object_mut().unwrap().remove("ports");
    fs::write(&workshop, legacy.to_string()).unwrap();
    w.advance(2345);
    save_in(&dir, &w).unwrap();
    assert_eq!(fs::read_to_string(&workshop).unwrap(), w.save());
    fs::write(&freight, w.save()).unwrap();
    assert!(save_in(&dir, &line).is_err());
    assert_eq!(fs::read_to_string(&freight).unwrap(), w.save());
    fs::remove_dir_all(dir).unwrap();
}
