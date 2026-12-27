//! 从 `net_codec` 拆出：`decode`。

use super::*;

impl EssenceNet {
    pub(crate) fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader(bytes);
        let version = r.u8()?;
        if !(NO_TANKS..=VERSION).contains(&version) {
            return Err("存档版本不符".into());
        }
        let mut out = Self {
            settled: u64::from_le_bytes(r.take(8)?.try_into().unwrap()),
            active: r.u8()? == 1,
            ..Self::default()
        };
        for _ in 0..r.u32()? {
            let p = get_pos(&mut r)?;
            let t = EssenceStore::decode(&get_block(&mut r)?)?;
            if out.occupied(p) {
                return Err("存档重复占用同一位置".into());
            }
            out.terminals.insert(p, t);
        }
        let tanks = if version > NO_TANKS { r.u32()? } else { 0 };
        for _ in 0..tanks {
            let p = get_pos(&mut r)?;
            let t = get_tank(&mut r)?;
            if out.occupied(p) {
                return Err("存档重复占用同一位置".into());
            }
            out.tanks.insert(p, t);
        }
        let orphan = |t: &Tank| {
            t.share
                .is_some_and(|p| !out.tanks.get(&p).is_some_and(|r| r.share.is_none()))
        };
        if out.tanks.values().any(orphan) {
            return Err("同频谐罐连着不存在的主罐".into());
        }
        let pipes = if version > NO_PIPES { r.u32()? } else { 0 };
        for _ in 0..pipes {
            let p = get_pos(&mut r)?;
            let pipe = get_pipe(&mut r)?;
            if out.occupied(p) {
                return Err("存档重复占用同一位置".into());
            }
            out.pipes.insert(p, pipe);
        }
        let pumps = if version > NO_PIPES { r.u32()? } else { 0 };
        for _ in 0..pumps {
            let p = get_pos(&mut r)?;
            let dir = *Dir::ALL.get(usize::from(r.u8()?)).ok_or("未知朝向")?;
            if out.occupied(p) {
                return Err("存档重复占用同一位置".into());
            }
            out.pumps.insert(p, PumpUnit { dir });
        }
        let benches = if version > NO_BENCHES { r.u32()? } else { 0 };
        for _ in 0..benches {
            let p = get_pos(&mut r)?;
            let bench = decode_bench(&get_block(&mut r)?, version)?;
            if out.occupied(p) {
                return Err("存档重复占用同一位置".into());
            }
            if bench.link.is_some_and(|l| !out.terminals.contains_key(&l)) {
                return Err("工作台连着不存在的终端".into());
            }
            out.benches.insert(p, bench);
        }
        for _ in 0..r.u32()? {
            let p = get_pos(&mut r)?;
            let port = decode_port(&get_block(&mut r)?, version)?;
            if out.occupied(p) {
                return Err("存档重复占用同一位置".into());
            }
            let known = |t| out.tanks.contains_key(&t) || out.benches.contains_key(&t);
            if port.link.is_some_and(|l| !out.terminals.contains_key(&l))
                || port.tank.is_some_and(|t| !known(t))
            {
                return Err("端口连着不存在的设备".into());
            }
            out.ports.insert(p, port);
        }
        if !r.0.is_empty() {
            return Err("存档尾部有多余数据".into());
        }
        Ok(out)
    }
}
