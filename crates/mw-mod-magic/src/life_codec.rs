//! 生质祭坛核心的二进制存档。

use crate::life_core::LifeCore;
use crate::life_parts::Parts;
use mw_runtime::sites::world_link::Outbox;
use std::collections::BTreeMap;

const VERSION: u8 = 2;
const BAD: &str = "祭坛核心存档无效";

fn put_item(out: &mut Vec<u8>, item: &str, n: u32) {
    out.push(item.len() as u8);
    out.extend(item.as_bytes());
    out.extend(n.to_le_bytes());
}

pub(crate) fn encode(core: &LifeCore) -> Vec<u8> {
    let p = core.parts();
    let mut out = vec![VERSION, p.tier, p.runes.0, p.runes.1];
    let s = p.setup;
    out.extend([
        s.orb,
        s.efficiency,
        s.flow,
        u8::from(s.sealed),
        s.devices,
        s.torches,
        s.chest,
        u8::from(s.irrigating),
    ]);
    out.extend(p.stored_milli.to_le_bytes());
    out.extend(p.wait_ms.to_le_bytes());
    match p.job {
        Some((recipe, milli, need)) => {
            out.extend([1, recipe]);
            out.extend(milli.to_le_bytes());
            out.extend(need.to_le_bytes());
        }
        None => out.push(0),
    }
    out.push(u8::from(p.input.is_some()));
    if let Some((item, n)) = &p.input {
        put_item(&mut out, item, *n);
    }
    out.push(p.out.len() as u8);
    for (item, n) in &p.out {
        put_item(&mut out, item, *n);
    }
    p.outbox.encode_into(&mut out);
    out
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let (head, rest) = self.0.split_first_chunk::<N>().ok_or(BAD)?;
        self.0 = rest;
        Ok(*head)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take::<1>()?[0])
    }
    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take()?))
    }
    fn item(&mut self) -> Result<(String, u32), String> {
        let len = usize::from(self.u8()?);
        if self.0.len() < len {
            return Err(BAD.into());
        }
        let (name, rest) = self.0.split_at(len);
        self.0 = rest;
        let name = std::str::from_utf8(name).map_err(|_| BAD)?.to_owned();
        Ok((name, u32::from_le_bytes(self.take()?)))
    }
}

pub(crate) fn decode(bytes: &[u8]) -> Result<LifeCore, String> {
    let mut r = Reader(bytes);
    let version = r.u8()?;
    if !matches!(version, 1 | VERSION) {
        return Err(BAD.into());
    }
    let tier = r.u8()?;
    let runes = (r.u8()?, r.u8()?);
    let setup = if version == 1 {
        Default::default()
    } else {
        crate::life_area::Setup {
            orb: r.u8()?,
            efficiency: r.u8()?,
            flow: r.u8()?,
            sealed: match r.u8()? {
                0 => false,
                1 => true,
                _ => return Err(BAD.into()),
            },
            devices: r.u8()?,
            torches: r.u8()?,
            chest: r.u8()?,
            irrigating: match r.u8()? {
                0 => false,
                1 => true,
                _ => return Err(BAD.into()),
            },
        }
    };
    let stored_milli = r.u64()?;
    let wait_ms = r.u64()?;
    let job = match r.u8()? {
        0 => None,
        1 => Some((
            r.u8()?,
            r.u64()?,
            if version == 1 {
                0
            } else {
                u32::from_le_bytes(r.take()?)
            },
        )),
        _ => return Err(BAD.into()),
    };
    let input = match r.u8()? {
        0 => None,
        1 => Some(r.item()?),
        _ => return Err(BAD.into()),
    };
    let mut out = BTreeMap::new();
    for _ in 0..r.u8()? {
        let (item, n) = r.item()?;
        out.insert(item, n);
    }
    let outbox = Outbox::decode_from(&mut r.0)?;
    if !r.0.is_empty() {
        return Err(BAD.into());
    }
    LifeCore::from_parts(Parts {
        tier,
        setup,
        runes,
        stored_milli,
        wait_ms,
        job,
        input,
        out,
        outbox,
    })
}
