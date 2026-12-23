//! 服务端/联机同源勘测增量同步与权威校验（严格经 `mw_packs::survey` 接入）。
//!
//! 绝不直接依赖 `mw-survey` 或 `mw-mod-survey`（遵守 `tools/wiring_rules.py`）。
//! 按玩家 ID 隔离勘测图层，提供 CRDT 幂等合入、显式队友分享与规范化哈希校验。

use mw_packs::survey::{
    apply_layer_delta, export_layer_delta, layer_hash, record_survey_meta, Entry, Layer, Reading,
    SiteKey, SiteKind, VeinMeta,
};
use std::collections::BTreeMap;

/// 服务端单次增量卷字节上限（防恶意超大载荷）。
pub const MAX_SURVEY_DELTA_BYTES: usize = 256 * 1024;

/// 独立服务端权威勘测同步存储。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SurveyAuthority {
    layers: BTreeMap<u64, Layer>,
}

impl SurveyAuthority {
    /// 创建空白权威勘测存储。
    pub fn new() -> Self {
        Self::default()
    }

    /// 权威记录一次发现事件（0→1）。
    pub fn discover(&mut self, player: u64, kind: SiteKind, pos: [i64; 3]) {
        self.layers
            .entry(player)
            .or_default()
            .discover(SiteKey { kind, pos });
    }

    /// 权威记录带校验的矿脉元数据与读数（1..=3 级跃迁）。
    pub fn record_meta(
        &mut self,
        player: u64,
        kind: SiteKind,
        pos: [i64; 3],
        level: u8,
        meta: Option<VeinMeta>,
        reading: Option<Reading>,
    ) -> Result<u64, &'static str> {
        let layer = self.layers.entry(player).or_default();
        record_survey_meta(layer, SiteKey { kind, pos }, level, meta, reading)?;
        Ok(layer_hash(layer))
    }

    /// 校验并幂等合入客户端提交的勘测增量卷，返回最新规范化图层哈希。
    pub fn apply_client_delta(&mut self, player: u64, bytes: &[u8]) -> Result<u64, &'static str> {
        if bytes.len() > MAX_SURVEY_DELTA_BYTES {
            return Err("勘测增量卷超出大小上限");
        }
        let mut staged = self.layers.get(&player).cloned().unwrap_or_default();
        let hash = apply_layer_delta(&mut staged, bytes)?;
        self.layers.insert(player, staged);
        Ok(hash)
    }

    /// 导出玩家勘测增量卷供广播或下载。
    pub fn export_delta(&self, player: u64, now_ms: u64) -> Option<Vec<u8>> {
        self.layers
            .get(&player)
            .map(|l| export_layer_delta(l, now_ms))
    }

    /// 显式把 `from` 的勘测层 CRDT 合并分享给 `to`（不复制个人路标）。
    pub fn share(&mut self, from: u64, to: u64) -> Result<u64, &'static str> {
        if from == to {
            return Err("不能向自己分享");
        }
        let copy = self.layers.get(&from).ok_or("源玩家尚未勘探")?.clone();
        let target = self.layers.entry(to).or_default();
        target.merge(&copy);
        Ok(layer_hash(target))
    }

    /// 读取指定玩家的场地勘测条目。
    pub fn get(&self, player: u64, key: SiteKey) -> Option<&Entry> {
        self.layers.get(&player)?.get(&key)
    }

    /// 返回指定玩家勘测图层的规范化 64 位哈希（与客户端同源）。
    pub fn layer_hash(&self, player: u64) -> u64 {
        self.layers.get(&player).map_or(0, layer_hash)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authority_transitions_match_canonical_hash_and_reject_bad_deltas() {
        let pos = [128, 30, -96];
        let meta = VeinMeta {
            archetype: Some(1),
            strike_dir: Some(2),
            depth_band: Some((16, 48)),
            grade_shell_summary: Some([22, 36, 32, 10]),
        };
        let mut auth = SurveyAuthority::new();
        auth.discover(1, SiteKind::Deposit, pos);
        auth.record_meta(1, SiteKind::Deposit, pos, 2, Some(meta), None)
            .unwrap();
        let h3 = auth
            .record_meta(
                1,
                SiteKind::Deposit,
                pos,
                3,
                Some(meta),
                Some(Reading {
                    remaining: 1400,
                    at_ms: 9000,
                }),
            )
            .unwrap();
        let delta = auth.export_delta(1, 9500).unwrap();

        let mut peer = SurveyAuthority::new();
        assert_eq!(peer.apply_client_delta(2, &delta).unwrap(), h3);
        assert_eq!(peer.apply_client_delta(2, &delta).unwrap(), h3);
        assert_eq!(auth.share(1, 3).unwrap(), h3);
        assert_eq!(auth.share(1, 1), Err("不能向自己分享"));

        // 超大载荷与非法级别均被原子拒绝，不破坏既有状态。
        let oversized = vec![0u8; MAX_SURVEY_DELTA_BYTES + 1];
        assert!(peer.apply_client_delta(2, &oversized).is_err());
        assert_eq!(peer.layer_hash(2), h3);
        assert!(auth
            .record_meta(1, SiteKind::Deposit, pos, 4, None, None)
            .is_err());
    }
}
