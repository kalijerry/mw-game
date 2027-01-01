//! 结构刚体快照。只保存原格、断边依据与连续状态，质量和碰撞边界按同一物性表重建。
use super::{CollapseBody, Motion, Stop, LOOSE_CELLS, SPEED_LIMIT};
use crate::Catalog;
use mw_save::{Reader, Writer};
use mw_world::BlockId;

const VERSION: u8 = 1;

impl CollapseBody {
    /// 保存刚体状态，终止位也随档保留。宿主另存对应物性表与权威时刻。
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u8(VERSION).u8(u8::from(self.hinge.is_some()));
        if let Some(h) = &self.hinge {
            w.pos(h.pivot);
        }
        let m = self.motion;
        w.u8(u8::from(m.finished));
        for v in [m.tilt, m.spin, m.fallen, m.speed] {
            w.u64(v.to_bits());
        }
        w.u32(self.cells.len() as u32);
        for &(p, block) in &self.cells {
            w.pos(p).u32(block.0);
        }
        w.finish()
    }

    /// 从原世界格重建碰撞边界和质量分布，不推进物理步。
    ///
    /// # Errors
    /// 版本或长度不匹配、状态非法、超出单簇限制或目录无法解析时拒绝。
    pub fn decode(bytes: &[u8], catalog: &Catalog) -> Result<Self, Stop> {
        read(&mut Reader::new(bytes), catalog).map_err(|_| Stop::OutOfRange)
    }
}

fn flag(r: &mut Reader<'_>) -> Result<bool, String> {
    match r.u8()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err("状态标记无效".into()),
    }
}

fn read(r: &mut Reader<'_>, catalog: &Catalog) -> Result<CollapseBody, String> {
    if r.u8()? != VERSION {
        return Err("结构刚体版本无效".into());
    }
    let pivot = flag(r)?.then(|| r.pos()).transpose()?;
    let motion = Motion {
        finished: flag(r)?,
        tilt: f64::from_bits(r.u64()?),
        spin: f64::from_bits(r.u64()?),
        fallen: f64::from_bits(r.u64()?),
        speed: f64::from_bits(r.u64()?),
    };
    let count = r.u32()? as usize;
    if !(1..=LOOSE_CELLS).contains(&count) {
        return Err("结构刚体格数无效".into());
    }
    let mut cells = Vec::with_capacity(count);
    for _ in 0..count {
        cells.push((r.pos()?, BlockId(r.u32()?)));
    }
    if !r.is_empty() {
        return Err("结构刚体数据有多余字节".into());
    }
    let mut body = CollapseBody::new(&cells, catalog, pivot).map_err(|e| e.to_string())?;
    let rotating = pivot.is_some() && motion.tilt < 1.0;
    let max_spin = body.hinge.as_ref().map_or(0.0, |h| SPEED_LIMIT / h.radius);
    if !(0.0..=1.0).contains(&motion.tilt)
        || !(0.0..=max_spin).contains(&motion.spin)
        || !(0.0..=SPEED_LIMIT).contains(&motion.speed)
        || !(0.0..(1_u64 << 52) as f64).contains(&motion.fallen)
        || (pivot.is_none() && motion.tilt != 0.0)
        || (rotating && (motion.speed != 0.0 || motion.fallen != 0.0))
        || (!rotating && motion.spin != 0.0)
        || (motion.finished && (motion.speed != 0.0 || motion.spin != 0.0))
    {
        return Err("结构刚体运动状态无效".into());
    }
    body.motion = motion;
    Ok(body)
}
