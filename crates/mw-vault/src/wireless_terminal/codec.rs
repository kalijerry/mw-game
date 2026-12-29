//! 便携无线终端的二进制编码与解码（含重发去重记录，保障读档后仍不重复扣电或重复下单）。

use mw_coord::Coord;

use super::WirelessTerminal;
use crate::codec::{In, Out};
use crate::pocket::Pocket;
use crate::wireless_config::TerminalTier;

const CODEC_VERSION: u8 = 1;

impl WirelessTerminal {
    /// 序列化便携终端状态及近期操作去重记录。
    pub fn encode(&self) -> Vec<u8> {
        let mut o = Out::default();
        o.u8(CODEC_VERSION);
        o.u8(self.tier as u8);
        o.u32(self.pocket.battery);
        match (self.pocket.bound(), self.core_anchor) {
            (Some((net, by)), Some((area, at))) => {
                o.u8(1);
                o.u32(net);
                o.u64(by);
                o.u32(area);
                for c in at {
                    o.u64(c as u64);
                }
            }
            _ => o.u8(0),
        }
        let entries: Vec<(u64, u64, u64)> = self.pocket.replay_entries().collect();
        o.len(entries.len());
        for (op, fp, res) in entries {
            o.u64(op);
            o.u64(fp);
            o.u64(res);
        }
        o.0
    }

    /// 反序列化便携终端状态，严格校验版本、档位与多余尾字节。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut i = In(bytes);
        if i.u8()? != CODEC_VERSION {
            return Err("无线终端存档版本不支持".into());
        }
        let tier = TerminalTier::from_byte(i.u8()?).ok_or("无线终端档位非法")?;
        let mut pocket = Pocket::new();
        pocket.battery = i.u32()?;
        let core_anchor = match i.u8()? {
            0 => None,
            1 => {
                let net = i.u32()?;
                let by = i.u64()?;
                let area = i.u32()?;
                let at = [i.u64()? as Coord, i.u64()? as Coord, i.u64()? as Coord];
                pocket.bind(net, by);
                Some((area, at))
            }
            _ => return Err("无线终端绑定标志非法".into()),
        };
        let n = i.len()?;
        let mut entries = Vec::with_capacity(n.min(1_024));
        for _ in 0..n {
            entries.push((i.u64()?, i.u64()?, i.u64()?));
        }
        pocket.restore_replay(entries);
        if !i.0.is_empty() {
            return Err("无线终端存档存在多余字节".into());
        }
        Ok(Self {
            pocket,
            tier,
            core_anchor,
        })
    }
}
