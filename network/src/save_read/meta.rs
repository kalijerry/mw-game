//! 存档元数据与方块注册表的只读校验。

use anyhow::{anyhow, ensure, Context, Result};
use mw_save::WorldMeta;
use mw_world::{BlockDef, BlockId, BlockRegistry, Registry};
use std::collections::BTreeMap;
use std::path::Path;

/// 存档元数据中主世界虚空阈值（格）的记录键。
pub const VOID_Y_RECORD_KEY: &str = "world.void_y";
/// 默认主世界虚空阈值（格）；老存档缺省及圣所维度始终使用此值。
pub const DEFAULT_VOID_Y: f32 = -32.0;
/// 1:1 原始高度深层世界约定的主世界虚空阈值（格）。
pub const DEEP_WORLD_VOID_Y: f32 = -128.0;

const MIN_VOID_Y: f32 = -4096.0;
const MAX_VOID_Y: f32 = 0.0;

/// 从存档元数据记录表解析主世界虚空阈值；缺省回落至 [`DEFAULT_VOID_Y`]。
///
/// 显式存在时必须为处于 `[-4096.0, 0.0]` 的有限 `f32`，否则返回明确错误。
pub fn parse_void_y(records: &BTreeMap<String, String>) -> Result<f32> {
    let Some(raw) = records.get(VOID_Y_RECORD_KEY) else {
        return Ok(DEFAULT_VOID_Y);
    };
    let value: f32 = raw
        .trim()
        .parse()
        .with_context(|| format!("invalid {VOID_Y_RECORD_KEY} record: {raw}"))?;
    ensure!(
        value.is_finite() && (MIN_VOID_Y..=MAX_VOID_Y).contains(&value),
        "{VOID_Y_RECORD_KEY} must be a finite number in [{MIN_VOID_Y}, {MAX_VOID_Y}]: {raw}"
    );
    Ok(if value == 0.0 { 0.0 } else { value })
}

/// 根据 `world.txt` 名称表顺序重建只读方块注册表，首项必须为 `base:air`。
pub fn block_registry<'a>(names: impl IntoIterator<Item = &'a str>) -> Result<Registry> {
    let mut names = names.into_iter();
    ensure!(
        names.next() == Some("base:air"),
        "missing air in block table"
    );
    let mut blocks = Registry::new();
    for name in names {
        ensure!(!name.is_empty(), "empty block name");
        blocks
            .register(BlockDef::solid(name, 1))
            .map_err(|e| anyhow!(e))?;
    }
    Ok(blocks)
}

/// 按编号列出注册表里的方块名，没有定义的编号留空。
pub(crate) fn block_names(blocks: &Registry) -> Vec<String> {
    let name = |i| (blocks.def(BlockId(i as u32))).map_or_else(String::new, |d| d.name.clone());
    (0..blocks.len()).map(name).collect()
}

/// 校验存档元数据中的迁移日志、生成器版本钉扎与虚空阈值记录。
pub fn validate_save_metadata(dir: &Path, meta: &WorldMeta) -> Result<()> {
    ensure!(
        !dir.join("migrate.journal").try_exists()?,
        "save has pending migration journal"
    );
    if let Some(raw) = meta.records.get("generator.version") {
        let version: u32 = raw
            .parse()
            .with_context(|| format!("invalid generator.version record: {raw}"))?;
        ensure!(version > 0, "generator.version must be greater than 0");
        ensure!(
            super::dimensions::version_supported(version),
            "unsupported generator.version: {version}"
        );
    }
    if let Some(preset) = meta.records.get("generator.preset") {
        ensure!(
            !preset.trim().is_empty(),
            "generator.preset must not be blank"
        );
    }
    parse_void_y(&meta.records)?;
    Ok(())
}
