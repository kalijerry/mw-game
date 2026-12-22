//! 压板线接线：主机架本身是一台压板机，排成线时整批压（[`mw_machine::Machine::set_bulk`]），散了就一次压一份。
//!
//! 进出料、供电、存批次都走机器本身，这里只记哪些主机架成了线、几台机架，
//! 好让读档后旁边区块还没载入时照样整批压。

use mw_machine::press_line::{Found, Part, Parts, LINE_RUNS};
use mw_machine::Factory;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, World, WorldEvent, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};

const VERSION: u8 = 1;
/// 一条线上两台主格最远隔几格。
const SPAN: i32 = 4;

/// 全部压板线。
#[derive(Debug, Default)]
pub struct PressLineSite {
    parts: Parts,
    /// 主机架位置与机架台数。
    formed: BTreeMap<BlockPos, u8>,
}

impl PressLineSite {
    /// 按方块表解析部件编号。
    pub fn new(blocks: &dyn BlockRegistry) -> Self {
        Self {
            parts: Parts::new(blocks),
            formed: BTreeMap::new(),
        }
    }

    /// 主机架 `pos` 成了线时一批最多压几份。
    pub fn runs(&self, pos: BlockPos) -> Option<u32> {
        let stands = usize::from(*self.formed.get(&pos)?);
        LINE_RUNS.get(stands - 1).copied()
    }

    /// 处理世界变化：只重看碰得到的线。旁边没载入、说不准的保持原样。
    pub fn apply(&mut self, factory: &mut Factory, world: &World, events: &[WorldEvent]) {
        let mut look = BTreeSet::new();
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, old, new } => {
                    let (was, is) = (self.parts.of(old), self.parts.of(new));
                    if was.is_none() && is.is_none() {
                        continue;
                    }
                    if was.is_some_and(|(p, _)| p == Part::Press) {
                        self.set(factory, pos, 0);
                    }
                    for k in -SPAN..=SPAN {
                        look.extend([pos.offset([k, 0, 0]), pos.offset([0, 0, k])]);
                    }
                }
                WorldEvent::ChunkLoaded(at) => {
                    let Some(chunk) = world.chunk(at) else {
                        continue;
                    };
                    if !chunk.present().any(|id| self.parts.of(id).is_some()) {
                        continue;
                    }
                    for (p, id) in chunk.iter() {
                        if self.parts.of(id).is_some() {
                            let cell = |c: i32, l: u8| c * CHUNK_SIZE + i32::from(l);
                            look.insert(BlockPos::new(
                                cell(at.x, p.x),
                                cell(at.y, p.y),
                                cell(at.z, p.z),
                            ));
                        }
                    }
                }
                WorldEvent::ChunkUnloaded(_) => {}
            }
        }
        for pos in look {
            let part = world.block(pos).and_then(|b| self.parts.of(b));
            match (part, self.parts.line(world, pos)) {
                (None, _) | (_, Found::Unloaded) => {}
                (Some(_), Found::Line(line)) => self.set(factory, line.press, line.stands as u8),
                (Some((Part::Press, _)), Found::Broken) => self.set(factory, pos, 0),
                _ => {}
            }
        }
    }

    /// 把整批的份数写给机器；机器晚于存档出现时靠它补上。
    pub fn relink(&self, factory: &mut Factory) {
        for (&pos, &stands) in &self.formed {
            tell(factory, pos, stands);
        }
    }

    fn set(&mut self, factory: &mut Factory, press: BlockPos, stands: u8) {
        if stands == 0 {
            self.formed.remove(&press);
        } else {
            self.formed.insert(press, stands);
        }
        tell(factory, press, stands);
    }

    /// 存档字节：版本、个数、每条线主机架的坐标与机架台数。
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        out.extend((self.formed.len() as u32).to_le_bytes());
        for (pos, &stands) in &self.formed {
            for v in [pos.x, pos.y, pos.z] {
                out.extend(v.to_le_bytes());
            }
            out.push(stands);
        }
        out
    }

    /// 读回存档。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let (&version, rest) = bytes.split_first().ok_or("压板线状态为空")?;
        if version != VERSION || rest.len() < 4 {
            return Err("压板线状态版本不对".into());
        }
        let (count, body) = rest.split_at(4);
        let count = u32::from_le_bytes([count[0], count[1], count[2], count[3]]) as usize;
        if count.checked_mul(13) != Some(body.len()) {
            return Err("压板线状态长度不对".into());
        }
        let mut formed = BTreeMap::new();
        for row in body.chunks_exact(13) {
            let int = |i: usize| i32::from_le_bytes([row[i], row[i + 1], row[i + 2], row[i + 3]]);
            if !(1..=LINE_RUNS.len()).contains(&usize::from(row[12])) {
                return Err("压板线的机架台数不对".into());
            }
            formed.insert(BlockPos::new(int(0), int(4), int(8)), row[12]);
        }
        self.formed = formed;
        Ok(())
    }
}

fn tell(factory: &mut Factory, press: BlockPos, stands: u8) {
    let runs = match stands {
        0 => 1,
        n => LINE_RUNS[usize::from(n) - 1],
    };
    let Some(id) = factory.machines.machine_at(press) else {
        return;
    };
    if factory.plant.machine(id).bulk() != runs {
        factory.plant.machine_mut(id).set_bulk(runs);
    }
}
