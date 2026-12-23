//! 客户端勘测图层同源适配器：严格经 `mw_packs::survey`（→ `mw-mod-survey`）接入。
//!
//! 绝不直接依赖 `mw-survey` 或 `mw-mod-survey`（遵守 `tools/wiring_rules.py`）。
//! 支持 0→1→2→3 知识等级跃迁、岩芯柱深度切片投影、增量卷 CRDT 同步与同源哈希校验。

use mw_packs::survey::{
    apply_layer_delta, export_layer_delta, layer_hash, record_survey_meta, Entry, Layer, Reading,
    SiteKey, SiteKind, VeinMeta,
};

/// 单人或远端同步的客户端勘测图层状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SurveyClientState {
    layer: Layer,
}

impl SurveyClientState {
    /// 创建空白客户端勘测图层。
    pub fn new() -> Self {
        Self::default()
    }

    /// 阶段 0（0→1）：目视露头/碎矿或首次采掘自动登记位置与主矿。
    pub fn discover_deposit(&mut self, pos: [i64; 3]) {
        self.layer.discover(SiteKey {
            kind: SiteKind::Deposit,
            pos,
        });
    }

    /// 阶段 1（1 深化）：地质锤敲击取样记录走向与深度带提示（不升级为 3 级详勘）。
    pub fn record_hammer_sample(
        &mut self,
        pos: [i64; 3],
        archetype: Option<u8>,
        strike_dir: Option<u8>,
        depth_band: Option<(i64, i64)>,
    ) -> Result<(), &'static str> {
        let meta = VeinMeta {
            archetype,
            strike_dir,
            depth_band,
            grade_shell_summary: None,
        };
        record_survey_meta(
            &mut self.layer,
            SiteKey {
                kind: SiteKind::Deposit,
                pos,
            },
            1,
            Some(meta),
            None,
        )
    }

    /// 阶段 2（1→2）：微震三角定位 / 机械岩芯钻塔编录完整原型、走向、深度区间与品位摘要。
    pub fn record_core_log(&mut self, pos: [i64; 3], meta: VeinMeta) -> Result<(), &'static str> {
        record_survey_meta(
            &mut self.layer,
            SiteKey {
                kind: SiteKind::Deposit,
                pos,
            },
            2,
            Some(meta),
            None,
        )
    }

    /// 阶段 3（2→3）：详勘雷达解锁精确储量读数、时间戳与矿脉元数据。
    pub fn record_radar_reading(
        &mut self,
        kind: SiteKind,
        pos: [i64; 3],
        remaining: u32,
        at_ms: u64,
        meta: Option<VeinMeta>,
    ) -> Result<(), &'static str> {
        record_survey_meta(
            &mut self.layer,
            SiteKey { kind, pos },
            3,
            meta,
            Some(Reading { remaining, at_ms }),
        )
    }

    /// 查询指定场地当前知识等级、读数与矿脉元数据。
    pub fn get(&self, key: SiteKey) -> Option<&Entry> {
        self.layer.get(&key)
    }

    /// 深度带切片视图：若该矿脉深度区间覆盖 `y_slice` 则返回其品位壳层摘要。
    pub fn grade_slice_at_depth(&self, pos: [i64; 3], y_slice: i64) -> Option<[u8; 4]> {
        let e = self.layer.get(&SiteKey {
            kind: SiteKind::Deposit,
            pos,
        })?;
        let meta = e.vein_meta?;
        let (lo, hi) = meta.depth_band?;
        ((lo..=hi).contains(&y_slice))
            .then_some(meta.grade_shell_summary)
            .flatten()
    }

    /// 导出本机勘测图层增量卷供联机同步。
    pub fn export_delta(&self, now_ms: u64) -> Vec<u8> {
        export_layer_delta(&self.layer, now_ms)
    }

    /// 幂等合入来自服务端或队友分享的勘测增量卷，返回最新规范化哈希。
    pub fn apply_delta(&mut self, bytes: &[u8]) -> Result<u64, &'static str> {
        apply_layer_delta(&mut self.layer, bytes)
    }

    /// 返回规范化勘测图层 64 位哈希（与服务端 `SurveyAuthority` 同源）。
    pub fn layer_hash(&self) -> u64 {
        layer_hash(&self.layer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_stages_0_to_3_and_depth_slice_round_trip() {
        let pos = [128, 30, -96];
        let mut c = SurveyClientState::new();
        c.discover_deposit(pos);
        assert_eq!(
            c.get(SiteKey {
                kind: SiteKind::Deposit,
                pos,
            })
            .unwrap()
            .level,
            1
        );
        c.record_hammer_sample(pos, Some(1), Some(2), Some((16, 48)))
            .unwrap();
        let meta = VeinMeta {
            archetype: Some(1),
            strike_dir: Some(2),
            depth_band: Some((16, 48)),
            grade_shell_summary: Some([22, 36, 32, 10]),
        };
        c.record_core_log(pos, meta).unwrap();
        assert_eq!(c.grade_slice_at_depth(pos, 32), Some([22, 36, 32, 10]));
        assert_eq!(c.grade_slice_at_depth(pos, 80), None);
        c.record_radar_reading(SiteKind::Deposit, pos, 1400, 9000, Some(meta))
            .unwrap();
        let delta = c.export_delta(9500);
        let mut copy = SurveyClientState::new();
        assert_eq!(copy.apply_delta(&delta).unwrap(), c.layer_hash());
    }
}
