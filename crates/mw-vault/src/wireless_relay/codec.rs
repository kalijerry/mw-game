//! 无线中继登记表的二进制编码与解码。

use std::collections::BTreeSet;

use mw_coord::Coord;

use super::{RelayAnchor, RelayChannel, RelayMedium, RelayRegistry, RelayRole, RelayTier};
use crate::codec::{In, Out};

const CODEC_VERSION: u8 = 1;

impl RelayRegistry {
    /// 序列化登记表（锚点、窗口额度与待机结算记录）。
    pub fn encode(&self) -> Vec<u8> {
        let mut o = Out::default();
        o.u8(CODEC_VERSION);
        o.len(self.anchors.len());
        for a in self.anchors.values() {
            o.u32(a.id);
            o.u32(a.channel.net);
            o.u32(a.channel.id);
            o.u8(a.medium as u8);
            o.u8(a.role as u8);
            o.u8(a.tier as u8);
            o.u32(a.area);
            for c in a.at {
                o.u64(c as u64);
            }
            o.u8(u8::from(a.online));
            o.u64(a.energy_buffer);
            o.len(a.authorized.len());
            for &who in &a.authorized {
                o.u64(who);
            }
        }
        o.len(self.quota.len());
        for (&(net, ch, med), &(win, used)) in &self.quota {
            o.u32(net);
            o.u32(ch);
            o.u8(med);
            o.u64(win);
            o.u64(used);
        }
        o.len(self.standby_paid.len());
        for (&id, &win) in &self.standby_paid {
            o.u32(id);
            o.u64(win);
        }
        o.0
    }

    /// 反序列化登记表，严格校验版本、枚举与多余尾字节。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut i = In(bytes);
        if i.u8()? != CODEC_VERSION {
            return Err("无线中继存档版本不支持".into());
        }
        let mut out = Self::new();
        for _ in 0..i.len()? {
            let id = i.u32()?;
            let net = i.u32()?;
            let ch = i.u32()?;
            let medium = RelayMedium::from_byte(i.u8()?).ok_or("中继介质非法")?;
            let role = RelayRole::from_byte(i.u8()?).ok_or("中继角色非法")?;
            let tier = RelayTier::from_byte(i.u8()?).ok_or("中继档位非法")?;
            let area = i.u32()?;
            let at = [i.u64()? as Coord, i.u64()? as Coord, i.u64()? as Coord];
            let online = match i.u8()? {
                0 => false,
                1 => true,
                _ => return Err("中继在线标志非法".into()),
            };
            let energy_buffer = i.u64()?;
            let mut authorized = BTreeSet::new();
            for _ in 0..i.len()? {
                authorized.insert(i.u64()?);
            }
            let anchor = RelayAnchor {
                id,
                channel: RelayChannel { net, id: ch },
                medium,
                role,
                tier,
                area,
                at,
                online,
                energy_buffer,
                authorized,
            };
            if out.anchors.insert(id, anchor).is_some() {
                return Err("中继锚点编号重复".into());
            }
        }
        for _ in 0..i.len()? {
            let key = (i.u32()?, i.u32()?, i.u8()?);
            let _ = RelayMedium::from_byte(key.2).ok_or("中继额度介质非法")?;
            out.quota.insert(key, (i.u64()?, i.u64()?));
        }
        for _ in 0..i.len()? {
            out.standby_paid.insert(i.u32()?, i.u64()?);
        }
        if !i.0.is_empty() {
            return Err("无线中继存档存在多余字节".into());
        }
        Ok(out)
    }
}
