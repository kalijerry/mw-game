//! 跃迁门站点与终局勋章簿的二进制存档编解码（域 `workshop_warp_gate`）。

use crate::warp_gate::WarpGateSite;
use mw_endgame::endgame_cls_reward::Medals;
use mw_endgame::warp_gate::commission::Commission;
use mw_endgame::warp_gate::ring::{Berth, Ring};
use mw_endgame::warp_gate::sector::{Grade, SECTOR_COUNT};
use mw_endgame::warp_gate::voyage::Voyage;
use mw_endgame::warp_gate::{Side, WarpGateSaved, WarpGateState};
use mw_runtime::{Reader, Writer};
use std::collections::BTreeMap;

/// 存档格式版本号。
const SAVE_VERSION: u8 = 6;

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
            w.pos(pos).u64(s.fuel);
            write_ring(&mut w, &s.ring);
            let v = s.voyage;
            w.u8(s.rework[0]).u8(s.rework[1]).u8(s.rework[2]);
            w.u8(v.level).u8(u8::from(v.running)).u64(v.at_ms);
            w.u32(v.done).u32(v.particles).u32(v.ore);
            w.u8(u8::from(c.trial))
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
            let fuel = r.u64().map_err(cut)?;
            let ring = read_ring(&mut r)?;
            let mut rework = [0; 3];
            for n in &mut rework {
                *n = r.u8().map_err(cut)?;
            }
            let voyage = Voyage {
                level: r.u8().map_err(cut)?,
                running: r.u8().map_err(cut)? != 0,
                at_ms: r.u64().map_err(cut)?,
                done: r.u32().map_err(cut)?,
                particles: r.u32().map_err(cut)?,
                ore: r.u32().map_err(cut)?,
            };
            let commission = Commission {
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
                ring,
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

/// 环位按档位记一字节（0 为空），工位有无各记一字节。
fn write_ring(w: &mut Writer, ring: &Ring) {
    for grade in ring.grades {
        w.u8(grade.map_or(0, |g| g as u8 + 1));
    }
    w.u32(u32::from(ring.passed));
    for berth in ring.berths {
        match berth {
            Some(b) => {
                w.u8(1).u8(b.pos).u8(u8::from(b.testing));
                w.u8(u8::from(b.prebuilt));
                w.u8(b.tool.map_or(0, |s| s as u8 + 1)).u8(b.away);
                w.u64(b.at_ms).u64(b.lapse_ms);
            }
            None => {
                w.u8(0);
            }
        }
    }
}

fn read_ring(r: &mut Reader) -> Result<Ring, String> {
    let cut = |_| "跃迁门存档被截断".to_string();
    let mut ring = Ring::default();
    for pos in 0..usize::from(SECTOR_COUNT) {
        ring.grades[pos] = match r.u8().map_err(cut)? {
            0 => None,
            n => Some(
                *Grade::ALL
                    .get(usize::from(n - 1))
                    .ok_or("跃迁门扇区档位非法")?,
            ),
        };
    }
    ring.passed = u16::try_from(r.u32().map_err(cut)?).map_err(|_| "跃迁门扇区掩码越界")?;
    for berth in &mut ring.berths {
        if r.u8().map_err(cut)? != 0 {
            *berth = Some(Berth {
                pos: r.u8().map_err(cut)?,
                testing: r.u8().map_err(cut)? != 0,
                prebuilt: r.u8().map_err(cut)? != 0,
                tool: match r.u8().map_err(cut)? {
                    0 => None,
                    n => Some(
                        *Side::ALL
                            .get(usize::from(n - 1))
                            .ok_or("跃迁门工装方位非法")?,
                    ),
                },
                away: r.u8().map_err(cut)?,
                at_ms: r.u64().map_err(cut)?,
                lapse_ms: r.u64().map_err(cut)?,
            });
        }
    }
    Ok(ring)
}
