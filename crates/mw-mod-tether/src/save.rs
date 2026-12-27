//! 存档：每个锚点的位置、类型、放下的段数和手上这一段的进度。

use std::collections::BTreeMap;

use mw_tether::Anchor;
use mw_world::{put_pos, take_pos, BlockPos};

use crate::site::{key, State, TetherSite, LOWER_MS};

const VERSION: u8 = 1;
const KINDS: [Anchor; 3] = [Anchor::Sea, Anchor::Plain, Anchor::Mountain];

impl TetherSite {
    /// 存成字节。
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        out.extend((self.anchors.len() as u32).to_le_bytes());
        for (p, s) in &self.anchors {
            put_pos(&mut out, BlockPos::new(p[0], p[1], p[2]));
            let kind = KINDS.iter().position(|k| *k == s.cable.anchor());
            out.push(kind.unwrap_or(1) as u8);
            out.extend(s.cable.lowered().to_le_bytes());
            out.extend(s.running.map_or(u64::MAX, |ms| ms).to_le_bytes());
        }
        out
    }

    /// 从字节读回，替换现有状态；读不出时保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.anchors = read(bytes).ok_or("缆绳状态损坏")?;
        Ok(())
    }
}

fn take<const N: usize>(bytes: &mut &[u8]) -> Option<[u8; N]> {
    let (head, tail) = bytes.split_first_chunk::<N>()?;
    *bytes = tail;
    Some(*head)
}

fn read(mut r: &[u8]) -> Option<BTreeMap<[mw_world::Coord; 3], State>> {
    if take(&mut r)? != [VERSION] {
        return None;
    }
    let mut out = BTreeMap::new();
    for _ in 0..u32::from_le_bytes(take(&mut r)?) {
        let pos = key(take_pos(&mut r).ok()?);
        let [kind] = take(&mut r)?;
        let mut state = State::new(*KINDS.get(usize::from(kind))?);
        let lowered = u32::from_le_bytes(take(&mut r)?);
        if lowered > state.cable.anchor().segments() {
            return None;
        }
        (0..lowered).for_each(|_| state.lower_one());
        let running = u64::from_le_bytes(take(&mut r)?);
        state.running = (running != u64::MAX).then_some(running);
        if state.running.is_some_and(|ms| ms >= LOWER_MS) || out.insert(pos, state).is_some() {
            return None;
        }
    }
    r.is_empty().then_some(out)
}
