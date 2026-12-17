use mw_scene::world::World;
use std::{
    env, fs,
    io::{self, Write},
    path::PathBuf,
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

fn write(dir: PathBuf, file_name: &str, contents: &str) -> io::Result<()> {
    fs::create_dir_all(&dir)?;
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
    write(directory()?, slot(w.freight().is_some()), &w.save())
        .map_err(|_| "保存失败，请检查磁盘空间和目录权限".into())
}

pub fn load(freight: bool) -> Result<World, String> {
    let text = fs::read_to_string(directory()?.join(slot(freight)))
        .map_err(|_| "找不到存档或无法读取".to_string())?;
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
