//! 柱输入的旧稠密格式与压缩格式。固定长度的缓冲在各柱之间复用。
//!
//! 柱头是有符号区块 x、z。根据场地区块坐标能否装入 i8、i16，采用各一、二或八字节
//! 的小端编码。旧载荷按 z、x、y
//! 排列，每格一个调色板编号。压缩载荷先发小端 u16 字典项数，0 表示随后发旧载荷。
//! 非零时先发 256 个字典下标，再按下标发送每项的 u16 小端长度和体素前缀，剩余补空气。

use anyhow::{ensure, Result};
use mw_world::Coord;
use std::collections::HashMap;
use std::io::BufRead;

pub(super) mod write;

pub(super) const HEIGHT: usize = 384;
const PILLARS: usize = 256;
pub(super) const REGION_COLUMNS: Coord = 8;

pub(super) enum ColumnWidth {
    Byte,
    Short,
    World,
}

#[derive(Default)]
pub(super) struct SeenColumns(HashMap<(Coord, Coord), u64>);

impl SeenColumns {
    pub(super) fn insert(&mut self, cx: Coord, cz: Coord) -> Result<bool> {
        let region = (cx.div_euclid(REGION_COLUMNS), cz.div_euclid(REGION_COLUMNS));
        let index = cx.rem_euclid(REGION_COLUMNS) + REGION_COLUMNS * cz.rem_euclid(REGION_COLUMNS);
        let bit = 1_u64 << index;
        if let Some(mask) = self.0.get_mut(&region) {
            let new = *mask & bit == 0;
            *mask |= bit;
            Ok(new)
        } else {
            self.0.try_reserve(1)?;
            self.0.insert(region, bit);
            Ok(true)
        }
    }
}

pub(super) struct Columns {
    width: ColumnWidth,
    packed: bool,
    data: Vec<[u8; HEIGHT]>,
    count: usize,
    ids: [u8; PILLARS],
    top: usize,
}

impl Columns {
    pub(super) fn new(width: ColumnWidth, packed: bool) -> Self {
        Self {
            width,
            packed,
            data: vec![[0; HEIGHT]; PILLARS],
            count: PILLARS,
            ids: std::array::from_fn(|i| i as u8),
            top: HEIGHT,
        }
    }

    pub(super) fn position(&self, input: &mut impl BufRead) -> Result<Option<[Coord; 2]>> {
        if input.fill_buf()?.is_empty() {
            return Ok(None);
        }
        let pos = match self.width {
            ColumnWidth::Byte => {
                let mut header = [0; 2];
                input.read_exact(&mut header)?;
                header.map(|v| Coord::from(v as i8))
            }
            ColumnWidth::Short => {
                let mut header = [0; 4];
                input.read_exact(&mut header)?;
                [
                    Coord::from(i16::from_le_bytes([header[0], header[1]])),
                    Coord::from(i16::from_le_bytes([header[2], header[3]])),
                ]
            }
            ColumnWidth::World => {
                let mut header = [[0; 8]; 2];
                input.read_exact(header.as_flattened_mut())?;
                header.map(Coord::from_le_bytes)
            }
        };
        Ok(Some(pos))
    }

    pub(super) fn read(&mut self, input: &mut impl BufRead, palette_len: usize) -> Result<()> {
        if !self.packed {
            input.read_exact(self.data.as_flattened_mut())?;
            return Ok(());
        }
        let mut field = [0; 2];
        input.read_exact(&mut field)?;
        self.count = usize::from(u16::from_le_bytes(field));
        // 字典压缩不划算时直接读取稠密载荷。
        if self.count == 0 {
            self.count = PILLARS;
            self.ids = std::array::from_fn(|i| i as u8);
            self.top = HEIGHT;
            input.read_exact(self.data.as_flattened_mut())?;
            return Ok(());
        }
        ensure!(self.count <= PILLARS, "体素柱字典条目过多");
        input.read_exact(&mut self.ids)?;
        ensure!(
            self.ids.iter().all(|&i| usize::from(i) < self.count),
            "体素柱字典索引越界"
        );
        self.top = 0;
        for entry in &mut self.data[..self.count] {
            input.read_exact(&mut field)?;
            let len = usize::from(u16::from_le_bytes(field));
            ensure!(len <= HEIGHT, "体素柱高度越界");
            input.read_exact(&mut entry[..len])?;
            ensure!(
                entry[..len].iter().all(|&i| usize::from(i) < palette_len),
                "调色板索引越界"
            );
            entry[len..].fill(0);
            self.top = self.top.max(len);
        }
        Ok(())
    }

    pub(super) fn pillars(&self) -> impl Iterator<Item = &[u8; HEIGHT]> {
        self.ids.iter().map(|&i| &self.data[usize::from(i)])
    }

    pub(super) fn templates(&self) -> (&[u8; PILLARS], &[[u8; HEIGHT]]) {
        (&self.ids, &self.data[..self.count])
    }

    pub(super) fn slot(&self, x: Coord, y: Coord, z: Coord) -> u8 {
        let i = z.rem_euclid(16) as usize * 16 + x.rem_euclid(16) as usize;
        self.data[usize::from(self.ids[i])][y as usize]
    }

    pub(super) fn uniform(&self, start: usize) -> Option<u8> {
        let slot = self.data[0][start];
        let cells = [slot; 16];
        self.data[..self.count]
            .iter()
            .all(|pillar| pillar[start..start + 16] == cells)
            .then_some(slot)
    }

    pub(super) fn sections(&self, update: bool) -> usize {
        if update {
            HEIGHT / 16
        } else {
            self.top.div_ceil(16).max(5)
        }
    }
}
