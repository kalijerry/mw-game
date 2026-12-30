//! 体素局用的材质包：找目录、读三维模型、生成纹理数组。

use crate::block_icons::BlockIcons;
use mw_graphics::voxel::{compose, pack_load, textures::TileSet};
use mw_scene::voxel::{cross::cross_bounds, models::Models, parts_spec::Templates};
use std::{
    env, fs,
    path::{Path, PathBuf},
};
mod add_crosses_ops;
use add_crosses_ops::add_crosses;
pub use add_crosses_ops::breach_texture;
pub use add_crosses_ops::crack_textures;
pub use add_crosses_ops::tiles_at;

/// 默认材质包的目录，找法见 [`find_default`]。
pub fn default_dir() -> Option<PathBuf> {
    let program = env::current_exe().ok();
    find_default(program.as_deref(), env::current_dir().ok().as_deref())
}

/// 先看程序旁边的 `assets/packs/default`，它和程序同一版；再从当前目录、程序所在目录向上找。
/// 缺机器造型的是旧版留下的，找得到齐全的就跳过它。
fn find_default(program: Option<&Path>, current: Option<&Path>) -> Option<PathBuf> {
    let beside = program.and_then(Path::parent);
    let above = [current, program].into_iter().flatten();
    let found: Vec<PathBuf> = beside
        .into_iter()
        .chain(above.flat_map(Path::ancestors))
        .map(|dir| dir.join("assets/packs/default"))
        .filter(|dir| dir.join("pack.json").is_file())
        .collect();
    let whole = found.iter().find(|dir| dir.join("models/rigs").is_dir());
    whole.or(found.first()).cloned()
}

/// 从下到上的材质包目录，后面的盖住前面的。`MW_PACK` 优先于设置里的选择。
pub fn stack_dirs() -> Vec<PathBuf> {
    match env::var_os("MW_PACK") {
        Some(dir) => layered(default_dir(), vec![dir.into()]),
        None => {
            let base = default_dir();
            let tops = crate::storage::block_pack()
                .layers()
                .iter()
                .filter_map(|name| Some(base.as_ref()?.with_file_name(name)))
                .filter(|dir| dir.join("pack.json").is_file())
                .collect();
            layered(base, tops)
        }
    }
}

/// 没有方块表的包只换贴图，要垫着默认包；自带方块表的包单独使用。
fn layered(base: Option<PathBuf>, tops: Vec<PathBuf>) -> Vec<PathBuf> {
    match tops.last() {
        Some(top) if top.join("blocks.json").is_file() => vec![top.clone()],
        _ => base.into_iter().chain(tops).collect(),
    }
}

/// 玩家选的材质精度。`MW_PACK_SIZE` 优先；`MW_PACK` 指定的包不受设置约束，按它自己声明的来。
pub fn chosen_size() -> Option<u32> {
    let asked = env::var("MW_PACK_SIZE").ok().and_then(|v| v.parse().ok());
    let set = || {
        env::var_os("MW_PACK")
            .is_none()
            .then(crate::storage::pack_size)
    };
    asked.or_else(set)
}

/// 给出方块表、模型、语言和声音的那个包。
pub fn pack_dir() -> Option<PathBuf> {
    stack_dirs().into_iter().next()
}

/// 最上面的包在 `pack.json` 里是否声明 `ui_theme` 为 `modern`；缺省是经典界面。
pub fn modern_ui() -> bool {
    stack_dirs()
        .last()
        .and_then(|dir| fs::read_to_string(dir.join("pack.json")).ok())
        .is_some_and(|text| declares_modern(&text))
}

/// 读取叠层材质包的 `environment.json`，并仅保留相对默认包发生变化的覆盖项。
pub fn environment() -> mw_scene::voxel::environment::EnvironmentPack {
    let dirs = stack_dirs();
    let default = default_dir();
    environment_from(&dirs, default.as_deref())
}

/// 按给定包栈和默认包基线合并 `environment.json` 覆盖项；解析失败时记录告警并回退。
pub fn environment_from(
    dirs: &[PathBuf],
    default_dir: Option<&Path>,
) -> mw_scene::voxel::environment::EnvironmentPack {
    use mw_scene::voxel::environment::EnvironmentPack;
    let read_env = |dir: &Path| {
        let path = dir.join("environment.json");
        let text = fs::read_to_string(&path).ok()?;
        match EnvironmentPack::parse(&text) {
            Ok(env) => Some(env),
            Err(e) => {
                eprintln!("材质包氛围：跳过 {}：{e}", path.display());
                None
            }
        }
    };
    let base = default_dir.and_then(read_env).unwrap_or_default();
    let mut merged = base;
    for dir in dirs {
        if let Some(env) = read_env(dir) {
            merged.merge_overlay(&env);
        }
    }
    merged.diff_from(&base)
}

/// 读取全部叠起来的包；独立玩家包缺少 `item/` 图标时回退到内置默认包。
pub fn load_stack() -> Result<pack_load::PackStack, String> {
    load_stack_at(chosen_size())
}

fn load_stack_at(size: Option<u32>) -> Result<pack_load::PackStack, String> {
    let dirs = stack_dirs();
    let stack = load_layers(&dirs, size)?;
    if let Some(default) = default_dir() {
        if !dirs.iter().any(|d| d == &default) {
            if let Ok(base) = pack_load::load_dir(&default) {
                return Ok(stack.with_default_pack(base));
            }
        }
    }
    Ok(stack)
}

/// 最下面的包必须读得出来；上面的包坏了就跳过，画面退回下层的贴图。
fn load_layers(dirs: &[PathBuf], size: Option<u32>) -> Result<pack_load::PackStack, String> {
    let load = |dir: &Path| match size {
        Some(size) => pack_load::load_sized(dir, size),
        None => pack_load::load_dir(dir),
    };
    let (base, layers) = dirs.split_first().ok_or("找不到材质包目录")?;
    let mut packs = vec![load(base)?];
    for dir in layers {
        match load(dir) {
            Ok(pack) => packs.push(pack),
            Err(e) => eprintln!("材质包：跳过 {e}"),
        }
    }
    let stack = pack_load::PackStack::new(packs);
    Ok(match size {
        Some(size) => stack.with_size(size),
        None => stack,
    })
}

fn declares_modern(manifest: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(manifest).is_ok_and(|v| v["ui_theme"] == "modern")
}

/// 读资源包的三维模型。读不出来时用空表，方块照旧画成整格，问题写进日志。
pub fn models() -> (Models, Vec<String>) {
    read_models(|_, _, _| {})
}

/// 只在加载局内界面时保留花草取样用的包。模型提前失败时，图标仍按原来的独立路径读。
pub(crate) fn models_and_icons() -> (Models, Vec<String>, Result<BlockIcons, String>) {
    let mut icons = None;
    let (models, log) = read_models(|stack, templates, blocks| {
        icons = Some(crate::probe::timed("load.block_icons", || {
            BlockIcons::from_pack(stack, templates, blocks)
        }));
    });
    (models, log, icons.unwrap_or_else(BlockIcons::load))
}

fn read_models(keep: impl FnOnce(pack_load::PackStack, Templates, &str)) -> (Models, Vec<String>) {
    let built = pack_dir()
        .ok_or_else(|| "找不到材质包目录".to_string())
        .and_then(|dir| {
            let read = |f: &str| fs::read_to_string(dir.join(f)).map_err(|e| format!("{f}：{e}"));
            let templates = Templates::parse(&read("models/templates.json")?)?;
            let blocks = mw_pack_index::blocks_json(&dir).map_err(|e| format!("{e}"))?;
            let mut models = Models::from_pack(&templates, &blocks, &mw_play::conduit_group)?;
            models.add_finishes(&blocks)?;
            let stack = load_stack()?;
            add_crosses(&mut models, &blocks, &stack)?;
            keep(stack, templates, &blocks);
            // Item icons are optional: without the manifest drops show the missing tile.
            if let Ok(icons) = mw_pack_index::icons_json(&dir) {
                models.add_icons(&icons)?;
            }
            // 没有造型文件的包照旧画成方块；占几格的机器会缺画面，进世界时提示，见 `VoxelGame::undrawn_machines`。
            let rigs = mw_scene::voxel::rig::book::topics(&dir)?;
            if !rigs.is_empty() {
                models.add_rigs(&blocks, &rigs)?;
            }
            let mut warnings = load_entity_models(&dir, &mut models);
            for layer in stack_dirs() {
                let _ = load_wardrobe(&layer, &mut models.figures, &mut warnings);
            }
            crate::fitting::load_personal(&mut models.figures, &mut warnings);
            crate::fitting::load_model_packs(&mut models, &mut warnings);
            Ok((models, warnings))
        });
    match built {
        Ok((models, warnings)) => (models, warnings),
        Err(e) => (Models::default(), vec![format!("三维模型不可用：{e}")]),
    }
}

/// 读取可选的 `models/creatures.json` 与 `models/players.json`；缺失或无效条目回退到内置表。
pub(super) fn load_entity_models(dir: &Path, models: &mut Models) -> Vec<String> {
    let mut warnings = Vec::new();
    if let Ok(creatures) = fs::read_to_string(dir.join("models/creatures.json")) {
        warnings.extend(
            models
                .add_creatures(&creatures)
                .into_iter()
                .map(|w| format!("models/creatures.json：{w}")),
        );
    }
    if let Ok(players) = fs::read_to_string(dir.join("models/players.json")) {
        warnings.extend(
            models
                .add_figures(&players)
                .into_iter()
                .map(|w| format!("models/players.json：{w}")),
        );
    }
    warnings
}

/// 衣橱是独立的纯数据叠层，不需要把下层的方块表和整套人物重新打包。
pub(crate) fn load_wardrobe(
    dir: &Path,
    figures: &mut mw_scene::voxel::figure::FigureBook,
    warnings: &mut Vec<String>,
) -> Option<String> {
    use mw_scene::voxel::figure::wardrobe::MAX_WARDROBE_BYTES;
    use std::io::{ErrorKind, Read};
    let path = dir.join("models/wardrobe.json");
    // 叠层清单无效时，造型也要跟贴图一起跳过。
    if !path.is_file() {
        return None;
    }
    let manifest = fs::read_to_string(dir.join("pack.json")).ok()?;
    let manifest = mw_scene::voxel::resource::parse_manifest(&manifest).ok()?;
    let mut text = String::new();
    let read = fs::File::open(&path).and_then(|f| {
        f.take(MAX_WARDROBE_BYTES as u64 + 1)
            .read_to_string(&mut text)
    });
    match read {
        Ok(_) => {
            let errors =
                figures.add_pack_wardrobe(&text, &manifest.id, manifest.version.as_deref());
            if errors.is_empty() {
                return Some(text);
            }
            warnings.extend(
                errors
                    .into_iter()
                    .map(|e| format!("{}：{e}", path.display())),
            );
        }
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => warnings.push(format!("{}：{e}", path.display())),
    }
    None
}

#[cfg(all(test, feature = "factory"))]
mod tests;
