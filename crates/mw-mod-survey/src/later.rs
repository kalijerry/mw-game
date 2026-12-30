//! 勘测图后期条目接线：探岩杆探测、图层清除、矿根钻机连续运转奖杯。
//! 规则取自 `mw_survey::world_survey_map_later`，本文件只保存状态并解析命令。
use super::*;
use mw_survey::world_survey_map_later::{probe_rod, reset_layer, DrillRun, Probe, ResetOutcome};

/// 首台矿根钻机连续运转满规定时长，奖杯只授予一次。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrillTrophy {
    /// 获奖玩家。
    pub player: u64,
}

fn cell(s: &str) -> Result<Probe, String> {
    match s {
        "solid" => Ok(Probe::Solid),
        "water" => Ok(Probe::Water),
        "void" => Ok(Probe::Void),
        "ore" => Ok(Probe::Ore),
        _ => Err("探岩格内容无效".into()),
    }
}

/// 探岩杆结果的字节编码：内容码（1 水、2 空洞、3 矿体）加距离。
fn probe_code(p: Probe) -> u8 {
    match p {
        Probe::Solid => 0,
        Probe::Water => 1,
        Probe::Void => 2,
        Probe::Ore => 3,
    }
}

pub use mw_survey::{
    deposit_view, merge_entry, merge_vein_meta, DepositInfo, Entry, FieldInfo, Layer, Reading,
    SiteKey, SiteKind, SurveyWorld as DepositSurveyWorld, VeinMeta, DETECTOR_RANGE,
};

/// 导出勘测图层增量卷（`to_scroll`），保留矿脉元数据与原始读数时间戳。
pub fn export_layer_delta(layer: &Layer, now_ms: u64) -> Vec<u8> {
    layer.to_scroll(now_ms)
}

/// 以 CRDT 语义幂等合并勘测增量卷，返回合并后的确定性图层哈希。
pub fn apply_layer_delta(layer: &mut Layer, bytes: &[u8]) -> Result<u64, &'static str> {
    layer.read_scroll(bytes)?;
    Ok(layer.layer_hash())
}

/// 返回勘测图层的规范化 64 位哈希（单机与服务端同源校验）。
pub fn layer_hash(layer: &Layer) -> u64 {
    layer.layer_hash()
}

/// 严格校验后将可选矿脉元数据写入勘测图层（供 `mw-packs` 转发至客户端与服务端）。
pub fn record_survey_meta(
    layer: &mut Layer,
    key: SiteKey,
    level: u8,
    meta: Option<VeinMeta>,
    reading: Option<Reading>,
) -> Result<(), &'static str> {
    if !(1..=3).contains(&level) {
        return Err("勘测等级须在 1..=3 之间");
    }
    if reading.is_some() && level != 3 {
        return Err("仅 3 级详勘可携带读数");
    }
    if key.kind == SiteKind::FluidField && reading.is_some_and(|r| r.remaining > 1000) {
        return Err("流体田储量比例超出千分比上限");
    }
    let clean_meta = match meta {
        None => None,
        Some(m) => {
            if m.is_empty() {
                None
            } else {
                Some(m.normalized().ok_or("矿脉元数据字段超出合法范围")?)
            }
        }
    };
    layer.record(
        key,
        Entry {
            level,
            reading,
            vein_meta: clean_meta,
        },
    );
    Ok(())
}

impl SurveySystem {
    /// 后期命令：`probe 格…` 只读；`reset 1` 清自己的图层；`drill 0|1` 报钻机状态。
    /// 不属于后期的命令返回 `None`，交回原有分支。
    pub(super) fn later(
        &mut self,
        player: u64,
        now_ms: u64,
        args: &[&str],
    ) -> Option<Result<Vec<u8>, String>> {
        Some(match args {
            ["probe", cells @ ..] if !cells.is_empty() && cells.len() <= 8 => cells
                .iter()
                .map(|c| cell(c))
                .collect::<Result<Vec<_>, _>>()
                .map(|c| probe_rod(&c).map_or_else(Vec::new, |(p, d)| vec![probe_code(p), d])),
            ["reset", flag] => self.reset(player, *flag == "1"),
            ["drill", state @ ("0" | "1")] => Ok(self.drill(player, now_ms, *state == "1")),
            ["mark", x, y, z, level @ ("1" | "2")] => self.mark(player, &[x, y, z], level),
            _ => return None,
        })
    }

    fn reset(&mut self, player: u64, confirmed: bool) -> Result<Vec<u8>, String> {
        let team = Layer::default();
        let layer = self.data.layers.entry(player).or_default();
        match reset_layer(layer, &team, confirmed) {
            ResetOutcome::NeedsConfirm => Err("清除图层需要二次确认".into()),
            ResetOutcome::Cleared { removed, .. } => {
                self.changed.insert(player);
                Ok((removed as u64).to_le_bytes().to_vec())
            }
        }
    }

    fn mark(&mut self, player: u64, at: &[&str], level: &str) -> Result<Vec<u8>, String> {
        let key = SiteKey {
            kind: SiteKind::Deposit,
            pos: position(at)?,
        };
        let level = if level == "2" { 2 } else { 1 };
        // 图层合并取较高等级，已知得更多的矿床不会被降级。
        let layer = self.data.layers.entry(player).or_default();
        layer.record(
            key,
            Entry {
                level,
                reading: None,
                vein_meta: None,
            },
        );
        self.changed.insert(player);
        Ok(1u64.to_le_bytes().to_vec())
    }

    fn drill(&mut self, player: u64, now_ms: u64, running: bool) -> Vec<u8> {
        let mut run = DrillRun::default();
        if let Some(&since) = self.drill_since.get(&player) {
            run.observe(true, since);
        }
        let done = run.observe(running, now_ms);
        if running {
            self.drill_since.entry(player).or_insert(now_ms);
        } else {
            self.drill_since.remove(&player);
        }
        if done && self.trophies.insert(player) {
            self.fresh.insert(player);
        }
        vec![u8::from(self.trophies.contains(&player))]
    }
}
