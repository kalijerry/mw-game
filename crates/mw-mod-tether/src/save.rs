//! 存档：每个锚点的位置、类型、放下的段数和手上这一段的进度，会车站、导电芯、船坞舱段、爬升器、班表和在途货舱。

use std::collections::BTreeMap;

use mw_tether::Anchor;
use mw_world::{put_pos, take_pos, BlockPos};

use crate::climb::{one_way, Down, Haul, Pod, MAX_STATIONS};
use crate::site::{key, State, TetherSite, LOWER_MS};
use crate::DOCK_SECTIONS;

const VERSION: u8 = 6;
const PODS: [Pod; 8] = [
    Pod::Power,
    Pod::Water,
    Pod::Crystal,
    Pod::Fiber,
    Pod::Alloy,
    Pod::Dock,
    Pod::Assembly,
    Pod::Probe,
];
const BACKS: [Option<Down>; 3] = [None, Some(Down::Goods), Some(Down::Pod)];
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
            out.extend([s.climbers, s.stations, u8::from(s.core), s.dock]);
            out.extend(s.clock.to_le_bytes());
            for car in s.cars {
                // 0 是空车位；货舱和下行货按表里的位置记。
                let pod = car.and_then(|h| PODS.iter().position(|p| *p == h.pod));
                let back = car.and_then(|h| BACKS.iter().position(|b| *b == h.back));
                out.push(pod.map_or(0, |n| n as u8 + 1));
                out.push(back.unwrap_or(0) as u8);
                out.extend(car.map_or(0, |h| h.ms).to_le_bytes());
            }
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
        let [climbers, stations, core, dock] = take(&mut r)?;
        if stations > MAX_STATIONS || climbers > stations + 1 || dock > DOCK_SECTIONS {
            return None;
        }
        (state.climbers, state.stations) = (climbers, stations);
        state.core = core != 0;
        state.dock = dock;
        let round = one_way(state.cable.anchor().segments()) * 2;
        state.clock = u64::from_le_bytes(take(&mut r)?);
        for car in 0..state.cars.len() {
            let [pod, back] = take(&mut r)?;
            let ms = u64::from_le_bytes(take(&mut r)?);
            let pod = match pod.checked_sub(1) {
                None => None,
                Some(n) => Some(*PODS.get(usize::from(n))?),
            };
            let back = *BACKS.get(usize::from(back))?;
            let landed = ms == round && back.is_some();
            if (ms >= round && !landed) || (pod.is_some() && car >= usize::from(climbers)) {
                return None;
            }
            state.cars[car] = pod.map(|pod| Haul { pod, ms, back });
        }
        if state.clock >= round {
            return None;
        }
        if state.running.is_some_and(|ms| ms >= LOWER_MS) || out.insert(pos, state).is_some() {
            return None;
        }
    }
    r.is_empty().then_some(out)
}
