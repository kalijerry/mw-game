//! 服主对地图功能的限制，随进服回复发给客户端。默认什么都不限。
//!
//! 服务端只决定规则，画面由客户端照做：改过的客户端可以不理会。

use anyhow::{bail, ensure, Result};

use crate::authority::AuthorityGrants;

/// 物品注册名最长字节数。
const MAX_ITEM: usize = 64;

/// 一个服务器的地图限制。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MapRules {
    /// 关掉小地图。
    pub no_minimap: bool,
    /// 关掉实体雷达。
    pub no_radar: bool,
    /// 关掉路标。
    pub no_waypoints: bool,
    /// 关掉洞穴图。
    pub no_caves: bool,
    /// 快捷栏或装备栏里带着这件物品才显示小地图。
    pub item: Option<String>,
}

impl MapRules {
    /// 读逗号分隔的关闭清单：`minimap`、`radar`、`waypoints`、`caves`。
    pub fn turn_off(&mut self, list: &str) -> Result<()> {
        for name in list.split([',', '，']).map(str::trim) {
            match name {
                "" => {}
                "minimap" => self.no_minimap = true,
                "radar" => self.no_radar = true,
                "waypoints" => self.no_waypoints = true,
                "caves" => self.no_caves = true,
                other => bail!("地图功能“{other}”不认识（minimap、radar、waypoints、caves）"),
            }
        }
        Ok(())
    }

    /// 设置要带着的物品；空串表示不要求。
    pub fn require(&mut self, item: &str) -> Result<()> {
        let item = item.trim();
        ensure!(item.len() <= MAX_ITEM, "物品注册名太长");
        self.item = (!item.is_empty()).then(|| item.to_owned());
        Ok(())
    }

    /// 一个开关字节、一个长度字节、物品名。
    pub(in crate::authority) fn encode(&self, out: &mut Vec<u8>) {
        let flags = [
            self.no_minimap,
            self.no_radar,
            self.no_waypoints,
            self.no_caves,
        ];
        out.push(
            flags
                .iter()
                .enumerate()
                .fold(0, |m, (i, on)| m | u8::from(*on) << i),
        );
        let item = self.item.as_deref().unwrap_or("");
        out.push(item.len() as u8);
        out.extend(item.as_bytes());
    }

    /// 读出一份，返回它和剩下的字节。
    pub(in crate::authority) fn decode(bytes: &[u8]) -> Result<(Self, &[u8])> {
        let [mask, len, rest @ ..] = bytes else {
            bail!("truncated map rules");
        };
        let len = usize::from(*len);
        ensure!(
            *mask < 16 && len <= MAX_ITEM && rest.len() >= len,
            "invalid map rules"
        );
        let (item, rest) = rest.split_at(len);
        let item = std::str::from_utf8(item)?;
        let on = |i: u8| mask & 1 << i != 0;
        let rules = Self {
            no_minimap: on(0),
            no_radar: on(1),
            no_waypoints: on(2),
            no_caves: on(3),
            item: (!item.is_empty()).then(|| item.to_owned()),
        };
        Ok((rules, rest))
    }
}

impl AuthorityGrants {
    /// 设定地图限制。开服前设。
    pub fn set_map_rules(&mut self, rules: MapRules) {
        self.map_rules = rules;
    }

    pub(in crate::authority) fn map_rules(&self) -> &MapRules {
        &self.map_rules
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_round_trip_and_leave_the_rest_alone() {
        let mut rules = MapRules::default();
        rules.turn_off("radar, caves").unwrap();
        rules.require("base:lantern").unwrap();
        assert!(rules.no_radar && rules.no_caves && !rules.no_minimap);
        assert!(rules.turn_off("sonar").is_err());
        for case in [MapRules::default(), rules] {
            let mut bytes = Vec::new();
            case.encode(&mut bytes);
            bytes.push(9);
            assert_eq!(MapRules::decode(&bytes).unwrap(), (case, [9].as_slice()));
        }
        assert!(MapRules::decode(&[0]).is_err());
        assert!(MapRules::decode(&[0, 3, b'a']).is_err());
    }
}
