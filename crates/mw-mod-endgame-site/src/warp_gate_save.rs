//! 跃迁门站点与终局勋章簿的二进制存档编解码（域 `workshop_warp_gate`）。

use crate::warp_gate::WarpGateSite;
use mw_endgame::endgame_cls_reward::Medals;
use mw_endgame::warp_gate::{WarpGateSaved, WarpGateState};
use mw_runtime::{Reader, Writer};
use std::collections::BTreeMap;

/// 存档格式版本号。
const SAVE_VERSION: u8 = 1;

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
            w.pos(pos).u8(s.segments_mask).u64(s.fuel).u64(s.charge_ms);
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
            let charge_ms = r.u64().map_err(cut)?;
            let activated_at_ms = match r.u8().map_err(cut)? {
                0 => None,
                1 => Some(r.u64().map_err(cut)?),
                _ => return Err("跃迁门激活标志非法".into()),
            };
            let saved = WarpGateSaved {
                segments_mask,
                fuel,
                charge_ms,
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
