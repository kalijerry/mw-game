//! 无线状态的存档。

use super::{Kind, RadioSite, Survey};
use mw_world::{put_pos, take_pos, BlockId};

const VERSION: u8 = 1;

fn take<const N: usize>(bytes: &mut &[u8]) -> Result<[u8; N], String> {
    let (head, rest) = bytes.split_first_chunk().ok_or("无线状态不完整")?;
    *bytes = rest;
    Ok(*head)
}

impl RadioSite {
    /// 存档字节：版本；件（坐标、种类、频道、遥控许可与停机）；勘测（两端坐标、长度、两张位图）。
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        out.extend((self.pieces.len() as u32).to_le_bytes());
        for (&p, id) in &self.pieces {
            put_pos(&mut out, p);
            out.push(match self.kinds.get(id) {
                Some(&Kind::Antenna(n)) => n,
                Some(Kind::Console) => 6,
                _ => 7,
            });
            out.push(self.channels.get(&p).copied().unwrap_or(0));
            let flags = [&self.open, &self.stopped].map(|s| u8::from(s.contains(&p)));
            out.push(flags[0] | (flags[1] << 1));
        }
        out.extend((self.surveys.len() as u32).to_le_bytes());
        for (&(a, b), s) in &self.surveys {
            put_pos(&mut out, a);
            put_pos(&mut out, b);
            out.extend((s.steps as u32).to_le_bytes());
            out.extend(&s.seen);
            out.extend(&s.solid);
        }
        out
    }

    /// 读回存档。方块表里没有的种类丢掉。
    pub fn load(&mut self, mut bytes: &[u8]) -> Result<(), String> {
        let bytes = &mut bytes;
        if take::<1>(bytes)?[0] != VERSION {
            return Err("无线状态版本不认识".into());
        }
        self.pieces.clear();
        self.channels.clear();
        self.open.clear();
        self.stopped.clear();
        self.surveys.clear();
        for _ in 0..u32::from_le_bytes(take(bytes)?) {
            let p = take_pos(bytes)?;
            let [kind, channel, flags] = take::<3>(bytes)?;
            let kind = match kind {
                0..=5 => Kind::Antenna(kind),
                6 => Kind::Console,
                _ => Kind::Terminal,
            };
            let ids = self.kinds.iter().find(|(_, &k)| k == kind);
            let Some((&id, _)): Option<(&BlockId, _)> = ids else {
                continue;
            };
            self.pieces.insert(p, id);
            if channel != 0 {
                self.channels.insert(p, channel);
            }
            if flags & 1 != 0 {
                self.open.insert(p);
            }
            if flags & 2 != 0 {
                self.stopped.insert(p);
            }
        }
        for _ in 0..u32::from_le_bytes(take(bytes)?) {
            let a = take_pos(bytes)?;
            let b = take_pos(bytes)?;
            let steps = u32::from_le_bytes(take(bytes)?) as usize;
            let len = steps.div_ceil(8);
            if bytes.len() < len * 2 {
                return Err("无线状态不完整".into());
            }
            let survey = Survey {
                steps,
                seen: bytes[..len].to_vec(),
                solid: bytes[len..len * 2].to_vec(),
            };
            *bytes = &bytes[len * 2..];
            self.surveys.insert((a, b), survey);
        }
        Ok(())
    }
}
