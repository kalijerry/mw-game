//! 城市配方区域。文件头固定，64 条可独立寻址的柱共享同一文件。

use super::{bad, region_file, HEIGHT, PILLARS};
use crate::{fast_checksum64, SaveError};
use mw_coord::Coord;
use std::fs::File;
use std::io::Read;
use std::path::Path;

const MAGIC: &[u8; 4] = b"MWC1";
const INDEX: usize = 20;
const START: usize = INDEX + 64 * 8;
const LIMIT: usize = START + 64 * (2 + PILLARS * (3 + HEIGHT)) + 8;

pub(super) fn valid_len(len: u64) -> bool {
    (START as u64 + 8..=LIMIT as u64).contains(&len)
}

pub(super) struct Region {
    bytes: Vec<u8>,
}

impl Region {
    pub(super) fn open(dir: &Path, pos: [Coord; 2]) -> Result<Self, SaveError> {
        let name = region_file(pos);
        let file = File::open(dir.join(&name))?;
        let len = file.metadata()?.len();
        if !valid_len(len) {
            return Err(bad(format!("{name} 长度无效")));
        }
        let mut bytes = Vec::with_capacity(len as usize);
        file.take(LIMIT as u64 + 1).read_to_end(&mut bytes)?;
        let Some((head, sum)) = bytes.split_last_chunk() else {
            return Err(bad(format!("{name} 文件过短")));
        };
        if bytes.len() as u64 != len
            || head.get(..4) != Some(MAGIC)
            || head.get(4..12) != Some(&pos[0].to_le_bytes())
            || head.get(12..20) != Some(&pos[1].to_le_bytes())
            || fast_checksum64(head) != u64::from_le_bytes(*sum)
        {
            return Err(bad(format!("{name} 坐标或校验不符")));
        }
        Ok(Self { bytes })
    }

    pub(super) fn column(&self, i: usize) -> Result<Option<&[u8]>, SaveError> {
        let at = INDEX + i * 8;
        let word = |s: &[u8]| u32::from_le_bytes(s.try_into().expect("四字节索引")) as usize;
        let from = word(&self.bytes[at..at + 4]);
        let len = word(&self.bytes[at + 4..at + 8]);
        if from == 0 && len == 0 {
            return Ok(None);
        }
        if from < START || len == 0 || from.saturating_add(len) > self.bytes.len() - 8 {
            return Err(bad("区域柱偏移越界"));
        }
        Ok(Some(&self.bytes[from..from + len]))
    }
}

pub(super) fn encode(pos: [Coord; 2], columns: &[Vec<u8>; 64]) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(MAGIC);
    bytes.extend(pos.into_iter().flat_map(Coord::to_le_bytes));
    bytes.resize(START, 0);
    let mut seen = std::collections::HashMap::new();
    for (i, column) in columns.iter().enumerate().filter(|(_, b)| !b.is_empty()) {
        let from = *seen.entry(column.as_slice()).or_insert_with(|| {
            let from = bytes.len();
            bytes.extend_from_slice(column);
            from
        });
        let at = INDEX + i * 8;
        bytes[at..at + 4].copy_from_slice(&(from as u32).to_le_bytes());
        bytes[at + 4..at + 8].copy_from_slice(&(column.len() as u32).to_le_bytes());
    }
    let sum = fast_checksum64(&bytes);
    bytes.extend_from_slice(&sum.to_le_bytes());
    bytes
}
