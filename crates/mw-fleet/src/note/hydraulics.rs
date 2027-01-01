//! 液压扩展 v1。按位保存非零浮点字段，包括负零。深度的缺省值与零分开。
//! 活动舱口为载具局部格，三个轴各有 1537 种取值，一个格子正好装入四字节。
use super::state::read_finite_f32;
use mw_save::Reader;
use mw_vehicle::{BallastControl, BallastStatus, Cell3, HydraulicMemory, ROOMIEST};

const TAG: &[u8] = b"mw:hydraulics\0";
const VERSION: u8 = 1;
const LIMIT: u32 = 768;
const RADIX: u32 = LIMIT * 2 + 1;
const CELLS: u32 = RADIX * RADIX * RADIX;
const _: () = assert!(4 * mw_vehicle::LONGEST as u32 <= LIMIT);

fn pack(cell: Cell3) -> u32 {
    cell.into_iter().fold(0, |base, v| {
        base * RADIX + (i64::from(v) + i64::from(LIMIT)) as u32
    })
}

fn unpack(mut code: u32) -> Result<Cell3, String> {
    if code >= CELLS {
        return Err("载具液压舱口位置超界".into());
    }
    let mut cell: Cell3 = [0; 3];
    for axis in cell.iter_mut().rev() {
        *axis = (i64::from(code % RADIX) - i64::from(LIMIT)) as _;
        code /= RADIX;
    }
    Ok(cell)
}

pub(super) fn append(ext: &mut Vec<u8>, h: &HydraulicMemory) {
    let s = h.status();
    let (mode, arg) = match h.control() {
        BallastControl::Off => (0, None),
        BallastControl::Pilot => (1, None),
        BallastControl::Flow(q) => (2, Some(q)),
        BallastControl::Depth(z) => (3, Some(z)),
    };
    let values = [
        s.capacity,
        s.mass,
        s.volume,
        h.available(),
        h.displacement(),
        s.requested_power,
        s.used_power,
        s.flow,
    ];
    let mut flags: u16 = mode;
    for (i, v) in values.iter().enumerate() {
        flags |= u16::from(v.to_bits() != 0) << (i + 2);
    }
    flags |= u16::from(s.target_depth.is_some()) << 10;
    flags |= u16::from(s.depth.is_some()) << 11;
    let open = h.open_hatches();
    let fields = (flags >> 2).count_ones() as usize + usize::from(arg.is_some());
    let len = 7 + 4 * (fields + open.len());
    ext.reserve(TAG.len() + 4 + len);
    ext.extend_from_slice(TAG);
    ext.extend_from_slice(&(len as u32).to_le_bytes());
    ext.push(VERSION);
    ext.extend_from_slice(&flags.to_le_bytes());
    for v in arg
        .into_iter()
        .chain(values.into_iter().filter(|v| v.to_bits() != 0))
        .chain(s.target_depth)
        .chain(s.depth)
    {
        ext.extend_from_slice(&v.to_le_bytes());
    }
    ext.extend_from_slice(&(open.len() as u32).to_le_bytes());
    for &cell in open {
        ext.extend_from_slice(&pack(cell).to_le_bytes());
    }
}

fn span(ext: &[u8]) -> Result<Option<std::ops::Range<usize>>, String> {
    let Some(pos) = super::extensions::position(ext, TAG) else {
        return Ok(None);
    };
    let head = pos + TAG.len();
    let body = Reader::new(&ext[head..]).bytes()?;
    let end = head + 4 + body.len();
    if super::extensions::position(&ext[end..], TAG).is_some() {
        return Err("载具液压扩展重复".into());
    }
    Ok(Some(pos..end))
}

/// 写档只移除旧块，不反序列化上一帧的舱口和遥测。
pub(super) fn previous(ext: &[u8]) -> Vec<u8> {
    let Ok(Some(range)) = span(ext) else {
        return ext.to_vec();
    };
    let mut kept = Vec::with_capacity(ext.len());
    kept.extend_from_slice(&ext[..range.start]);
    kept.extend_from_slice(&ext[range.end..]);
    kept
}

pub(super) fn read(ext: &[u8]) -> Result<Option<Box<HydraulicMemory>>, String> {
    let Some(range) = span(ext)? else {
        return Ok(None);
    };
    let body = &ext[range.start + TAG.len() + 4..range.end];
    let mut r = Reader::new(body);
    if r.u8()? != VERSION {
        return Err("未知载具液压存档版本".into());
    }
    let flags = r.u16()?;
    if flags >> 12 != 0 {
        return Err("未知载具液压标记".into());
    }
    let control = match flags & 3 {
        0 => BallastControl::Off,
        1 => BallastControl::Pilot,
        2 => BallastControl::Flow(read_finite_f32(&mut r, "泵流量")?),
        _ => BallastControl::Depth(read_finite_f32(&mut r, "定深")?),
    };
    let mut field = |i: u32| {
        (flags & (1 << i) != 0)
            .then(|| read_finite_f32(&mut r, "液压读数"))
            .transpose()
    };
    let mut values = [0.0; 8];
    for (i, v) in values.iter_mut().enumerate() {
        *v = field(2 + i as u32)?.unwrap_or_default();
    }
    let [capacity, mass, volume, available, displacement, requested_power, used_power, flow] =
        values;
    let status = BallastStatus {
        capacity,
        mass,
        volume,
        requested_power,
        used_power,
        flow,
        target_depth: field(10)?,
        depth: field(11)?,
    };
    let n = r.u32()? as usize;
    let fields = (flags >> 2).count_ones() as usize + usize::from(flags & 2 != 0);
    if n > ROOMIEST as usize || body.len() != 7 + 4 * (fields + n) {
        return Err("载具液压舱口数量与长度不符".into());
    }
    let mut open = Vec::with_capacity(n);
    let mut prev = None;
    for _ in 0..n {
        let code = r.u32()?;
        if prev.is_some_and(|p| code <= p) {
            return Err("载具液压舱口未严格升序".into());
        }
        open.push(unpack(code)?);
        prev = Some(code);
    }
    let h = HydraulicMemory::try_new(control, available, status, displacement, open)?;
    Ok(Some(Box::new(h)))
}
