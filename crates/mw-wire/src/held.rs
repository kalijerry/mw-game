//! 看得见的其他玩家手里拿着什么。只在变化时（和隔一阵补发时）随在场回执下发。
use crate::{
    codec::{bytes, put, Input},
    WireError,
    WireError::BadRun,
    MAX_VISIBLE_PLAYERS,
};

/// 物品名的长度上限。
const MAX_KEY: usize = 64;

/// 完整名单：玩家号升序、主手和副手物品的注册名，空的那只手写空串。两手都空的人不在里面。
pub type HeldList = Vec<(u64, String, String)>;

/// 至少一只手有东西，名字都不超长。
fn valid(main: &str, off: &str) -> bool {
    !(main.is_empty() && off.is_empty()) && main.len() <= MAX_KEY && off.len() <= MAX_KEY
}

pub(crate) fn write(out: &mut Vec<u8>, held: Option<&HeldList>) -> Result<(), WireError> {
    out.push(u8::from(held.is_some()));
    let Some(list) = held else { return Ok(()) };
    if list.len() > MAX_VISIBLE_PLAYERS {
        return Err(BadRun);
    }
    put(out, list.len() as u64);
    let mut previous = 0;
    for (id, main, off) in list {
        if *id <= previous || !valid(main, off) {
            return Err(BadRun);
        }
        previous = *id;
        put(out, *id);
        bytes(out, main.as_bytes());
        bytes(out, off.as_bytes());
    }
    Ok(())
}

pub(crate) fn read(input: &mut Input<'_>) -> Result<Option<HeldList>, WireError> {
    match input.byte()? {
        0 => return Ok(None),
        1 => {}
        _ => return Err(BadRun),
    }
    let count = input.small()? as usize;
    if count > MAX_VISIBLE_PLAYERS {
        return Err(BadRun);
    }
    let mut list = Vec::with_capacity(count);
    let mut previous = 0;
    for _ in 0..count {
        previous = input.next_rev(previous)?;
        let mut hand = || -> Result<String, WireError> {
            let key = std::str::from_utf8(input.bytes()?).map_err(|_| BadRun)?;
            Ok(key.to_owned())
        };
        let (main, off) = (hand()?, hand()?);
        if !valid(&main, &off) {
            return Err(BadRun);
        }
        list.push((previous, main, off));
    }
    Ok(Some(list))
}
