//! 芯片：装着图纸的方块。外面看是一个端口，里面每一步推进 [`CHIP_RATE`] 小步。
//!
//! 每步先推进外面的电路，再拿这一步的输入推进芯片，算出的输出下一步生效。
//! 静止的芯片不推进，直到某只输入脚变化。

use crate::piece::{Gate, Piece, Switch};
use crate::sheet::{Pin, Sheet, SheetError, SHEET_CELLS, SHEET_SIDE};
use crate::site::Site;
use mw_save::{Reader, Writer};
use mw_signal::{Cell, Chip, Dir, Part, FACES, MAX_LEVEL};
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

/// 外面走一步，芯片里走多少小步。
pub const CHIP_RATE: u32 = 20;

/// 芯片的内容从哪来。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChipSource {
    /// 两个对角之间（两端都算）的电路。
    Area(Cell, Cell),
    /// 同一维度里另一片芯片。
    Copy(Cell),
}

/// 一格芯片。
#[derive(Clone, Debug)]
struct Placed {
    sheet: Arc<Sheet>,
    front: u8,
    chip: Chip,
}

/// 一个维度的芯片。
#[derive(Clone, Debug, Default)]
pub(crate) struct Chips {
    placed: BTreeMap<Cell, Placed>,
    /// 还在动、下一步要推进的。
    awake: BTreeSet<Cell>,
}

/// 水平方向对应的面序号。
fn face(dir: u8) -> u8 {
    let [x, _, z] = Dir::ALL[usize::from(dir & 3)].from([0; 3]);
    let at = FACES.iter().position(|f| *f == [x, 0, z]);
    at.unwrap_or(0) as u8
}

impl Placed {
    fn new(sheet: Arc<Sheet>, front: u8) -> Self {
        let mut chip = Chip::new(sheet.design.clone());
        for &pin in &sheet.fixed {
            chip.set_input(pin, MAX_LEVEL);
        }
        Self { sheet, front, chip }
    }

    /// 各只脚：所在的面、是不是输出、在图纸里的编号。
    fn pins(&self) -> impl Iterator<Item = (u8, bool, usize)> + '_ {
        let pins = self.sheet.pins.iter().zip(&self.sheet.index);
        pins.map(|(p, &i)| (face(p.side + self.front), p.out, i))
    }

    fn part(&self) -> Part {
        let (mut outs, mut ins) = (0, 0);
        for (face, out, _) in self.pins() {
            *(if out { &mut outs } else { &mut ins }) |= 1 << face;
        }
        Part::Port { outs, ins }
    }
}

impl Chips {
    pub(crate) fn has(&self, cell: Cell) -> bool {
        self.placed.contains_key(&cell)
    }

    pub(crate) fn len(&self) -> usize {
        self.placed.len()
    }

    pub(crate) fn is_quiet(&self) -> bool {
        self.awake.is_empty()
    }

    /// 那一格变成了 `piece`：不再是芯片就丢掉内容。返回它在电路里该是什么件。
    pub(crate) fn seat(&mut self, cell: Cell, piece: Option<Piece>) -> Option<Part> {
        let Some(Piece::Chip { front, .. }) = piece else {
            self.placed.remove(&cell);
            self.awake.remove(&cell);
            return piece.and_then(Piece::part);
        };
        let placed = self.placed.get_mut(&cell)?;
        if placed.front != front {
            // 换了朝向是另放的一片，从头开始。
            *placed = Placed::new(placed.sheet.clone(), front);
            self.awake.insert(cell);
        }
        Some(placed.part())
    }

    pub(crate) fn save(&self, w: &mut Writer) {
        // 内容相同的芯片共用一份 `Arc`，按出现的先后编号。
        let mut ids: HashMap<*const Sheet, u32> = HashMap::new();
        let mut sheets = Vec::new();
        for p in self.placed.values() {
            ids.entry(Arc::as_ptr(&p.sheet)).or_insert_with(|| {
                sheets.push(&p.sheet);
                sheets.len() as u32 - 1
            });
        }
        w.u32(sheets.len() as u32);
        for sheet in sheets {
            w.bytes(sheet.bytes());
        }
        w.u32(self.placed.len() as u32);
        for (&[x, y, z], p) in &self.placed {
            w.pos(BlockPos::new(x, y, z));
            w.u32(ids[&Arc::as_ptr(&p.sheet)]).u8(p.front);
            w.bytes(&p.chip.save());
        }
    }

    pub(crate) fn load(r: &mut Reader<'_>) -> Result<Self, String> {
        let mut sheets = Vec::new();
        for _ in 0..r.u32()? {
            let sheet = Sheet::load(r.bytes()?).map_err(|e| e.to_string())?;
            sheets.push(Arc::new(sheet));
        }
        let mut chips = Self::default();
        for _ in 0..r.u32()? {
            let BlockPos { x, y, z } = r.pos()?;
            let sheet = sheets.get(r.u32()? as usize).ok_or("芯片没有图纸")?.clone();
            let front = r.u8()? & 3;
            let chip = Chip::load(sheet.design.clone(), r.bytes()?)?;
            let cell = [x, y, z];
            let placed = Placed { sheet, front, chip };
            chips.placed.insert(cell, placed);
            // 存档那一刻的输入变化可能还没看过，都推进一次再说。
            chips.awake.insert(cell);
        }
        Ok(chips)
    }
}

impl Site {
    /// 把 `min` 到 `max`（两端都算）框里的电路抄成图纸，给正面朝 `front` 的芯片用。不改动世界。
    ///
    /// 只抄信号线、元件和开着的拉杆，灯、门和机器略过。
    pub fn capture(&mut self, min: Cell, max: Cell, front: u8) -> Result<Vec<u8>, SheetError> {
        let size: [i64; 3] = std::array::from_fn(|k| i64::from(max[k]) - i64::from(min[k]) + 1);
        let fits = size
            .iter()
            .all(|&n| (1..=i64::from(SHEET_SIDE)).contains(&n));
        if !fits || size.iter().product::<i64>() > SHEET_CELLS {
            return Err(SheetError::TooBig);
        }
        self.circuit.settle();
        let inside = |c: Cell| (0..3).all(|k| (min[k]..=max[k]).contains(&c[k]));
        let local = |c: Cell| std::array::from_fn(|k| c[k].wrapping_sub(min[k]) + 1);
        let (mut parts, mut lit, mut pins) = (Vec::new(), Vec::new(), Vec::new());
        for x in min[0]..=max[0] {
            for y in min[1]..=max[1] {
                for z in min[2]..=max[2] {
                    let cell = [x, y, z];
                    let piece = self.shown.get(&cell).map(|s| s.piece);
                    match piece {
                        Some(Piece::Chip { .. }) => return Err(SheetError::Nested(cell)),
                        Some(Piece::Switch(Switch::Lever, true)) => lit.push(local(cell)),
                        _ => {}
                    }
                    let Some(part @ (Part::Wire { .. } | Part::Gate { .. })) =
                        self.circuit.part(cell)
                    else {
                        continue;
                    };
                    parts.push((local(cell), part));
                    let Some(Piece::Gate(Gate::Pin, _, pin)) = piece else {
                        continue;
                    };
                    let ends = [(pin, false), ((pin + 2) & 3, true)]
                        .map(|(dir, out)| (dir, out, Dir::ALL[usize::from(dir)].from(cell)));
                    let mut outside = ends.into_iter().filter(|e| !inside(e.2));
                    if let Some((dir, out, at)) = outside.next() {
                        if outside.next().is_some() {
                            return Err(SheetError::ThinPin(cell));
                        }
                        pins.push(Pin {
                            side: (dir + 4 - (front & 3)) & 3,
                            out,
                            cell: local(at),
                        });
                    }
                }
            }
        }
        Ok(Sheet::new(parts, lit, pins)?.bytes().to_vec())
    }

    /// 芯片里装的图纸，空白芯片和别的方块是 `None`。
    pub fn sheet(&self, cell: Cell) -> Option<Vec<u8>> {
        self.chips
            .placed
            .get(&cell)
            .map(|p| p.sheet.bytes().to_vec())
    }

    /// 按 `from` 装好 `cell` 上的芯片。装不成时什么都不变。
    pub fn fill(&mut self, cell: Cell, from: ChipSource) -> Result<(), SheetError> {
        let sheet = self.draft(cell, from)?;
        self.program(cell, &sheet)
    }

    /// 按 `from` 给 `cell` 上的芯片抄一份图纸，先不装。
    pub fn draft(&mut self, cell: Cell, from: ChipSource) -> Result<Vec<u8>, SheetError> {
        let Some(Piece::Chip { front, .. }) = self.shown.get(&cell).map(|s| s.piece) else {
            return Err(SheetError::NotChip);
        };
        match from {
            ChipSource::Area(a, b) => {
                let min = std::array::from_fn(|k| a[k].min(b[k]));
                let max = std::array::from_fn(|k| a[k].max(b[k]));
                self.capture(min, max, front)
            }
            ChipSource::Copy(other) => self.sheet(other).ok_or(SheetError::NoSource),
        }
    }

    /// 给 `cell` 上的芯片装进图纸，从头开始运行。
    pub fn program(&mut self, cell: Cell, sheet: &[u8]) -> Result<(), SheetError> {
        let Some(Piece::Chip { front, .. }) = self.shown.get(&cell).map(|s| s.piece) else {
            return Err(SheetError::NotChip);
        };
        let old = self
            .chips
            .placed
            .values()
            .find(|p| p.sheet.bytes() == sheet);
        let sheet = match old {
            Some(p) => p.sheet.clone(),
            None => Arc::new(Sheet::load(sheet)?),
        };
        let placed = Placed::new(sheet, front);
        self.circuit.place(cell, None);
        self.circuit.place(cell, Some(placed.part()));
        self.chips.placed.insert(cell, placed);
        self.chips.awake.insert(cell);
        self.enqueue(cell);
        Ok(())
    }

    /// 外面刚走完一步：推进醒着的芯片，输出交给下一步。
    pub(crate) fn run_chips(&mut self) {
        if self.chips.placed.is_empty() {
            return;
        }
        let changed = self.circuit.port_changes().iter().map(|c| c.cell);
        let Chips { placed, awake } = &mut self.chips;
        awake.extend(changed.filter(|c| placed.contains_key(c)));
        awake.retain(|cell| {
            let Some(p) = placed.get_mut(cell) else {
                return false;
            };
            let Placed { sheet, front, chip } = p;
            let pins = || {
                let pins = sheet.pins.iter().zip(&sheet.index);
                pins.map(|(p, &i)| (face(p.side + *front), p.out, i))
            };
            for (face, _, pin) in pins().filter(|p| !p.1) {
                chip.set_input(pin, self.circuit.port_input(*cell, face).unwrap_or(0));
            }
            chip.run(CHIP_RATE);
            for (face, _, pin) in pins().filter(|p| p.1) {
                self.circuit.set_port(*cell, face, chip.output(pin));
            }
            !chip.is_idle()
        });
    }
}
