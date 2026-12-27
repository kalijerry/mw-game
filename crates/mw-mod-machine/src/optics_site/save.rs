//! 光路状态的存档。

use super::{BeamState, OpticsSite};
use mw_machine::{Beam, Factory};
use mw_world::{put_pos, take_pos, BlockId};
use std::collections::{BTreeMap, BTreeSet};

const VERSION: u8 = 1;

impl OpticsSite {
    /// 存档字节：版本；件（坐标、名字序号、朝向）；挡光格；光走过的格子；工位结果。
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        out.extend((self.pieces.len() as u32).to_le_bytes());
        let ids = self.ids();
        for (&p, id) in &self.pieces {
            put_pos(&mut out, p);
            let &(name, turn) = ids.get(id).unwrap_or(&(u8::MAX, 0));
            out.extend([name, turn]);
        }
        for set in [&self.walls, &self.path] {
            out.extend((set.len() as u32).to_le_bytes());
            set.iter().for_each(|&p| put_pos(&mut out, p));
        }
        for (&p, &state) in &self.stations {
            put_pos(&mut out, p);
            out.extend(match state {
                BeamState::Dark => [0, 0, 0],
                BeamState::Weak => [1, 0, 0],
                BeamState::Scattered => [2, 0, 0],
                BeamState::Lit(b) => [3, b.quality, (b.power_pct / 10) as u8],
            });
        }
        out
    }

    /// 方块编号到（名字序号，朝向）。
    fn ids(&self) -> BTreeMap<BlockId, (u8, u8)> {
        self.order
            .iter()
            .enumerate()
            .flat_map(|(n, turns)| {
                turns
                    .iter()
                    .enumerate()
                    .map(move |(t, &id)| (id, (n as u8, t as u8)))
            })
            .collect()
    }

    /// 读回存档，并把结果交给工位机器。
    pub fn load(&mut self, factory: &mut Factory, bytes: &[u8]) -> Result<(), String> {
        const SHORT: &str = "光路状态长度不对";
        fn take<const N: usize>(rest: &mut &[u8]) -> Result<[u8; N], String> {
            let (&head, tail) = rest.split_first_chunk().ok_or(SHORT)?;
            *rest = tail;
            Ok(head)
        }
        let (&version, mut rest) = bytes.split_first().ok_or("光路状态为空")?;
        if version != VERSION {
            return Err("光路状态版本不对".into());
        }
        let (mut pieces, mut stations) = (BTreeMap::new(), BTreeMap::new());
        for _ in 0..u32::from_le_bytes(take(&mut rest)?) {
            let p = take_pos(&mut rest)?;
            let [name, turn] = take(&mut rest)?;
            let block = self.order.get(usize::from(name));
            if let Some(&id) = block.and_then(|turns| turns.get(usize::from(turn))) {
                pieces.insert(p, id);
            }
        }
        let mut sets = [BTreeSet::new(), BTreeSet::new()];
        for set in &mut sets {
            for _ in 0..u32::from_le_bytes(take(&mut rest)?) {
                set.insert(take_pos(&mut rest)?);
            }
        }
        while !rest.is_empty() {
            let p = take_pos(&mut rest)?;
            let state = match take::<3>(&mut rest)? {
                [0, ..] => BeamState::Dark,
                [1, ..] => BeamState::Weak,
                [2, ..] => BeamState::Scattered,
                [_, quality, pct] => BeamState::Lit(Beam {
                    quality,
                    power_pct: u16::from(pct) * 10,
                }),
            };
            stations.insert(p, state);
        }
        [self.walls, self.path] = sets;
        (self.pieces, self.stations) = (pieces, stations);
        self.relink(factory);
        Ok(())
    }
}
