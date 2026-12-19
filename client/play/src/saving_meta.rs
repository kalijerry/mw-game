//! 存档元数据解析、生成器版本校验与迁移时间戳辅助函数。

use glam::Vec3;
use mw_save::WorldMeta;
use mw_world::BlockPos;
use mw_worldgen::specialty::Override;
use mw_worldgen::versioning::{read_pin, GeneratorCatalog, DEFAULT_PRESET};
use mw_worldgen::{restore_world, Palette, WorldGen};

pub(super) fn parse_vec(text: &str) -> Option<Vec3> {
    let v: Vec<f32> = text.split(' ').filter_map(|t| t.parse().ok()).collect();
    <[f32; 3]>::try_from(v).ok().map(Vec3::from)
}

pub(super) fn parse_pos(text: &str) -> Option<BlockPos> {
    let v: Vec<i32> = text.split(' ').filter_map(|t| t.parse().ok()).collect();
    <[i32; 3]>::try_from(v)
        .ok()
        .map(|[x, y, z]| BlockPos::new(x, y, z))
}

pub(super) fn generator_catalog(
    palette: Palette,
    overrides: Vec<Override>,
) -> GeneratorCatalog<WorldGen> {
    let mut catalog = GeneratorCatalog::new();
    catalog
        .register(1, move |seed, preset| {
            if preset != DEFAULT_PRESET {
                return Err(format!("不支持的世界生成器预设：{preset}"));
            }
            Ok(restore_world(seed, palette.clone(), overrides.clone()))
        })
        .expect("register v1 generator");
    catalog
}

pub(super) fn validate_world_pin(
    meta: &WorldMeta,
    catalog: &GeneratorCatalog<WorldGen>,
) -> Result<(), String> {
    let pin = read_pin(&meta.records)?;
    if !catalog.supports(pin.version) {
        return Err(format!("不支持的世界生成器版本：{}", pin.version));
    }
    if pin.preset != DEFAULT_PRESET {
        return Err(format!("不支持的世界生成器预设：{}", pin.preset));
    }
    Ok(())
}

pub(super) fn migrate_stamp() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.as_secs().max(1))
}

/// 将 `mw-migrate` 报告中的迁移、回滚、隔离坏文件与清理告警转为可见提示列表。
pub(super) fn migrate_report_notices(report: &mw_migrate::Report) -> Vec<String> {
    let mut notices = Vec::new();
    match &report.outcome {
        mw_migrate::Outcome::Migrated => {
            let backup = report.backup.as_deref().unwrap_or("无");
            notices.push(format!("已将存档升级，备份位置：{backup}"));
        }
        mw_migrate::Outcome::RolledBack(reason) => {
            notices.push(format!("存档升级失败已回滚：{reason}"));
        }
        mw_migrate::Outcome::NoOp | mw_migrate::Outcome::Refused(_) => {}
    }
    for name in &report.quarantined {
        notices.push(format!("存档文件损坏已隔离：{name}"));
    }
    if let Some(warn) = &report.cleanup_warning {
        notices.push(format!("存档旧备份清理失败：{warn}"));
    }
    notices
}
