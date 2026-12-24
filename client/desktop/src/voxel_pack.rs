//! 体素局用的材质包：找目录、读三维模型、生成纹理数组。

use mw_graphics::voxel::{compose, pack_load, textures::TileSet};
use mw_scene::voxel::{cross::cross_bounds, models::Models, parts_spec::Templates};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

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
    let built = pack_dir()
        .ok_or_else(|| "找不到材质包目录".to_string())
        .and_then(|dir| {
            let read = |f: &str| fs::read_to_string(dir.join(f)).map_err(|e| format!("{f}：{e}"));
            let templates = Templates::parse(&read("models/templates.json")?)?;
            let blocks = read("blocks.json")?;
            let mut models = Models::from_pack(&templates, &blocks, &mw_play::conduit_group)?;
            models.add_finishes(&blocks)?;
            add_crosses(&mut models, &blocks, &load_stack()?)?;
            // Item icons are optional: without the manifest drops show the missing tile.
            if let Ok(icons) = read("models/icons.json") {
                models.add_icons(&icons)?;
            }
            // 没有造型文件的包照旧画成方块；占几格的机器会缺画面，进世界时提示，见 `VoxelGame::undrawn_machines`。
            let rigs = mw_scene::voxel::rig::book::topics(&dir)?;
            if !rigs.is_empty() {
                models.add_rigs(&blocks, &rigs)?;
            }
            let warnings = load_entity_models(&dir, &mut models);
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

/// 花草按贴图的不透明范围定点选盒。
fn add_crosses(
    models: &mut Models,
    blocks: &str,
    stack: &pack_load::PackStack,
) -> Result<(), String> {
    models.add_crosses(blocks, &|name| {
        let image = stack.texture(name)?.first_frame();
        cross_bounds(&image.px, image.width)
    })
}

/// 给方块表里每个贴图槽一层材质，模型贴图按名称各占一层。`size` 是精度，只要颜色的地方用小的。
/// 找不到材质包时用纯色占位，游戏照常可玩。
pub fn tiles_at(
    size: Option<u32>,
    blocks: &[(String, [u16; 6])],
    named: &[(u16, String)],
) -> (TileSet, Vec<String>) {
    match load_stack_at(size) {
        Ok(stack) => {
            let (mut set, log) = stack.build_tiles_named(blocks, named, (0.6, 0.5));
            // 槽位 0 留给缺失贴图。编号超出一页的面也落在这里，不能被它们的贴图占掉。
            if let Some(first) = set.layers.first_mut() {
                *first = compose::missing(set.size).px;
            }
            if let Some(first) = set.surfaces.first_mut() {
                *first = Default::default();
            }
            (set, log)
        }
        Err(e) => {
            let count = blocks
                .iter()
                .flat_map(|b| b.1)
                .chain(named.iter().map(|n| n.0))
                .max()
                .map_or(1, |m| m as usize + 1);
            (
                TileSet::placeholder(count),
                vec![format!("材质包不可用，用占位色：{e}")],
            )
        }
    }
}

/// 读取 10 阶段方块破坏裂纹贴图（`break_stage_0`..`break_stage_9`），统一为相同正方形尺寸。
/// 缺失任意阶段或材质包不可用时返回 `None`，由渲染器改用内置退路。
pub fn crack_textures() -> Option<(u32, Vec<Vec<u8>>)> {
    let stack = load_stack().ok()?;
    let mut images = Vec::with_capacity(mw_scene::scene::crack::CRACK_STAGES);
    for stage in 0..mw_scene::scene::crack::CRACK_STAGES {
        let img = stack
            .texture(&format!("break_stage_{stage}"))?
            .first_frame();
        images.push(img);
    }
    let size = images
        .iter()
        .map(|i| i.width.max(i.height))
        .max()
        .unwrap_or(16);
    let layers = images
        .into_iter()
        .map(|i| {
            if i.width == size && i.height == size {
                i.px
            } else {
                i.resized(size).px
            }
        })
        .collect();
    Some((size, layers))
}

/// 读取洁净室漏风处高亮贴图（`cleanroom_breach_highlight`）。缺失或材质包不可用时返回 `None`。
pub fn breach_texture() -> Option<(u32, Vec<u8>)> {
    let stack = load_stack().ok()?;
    let img = stack.texture("cleanroom_breach_highlight")?.first_frame();
    let size = img.width.max(img.height);
    if size == 0 {
        return None;
    }
    let px = if img.width == size && img.height == size {
        img.px
    } else {
        img.resized(size).px
    };
    Some((size, px))
}

#[cfg(all(test, feature = "factory"))]
mod tests;
