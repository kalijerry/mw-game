//! 建档只接受已发现的预设标识，生成参数一律从权威目录取出。
use super::{Edition, NewWorldSpec, WorldMeta, DEFAULT_PRESET};
use anyhow::{ensure, Context, Result};
use mw_worldgen::landscape::Definition;
use mw_worldgen::versioning::{LANDSCAPE_DIGEST, LANDSCAPE_SNAPSHOT};

pub(super) fn resolve(spec: &NewWorldSpec) -> Result<Option<Definition>> {
    let selected = spec
        .world_options
        .as_ref()
        .and_then(|o| o.landscape.as_ref());
    if selected.is_none() && !spec.preset.contains(":presets/") {
        return Ok(None);
    }
    ensure!(!matches!(spec.edition, Edition::Sky), "空岛版不支持地形包");
    let id = if let Some(s) = selected {
        ensure!(
            spec.preset == DEFAULT_PRESET || spec.preset == s.id,
            "地形包和固定预设不能同时选择"
        );
        s.id.as_str()
    } else {
        &spec.preset
    };
    ensure!(
        spec.world_options
            .as_ref()
            .is_none_or(|o| o.preset == mw_cheats::WorldPresetKind::Standard),
        "地形包和其他地形选项冲突"
    );
    let def = crate::authority::datapack::discover_default()
        .map_err(anyhow::Error::msg)?
        .into_iter()
        .find(|d| d.id == id)
        .with_context(|| format!("未找到地形预设 {id}"))?;
    if let Some(s) = selected {
        ensure!(s.digest == def.digest(), "地形预设 {id} 已更新，请重新选择");
    }
    Ok(Some(def))
}

pub(super) fn record(meta: &mut WorldMeta, def: &Definition) -> Result<()> {
    meta.records
        .insert(LANDSCAPE_SNAPSHOT.into(), String::from_utf8(def.encode())?);
    meta.records
        .insert(LANDSCAPE_DIGEST.into(), format!("{:016x}", def.digest()));
    Ok(())
}
