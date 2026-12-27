//! 跃迁门站点与终局勋章簿的二进制存档编解码（域 `workshop_warp_gate`）。

use crate::warp_gate::WarpGateSite;
use mw_endgame::endgame_cls_reward::Medals;
use mw_endgame::warp_gate::commission::Commission;
use mw_endgame::warp_gate::voyage::Voyage;
use mw_endgame::warp_gate::{WarpGateSaved, WarpGateState, WarpSegment};
use mw_runtime::{Reader, Writer};
use std::collections::BTreeMap;

/// 存档格式版本号。
const SAVE_VERSION: u8 = 3;

impl WarpGateSite {
    /// 编码跃迁门状态、通关记录与终局勋章簿。
    pub fn save(&self) -> Vec<u8> {
        let st = self.client.shared.read().unwrap_or_else(|e| e.into_inner());
        let mut all = st.pending.clone();
        for (&pos, row) in &st.rows {
            all.insert(pos, row.state.save());
        }
        let mut w = Writer::new();
        w.u8(SAVE_VERSION)
            .u32(u32::from(st.medals.mask()))
            .u8(u8::from(st.emitted));
        match st.victory {
            Some((pos, at_ms)) => {
                w.u8(1).pos(pos).u64(at_ms);
            }
            None => {
                w.u8(0);
            }
        }
        w.u32(all.len() as u32);
        for (pos, s) in all {
            let c = s.commission;
            w.pos(pos).u8(s.segments_mask).u64(s.fuel);
            let v = s.voyage;
            w.u8(u8::from(s.light)).u8(s.rework);
            w.u8(v.level).u8(u8::from(v.running)).u64(v.at_ms);
            w.u32(v.done).u32(v.particles).u32(v.ore);
            w.u8(c.hoisted).u8(c.sector);
            w.u8(c.checked)
                .u8(c.testing.map_or(0, WarpSegment::bit))
                .u8(u8::from(c.trial))
                .u8(c.stage)
                .u64(c.at_ms)
                .u64(c.lapse_ms);
            match s.activated_at_ms {
                Some(at) => {
                    w.u8(1).u64(at);
                }
                None => {
                    w.u8(0);
                }
            }
        }
        w.finish()
    }

    /// 解码并恢复存档字节；损坏或未知位整体拒绝。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let cut = |_| "跃迁门存档被截断".to_string();
        let mut r = Reader::new(bytes);
        if r.u8().map_err(|_| "跃迁门存档为空")? != SAVE_VERSION {
            return Err("未知的跃迁门存档版本".into());
        }
        let mask =
            u16::try_from(r.u32().map_err(cut)?).map_err(|_| "勋章位掩码越界".to_string())?;
        let mut medals = Medals::new();
        medals.load_mask(mask)?;
        let emitted = r.u8().map_err(cut)? != 0;
        let victory = match r.u8().map_err(cut)? {
            0 => None,
            1 => Some((r.pos().map_err(cut)?, r.u64().map_err(cut)?)),
            _ => return Err("跃迁门通关标志非法".into()),
        };
        let count = r.u32().map_err(cut)?;
        let mut pending = BTreeMap::new();
        for _ in 0..count {
            let pos = r.pos().map_err(cut)?;
            let segments_mask = r.u8().map_err(cut)?;
            let fuel = r.u64().map_err(cut)?;
            let light = r.u8().map_err(cut)? != 0;
            let rework = r.u8().map_err(cut)?;
            let voyage = Voyage {
                level: r.u8().map_err(cut)?,
                running: r.u8().map_err(cut)? != 0,
                at_ms: r.u64().map_err(cut)?,
                done: r.u32().map_err(cut)?,
                particles: r.u32().map_err(cut)?,
                ore: r.u32().map_err(cut)?,
            };
            let hoisted = r.u8().map_err(cut)?;
            let sector = r.u8().map_err(cut)?;
            let checked = r.u8().map_err(cut)?;
            let testing = match r.u8().map_err(cut)? {
                0 => None,
                bit => Some(
                    WarpSegment::ALL
                        .into_iter()
                        .find(|s| s.bit() == bit)
                        .ok_or("跃迁门验收分段非法")?,
                ),
            };
            let commission = Commission {
                hoisted,
                sector,
                checked,
                testing,
                trial: r.u8().map_err(cut)? != 0,
                stage: r.u8().map_err(cut)?,
                at_ms: r.u64().map_err(cut)?,
                lapse_ms: r.u64().map_err(cut)?,
            };
            let activated_at_ms = match r.u8().map_err(cut)? {
                0 => None,
                1 => Some(r.u64().map_err(cut)?),
                _ => return Err("跃迁门激活标志非法".into()),
            };
            let saved = WarpGateSaved {
                segments_mask,
                light,
                rework,
                voyage,
                fuel,
                commission,
                activated_at_ms,
            };
            let mut probe = WarpGateState::new();
            probe.load(saved)?;
            if pending.insert(pos, saved).is_some() {
                return Err("跃迁门存档里位置重复".into());
            }
        }
        if !r.is_empty() {
            return Err("跃迁门存档尾部多余".into());
        }
        let mut st = self
            .client
            .shared
            .write()
            .unwrap_or_else(|e| e.into_inner());
        for (pos, row) in st.rows.iter_mut() {
            if let Some(saved) = pending.remove(pos) {
                row.state.load(saved)?;
            }
        }
        st.pending = pending;
        st.medals = medals;
        st.victory = victory;
        st.emitted = emitted;
        Ok(())
    }
}
