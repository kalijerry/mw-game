//! 每列共享垂直模板。每项选择游程或原始前缀，高度不足的部分补空气。

use super::{bad, HEIGHT, PILLARS};
use crate::SaveError;

const RUN_FLAG: u16 = 1 << 15;

pub(super) fn encode(ids: &[u8; PILLARS], templates: &[[u8; HEIGHT]]) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&(templates.len() as u16).to_le_bytes());
    bytes.extend_from_slice(ids);
    let mut runs = Vec::new();
    for values in templates {
        let end = values.iter().rposition(|&v| v != 0).map_or(0, |v| v + 1);
        let prefix = &values[..end];
        runs.clear();
        for run in prefix.chunk_by(|a, b| a == b) {
            runs.extend_from_slice(&(run.len() as u16).to_le_bytes());
            runs.push(run[0]);
        }
        if runs.len() < prefix.len() {
            bytes.extend_from_slice(&(RUN_FLAG | runs.len() as u16).to_le_bytes());
            bytes.extend_from_slice(&runs);
        } else {
            bytes.extend_from_slice(&(end as u16).to_le_bytes());
            bytes.extend_from_slice(prefix);
        }
    }
    bytes
}

pub(super) fn section(
    mut bytes: &[u8],
    y: usize,
    palette: usize,
) -> Result<([u8; PILLARS], [[u8; 16]; PILLARS]), SaveError> {
    let word = |bytes: &mut &[u8]| -> Result<u16, SaveError> {
        let (head, rest) = bytes.split_first_chunk().ok_or_else(|| bad("模板过短"))?;
        *bytes = rest;
        Ok(u16::from_le_bytes(*head))
    };
    let count = usize::from(word(&mut bytes)?);
    let (ids, tail) = bytes
        .split_first_chunk()
        .ok_or_else(|| bad("模板索引过短"))?;
    if !(1..=PILLARS).contains(&count) || ids.iter().any(|&id| usize::from(id) >= count) {
        return Err(bad("模板索引越界"));
    }
    bytes = tail;
    let mut layers = [[0; 16]; PILLARS];
    for layer in &mut layers[..count] {
        let word = word(&mut bytes)?;
        let len = usize::from(word & !RUN_FLAG);
        let payload = bytes.get(..len).ok_or_else(|| bad("模板过短"))?;
        bytes = &bytes[len..];
        if word & RUN_FLAG != 0 {
            let mut at = 0;
            if payload.len() % 3 != 0 || len > HEIGHT {
                return Err(bad("模板游程长度无效"));
            }
            for run in payload.chunks_exact(3) {
                let len = usize::from(u16::from_le_bytes([run[0], run[1]]));
                let next = at + len;
                if len == 0 || next > HEIGHT || usize::from(run[2]) >= palette {
                    return Err(bad("模板游程越界"));
                }
                let lo = at.max(y);
                let hi = next.min(y + 16);
                if lo < hi {
                    layer[lo - y..hi - y].fill(run[2]);
                }
                at = next;
            }
        } else {
            if len > HEIGHT || payload.iter().any(|&slot| usize::from(slot) >= palette) {
                return Err(bad("模板材质或高度越界"));
            }
            let tail = &payload[y.min(len)..(y + 16).min(len)];
            layer[..tail.len()].copy_from_slice(tail);
        }
    }
    if !bytes.is_empty() {
        return Err(bad("模板有多余字节"));
    }
    Ok((*ids, layers))
}
