//! 把地形预设目录和通用资源事务绑定到同一代。
use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

use anyhow::{Error, Result};
use mw_worldgen::landscape::{self, Catalog, Definition};

use super::{
    directory, BTreeMap, DataPack, DataPackEntry, DataPackInput, DataPackStore, ItemRegistry,
    PackDeps, PackOrder, ResourceCategory,
};

const CATEGORY: ResourceCategory = ResourceCategory::WorldgenOverrides;

pub(super) fn compile(
    packs: &[DataPack],
    order: &PackOrder,
    deps: &[PackDeps],
) -> Result<Vec<Definition>> {
    let by_id: BTreeMap<_, _> = packs
        .iter()
        .zip(deps)
        .map(|(p, d)| (p.manifest.id.as_str(), (p, &d.requires)))
        .collect();
    let mut catalog = Catalog::default();
    // 启用包先按依赖顺序完成全部解析，禁用包随后只参与校验。
    let active = order.priorities().iter().map(String::as_str);
    let disabled = by_id
        .iter()
        .filter_map(|(&id, (p, _))| (!p.manifest.enabled).then_some(id));
    for id in active.chain(disabled) {
        let (pack, requires) = by_id[id];
        let entries = pack
            .entries
            .iter()
            .filter(|e| e.category == CATEGORY)
            .map(|e| (&e.id[id.len() + 1..], e.payload.as_str()));
        catalog.load(id, requires, entries).map_err(Error::msg)?;
    }
    let mut presets = catalog.into_definitions();
    presets.retain(|p| {
        p.id.split_once(':')
            .is_some_and(|(id, _)| by_id[id].0.manifest.enabled)
    });
    presets.sort_by_key(|preset| preset.id != landscape::BUILTIN_ID);
    Ok(presets)
}

/// 读取所有包的父目录，连同内置包一并校验和展开。目录未创建时仍提供内置预设。
pub fn discover(root: &Path) -> Result<Vec<Definition>, String> {
    let result = match fs::symlink_metadata(root) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => with_builtin(&[], &[]),
        _ => directory::with_batch(root, with_builtin),
    };
    result.map_err(|err| format!("{err:#}"))
}

fn with_builtin(batch: &[DataPackInput<'_>], sources: &[&Path]) -> Result<Vec<Definition>> {
    let entries: Vec<_> = landscape::builtin_files()
        .map(|(id, payload)| DataPackEntry {
            category: CATEGORY,
            id: id.to_owned(),
            payload: payload.to_owned(),
        })
        .collect();
    let mut inputs: Vec<_> = batch
        .iter()
        .map(|p| DataPackInput {
            manifest: p.manifest,
            entries: p.entries,
        })
        .collect();
    inputs.push(DataPackInput {
        manifest: landscape::MANIFEST,
        entries: &entries,
    });
    let items = if batch.iter().any(|p| {
        p.entries
            .iter()
            .any(|e| e.category == ResourceCategory::Recipes)
    }) {
        mw_sandbox::builtin()?.0
    } else {
        ItemRegistry::default()
    };
    let mut store = DataPackStore::default();
    store.reload_batch(&inputs, &items, sources)?;
    Ok(store.landscapes)
}

/// 共用目录可由 MW_WORLDGEN_PACKS 指定，缺省为 MW_SAVE_DIR 下或工作目录下的 worldgen。
pub fn discover_default() -> Result<Vec<Definition>, String> {
    let root = env::var_os("MW_WORLDGEN_PACKS")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            env::var_os("MW_SAVE_DIR")
                .map(PathBuf::from)
                .unwrap_or_default()
                .join("worldgen")
        });
    discover(&root)
}
