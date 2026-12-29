//! 游戏规则的确定性文本与字节编解码，支持旧档缺省回退与损坏拒载。

use super::{find_rule, Gamerules, RULE_SPECS};

/// 权威存档域名称。
pub const GAMERULES_DOMAIN: &str = "authority-gamerules";
/// 新建世界元信息中的初始规则键。
pub const GAMERULES_META_KEY: &str = "gamerules";

const HEADER: &str = "mw-gamerules v1";

impl Gamerules {
    /// 编码为确定性 UTF-8 文本（按 [`RULE_SPECS`] 固定顺序，LF 换行）。
    #[must_use]
    pub fn encode_text(&self) -> String {
        let mut out = String::from(HEADER);
        for spec in RULE_SPECS {
            let val = self.get(spec.name).unwrap_or_else(|| spec.default_value());
            out.push('\n');
            out.push_str(spec.name);
            out.push('=');
            out.push_str(&val.format());
        }
        out
    }

    /// 从文本解码；缺失的规则沿用安全默认值，头损坏或取值越界时报错拒绝。
    pub fn decode_text(text: &str) -> Result<Self, String> {
        let mut lines = text.lines();
        let header = lines
            .next()
            .ok_or_else(|| "empty gamerules record".to_owned())?;
        if header != HEADER {
            return Err(format!("unsupported gamerules header: {header}"));
        }
        let mut rules = Self::default();
        for line in lines {
            if line.is_empty() {
                continue;
            }
            let (raw_key, raw_val) = line
                .split_once('=')
                .ok_or_else(|| format!("malformed gamerule entry: {line}"))?;
            let key = raw_key.trim();
            let val = raw_val.trim();
            if key.is_empty() || !key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
                return Err(format!("invalid gamerule key: {key}"));
            }
            if let Some(spec) = find_rule(key) {
                let parsed = spec.parse_value(val)?;
                rules.set(spec.name, parsed)?;
            }
        }
        Ok(rules)
    }

    /// 编码为确定性 UTF-8 字节序列。
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        self.encode_text().into_bytes()
    }

    /// 从字节序列解码；非 UTF-8、头错误或已知规则值非法时报错。
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let text = std::str::from_utf8(bytes).map_err(|_| "gamerules record is not valid utf-8")?;
        Self::decode_text(text)
    }
}

#[cfg(test)]
mod tests {
    use super::super::RuleValue;
    use super::*;

    #[test]
    fn round_trip_preserves_every_rule() {
        let rules = Gamerules {
            keep_inventory: true,
            do_daylight_cycle: false,
            do_weather_cycle: false,
            do_tile_drops: false,
            do_mob_loot: false,
            natural_regeneration: false,
            fall_damage: false,
            fire_damage: false,
            drowning_damage: false,
            freeze_damage: false,
            tnt_explodes: false,
            show_death_messages: false,
            do_immediate_respawn: true,
            reduced_debug_info: true,
            random_tick_speed: 42,
            players_sleeping_percentage: 50,
            spawn_radius: 256,
            max_entity_cramming: 8,
            ..Default::default()
        };

        let encoded = rules.to_bytes();
        let decoded = Gamerules::from_bytes(&encoded).unwrap();
        assert_eq!(decoded, rules);
        assert_eq!(decoded.to_bytes(), encoded);
    }

    #[test]
    fn partial_old_save_fills_safe_defaults_and_ignores_future_keys() {
        let partial = "mw-gamerules v1\nkeepInventory=true\nplayersSleepingPercentage=0\nfutureFlag=enabled\n";
        let decoded = Gamerules::decode_text(partial).unwrap();
        assert!(decoded.keep_inventory);
        assert_eq!(decoded.players_sleeping_percentage, 0);
        assert!(decoded.do_daylight_cycle);
        assert!(decoded.do_weather_cycle);
        assert!(decoded.do_tile_drops);
        assert_eq!(decoded.random_tick_speed, 3);
        assert_eq!(decoded.spawn_radius, 10);
        assert_eq!(decoded.max_entity_cramming, 24);
    }

    #[test]
    fn corrupt_header_and_bad_values_are_rejected() {
        assert!(Gamerules::from_bytes(b"").is_err());
        assert!(Gamerules::from_bytes(b"mw-gamerules v99\n").is_err());
        assert!(Gamerules::from_bytes(b"\xff\xfe").is_err());
        assert!(Gamerules::decode_text("mw-gamerules v1\nkeepInventory=maybe\n").is_err());
        assert!(
            Gamerules::decode_text("mw-gamerules v1\nplayersSleepingPercentage=101\n").is_err()
        );
        assert!(Gamerules::decode_text("mw-gamerules v1\nrandomTickSpeed=4097\n").is_err());
        assert!(Gamerules::decode_text("mw-gamerules v1\nspawnRadius=-1\n").is_err());
        assert!(Gamerules::decode_text("mw-gamerules v1\nmaxEntityCramming=257\n").is_err());
        assert!(Gamerules::decode_text("mw-gamerules v1\nno_equals_sign\n").is_err());
        assert!(Gamerules::decode_text("mw-gamerules v1\nbad key=true\n").is_err());
    }

    #[test]
    fn parse_and_set_handles_case_unknown_and_bounds() {
        let mut rules = Gamerules::default();
        assert_eq!(
            rules.parse_and_set("keepinventory", "true").unwrap(),
            ("keepInventory", RuleValue::Bool(true))
        );
        assert!(rules.keep_inventory);
        assert_eq!(
            rules.parse_and_set("doDaylightCycle", "off").unwrap(),
            ("doDaylightCycle", RuleValue::Bool(false))
        );
        assert!(!rules.do_daylight_cycle);
        assert!(rules.parse_and_set("noSuchRule", "true").is_err());
        assert!(rules.parse_and_set("spawnRadius", "1025").is_err());
        assert!(rules.parse_and_set("pvp", "2").is_err());
        assert_eq!(RULE_SPECS.len(), 30);
    }
}
