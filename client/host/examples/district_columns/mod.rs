//! 柱输入的旧稠密格式与压缩格式。固定长度的缓冲在各柱之间复用。
//!
//! 柱头是有符号区块 x、z，窄场地各一字节，宽场地各两字节（小端）。旧载荷按 z、x、y
//! 排列，每格一个调色板编号。压缩载荷先发小端 u16 字典项数，0 表示随后发旧载荷。
//! 非零时先发 256 个字典下标，再按下标发送每项的 u16 小端长度和体素前缀，剩余补空气。

use anyhow::{ensure, Result};
use mw_world::Coord;
use std::io::BufRead;

pub(super) const HEIGHT: usize = 384;
const PILLARS: usize = 256;

pub(super) struct Columns {
    wide: bool,
    packed: bool,
    data: Vec<[u8; HEIGHT]>,
    count: usize,
    ids: [u8; PILLARS],
    top: usize,
}

impl Columns {
    pub(super) fn new(wide: bool, packed: bool) -> Self {
        Self {
            wide,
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
        let pos = if self.wide {
            let mut header = [0; 4];
            input.read_exact(&mut header)?;
            [
                Coord::from(i16::from_le_bytes([header[0], header[1]])),
                Coord::from(i16::from_le_bytes([header[2], header[3]])),
            ]
        } else {
            let mut header = [0; 2];
            input.read_exact(&mut header)?;
            header.map(|v| Coord::from(v as i8))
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
