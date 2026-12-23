//! 存档：见过的方块，和发射规则自己的那一段。

use mw_launch::Launches;
use mw_runtime::{put3, take3};

use crate::site::{LaunchSite, Part};

const VERSION: u8 = 1;

impl LaunchSite {
    /// 存成字节。
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        out.extend((self.parts.len() as u32).to_le_bytes());
        for (p, (part, turn)) in &self.parts {
            put3(&mut out, *p);
            let tag = match part {
                Part::Pad => 0,
                Part::Dock => 1,
                Part::Tower => 2,
                Part::Desk(false) => 3,
                Part::Desk(true) => 4,
            };
            out.extend([tag, *turn]);
        }
        out.extend(self.launches.save());
        out
    }

    /// 从字节读回，替换现有状态；读不出时保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut next = Self {
            blocks: self.blocks.clone(),
            can: self.can,
            launches: Launches::new(self.launches.models().to_vec()),
            ..Self::default()
        };
        next.read(bytes).ok_or("发射场状态损坏")?;
        *self = next;
        Ok(())
    }

    fn read(&mut self, bytes: &[u8]) -> Option<()> {
        let ([version], rest) = bytes.split_first_chunk::<1>()?;
        let (n, mut rest) = rest.split_first_chunk::<4>()?;
        if *version != VERSION {
            return None;
        }
        for _ in 0..u32::from_le_bytes(*n) {
            let p = take3(&mut rest).ok()?;
            let ([tag, turn], tail) = rest.split_first_chunk::<2>()?;
            rest = tail;
            let part = match tag {
                0 => Part::Pad,
                1 => Part::Dock,
                2 => Part::Tower,
                3 => Part::Desk(false),
                4 => Part::Desk(true),
                _ => return None,
            };
            if *turn > 3 {
                return None;
            }
            self.parts.insert(p, (part, *turn));
        }
        self.launches = Launches::load(self.launches.models().to_vec(), rest).ok()?;
        // 每座台都要有自己的状态，反过来也一样，不然火箭没人认。
        let pads = self.parts.iter().filter(|(_, part)| part.0 == Part::Pad);
        if !self.launches.pads().eq(pads.map(|(p, _)| *p)) {
            return None;
        }
        self.relink();
        Some(())
    }
}
