//! 矿脉叠加筛选条件 [`OverlayFilter`] 的紧凑二进制编解码与校验。

use crate::vein_map_codec::{
    kind_from_u8, kind_to_u8, read_header, validate_text, write_header, MAX_SPECIES_NAME_LEN,
};
use crate::{OverlayFilter, VeinStatus};
use mw_save::{Reader, Writer};
use std::collections::BTreeSet;

const FILTER_MAGIC: [u8; 4] = *b"MVFL";
const KIND_MASK_ALL: u8 = 0b0000_0111;
const STATUS_MASK_ALL: u8 = 0b0000_0111;

/// 筛选条件允许的最大矿种数量。
pub const MAX_FILTER_SPECIES: usize = 32;
/// 筛选关键词允许的最大字节长度。
pub const MAX_QUERY_LEN: usize = 64;

/// 校验叠加筛选条件的集合规模与文本合法性。
pub fn validate_overlay_filter(filter: &OverlayFilter) -> Result<(), String> {
    if let Some(species) = &filter.species {
        if species.len() > MAX_FILTER_SPECIES {
            return Err("筛选矿种数量超过上限".into());
        }
        for name in species {
            validate_text(name, MAX_SPECIES_NAME_LEN, false, "筛选矿种")?;
        }
    }
    if let Some(q) = &filter.query {
        validate_text(q, MAX_QUERY_LEN, true, "筛选关键词")?;
    }
    Ok(())
}

/// 将 [`OverlayFilter`] 编码为紧凑小端字节串。
pub fn encode_overlay_filter(filter: &OverlayFilter) -> Result<Vec<u8>, String> {
    validate_overlay_filter(filter)?;
    let mut w = Writer::new();
    write_header(&mut w, FILTER_MAGIC);
    let mut flags: u8 = 0;
    if filter.species.is_some() {
        flags |= 0b0001;
    }
    if filter.query.is_some() {
        flags |= 0b0010;
    }
    if filter.statuses.is_some() {
        flags |= 0b0100;
    }
    if filter.kinds.is_some() {
        flags |= 0b1000;
    }
    w.u8(flags);
    if let Some(species) = &filter.species {
        w.u8(species.len() as u8);
        for name in species {
            w.str(name);
        }
    }
    if let Some(q) = &filter.query {
        w.str(q);
    }
    if let Some(statuses) = &filter.statuses {
        let mut mask = 0u8;
        for s in statuses {
            mask |= 1u8 << s.as_u8();
        }
        w.u8(mask);
    }
    if let Some(kinds) = &filter.kinds {
        let mut mask = 0u8;
        for k in kinds {
            mask |= 1u8 << kind_to_u8(*k);
        }
        w.u8(mask);
    }
    Ok(w.finish())
}

/// 解码并校验 [`OverlayFilter`]；拒绝未知标志位、未排序/重复矿种与多余字节。
pub fn decode_overlay_filter(bytes: &[u8]) -> Result<OverlayFilter, String> {
    let mut r = Reader::new(bytes);
    read_header(&mut r, FILTER_MAGIC)?;
    let flags = r.u8()?;
    if flags & !0b0000_1111 != 0 {
        return Err("筛选标志位无效".into());
    }
    let species = if flags & 0b0001 != 0 {
        let count = r.u8()? as usize;
        if count > MAX_FILTER_SPECIES {
            return Err("筛选矿种数量超过上限".into());
        }
        let mut set = BTreeSet::new();
        let mut prev: Option<String> = None;
        for _ in 0..count {
            let name = r.str()?.to_owned();
            if prev.as_deref().is_some_and(|p| p >= name.as_str()) {
                return Err("筛选矿种列表重复或未升序排列".into());
            }
            prev = Some(name.clone());
            set.insert(name);
        }
        Some(set)
    } else {
        None
    };
    let query = if flags & 0b0010 != 0 {
        Some(r.str()?.to_owned())
    } else {
        None
    };
    let statuses = if flags & 0b0100 != 0 {
        let mask = r.u8()?;
        if mask & !STATUS_MASK_ALL != 0 {
            return Err("状态筛选位无效".into());
        }
        let mut set = BTreeSet::new();
        for bit in 0..3u8 {
            if mask & (1u8 << bit) != 0 {
                if let Some(status) = VeinStatus::from_u8(bit) {
                    set.insert(status);
                }
            }
        }
        Some(set)
    } else {
        None
    };
    let kinds = if flags & 0b1000 != 0 {
        let mask = r.u8()?;
        if mask & !KIND_MASK_ALL != 0 {
            return Err("类型筛选位无效".into());
        }
        let mut set = BTreeSet::new();
        for bit in 0..3u8 {
            if mask & (1u8 << bit) != 0 {
                set.insert(kind_from_u8(bit)?);
            }
        }
        Some(set)
    } else {
        None
    };
    if !r.is_empty() {
        return Err("筛选条件存在多余字节".into());
    }
    let filter = OverlayFilter {
        species,
        query,
        statuses,
        kinds,
    };
    validate_overlay_filter(&filter)?;
    Ok(filter)
}
