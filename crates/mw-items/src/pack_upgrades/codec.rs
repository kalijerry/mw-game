//! 升级清单的字节编码：版本、件数，每件为种类、开关位、名单。

use super::{Upgrade, UpgradeKind, FILTER_MAX};

const VERSION: u8 = 1;
const ENABLED: u8 = 1;
const EXCEPT: u8 = 2;

pub(super) fn encode(list: &[Upgrade]) -> Vec<u8> {
    let mut out = vec![VERSION, list.len() as u8];
    for u in list {
        let code = UpgradeKind::ALL.iter().position(|&k| k == u.kind);
        let flags = if u.enabled { ENABLED } else { 0 } | if u.except { EXCEPT } else { 0 };
        out.extend([code.unwrap_or(0) as u8, flags, u.filter.len() as u8]);
        for key in &u.filter {
            out.push(key.len() as u8);
            out.extend_from_slice(key.as_bytes());
        }
    }
    out
}

fn byte(input: &mut &[u8]) -> Option<u8> {
    let (&first, rest) = input.split_first()?;
    *input = rest;
    Some(first)
}

pub(super) fn decode(mut input: &[u8]) -> Option<Vec<Upgrade>> {
    let input = &mut input;
    if byte(input)? != VERSION {
        return None;
    }
    let count = usize::from(byte(input)?);
    let mut list: Vec<Upgrade> = Vec::new();
    for _ in 0..count {
        let kind = *UpgradeKind::ALL.get(usize::from(byte(input)?))?;
        let flags = byte(input)?;
        let names = usize::from(byte(input)?);
        if names > FILTER_MAX || list.iter().any(|u| u.kind == kind) {
            return None;
        }
        let mut filter = Vec::with_capacity(names);
        for _ in 0..names {
            let len = usize::from(byte(input)?);
            let (head, rest) = (input.len() >= len).then(|| input.split_at(len))?;
            filter.push(std::str::from_utf8(head).ok()?.to_string());
            *input = rest;
        }
        list.push(Upgrade {
            kind,
            enabled: flags & ENABLED != 0,
            except: flags & EXCEPT != 0,
            filter,
        });
    }
    input.is_empty().then_some(list)
}
