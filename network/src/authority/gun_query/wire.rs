//! MWU2 小端快照。数量先校验再读取，拒绝非有限位置与速度，多余字节不接受。

use mw_gun_deck::{GunFrame, GunState, Shot, Strike};
use mw_save::{Reader, Writer};

const TURRETS: usize = 1024;
const SHELLS: usize = 512;
const EVENTS: usize = 512;
/// 一座炮最多 56 字节（每轴坐标最多十字节），每发 57 字节，每个落点 45 字节。
pub(super) const MAX_BYTES: usize = 279 + 56 * TURRETS + 57 * SHELLS + 45 * EVENTS;

pub(super) fn encode(frame: &GunFrame) -> Vec<u8> {
    let mut w = Writer::new();
    w.str(&frame.dim).u64(frame.step);
    w.u32(frame.turrets.len().min(TURRETS) as u32);
    for t in frame.turrets.iter().take(TURRETS) {
        w.u32(t.space)
            .coords(t.ring)
            .i32(t.yaw)
            .i32(t.pitch)
            .u8(t.breech)
            .u32(t.left)
            .u8(u8::from(t.heavy))
            .i32(t.facing)
            .u32(t.barrel);
    }
    w.u32(frame.shells.len().min(SHELLS) as u32);
    for s in frame.shells.iter().take(SHELLS) {
        w.u64(s.id);
        put_vec(&mut w, s.at);
        put_vec(&mut w, s.velocity);
        w.u8(u8::from(s.heavy));
    }
    let recent = &frame.events[frame.events.len().saturating_sub(EVENTS)..];
    w.u32(recent.len() as u32);
    for e in recent {
        w.u64(e.id).u64(e.step);
        put_vec(&mut w, e.at);
        w.u8(e.kind).u32(e.space);
    }
    w.finish()
}

fn put_vec(w: &mut Writer, xyz: [f64; 3]) {
    for v in xyz {
        w.u64(v.to_bits());
    }
}

pub(super) fn decode(bytes: &[u8]) -> Result<GunFrame, String> {
    if bytes.len() > MAX_BYTES {
        return Err("舰炮快照过长".into());
    }
    let mut r = Reader::new(bytes);
    let dim = r.str()?;
    if dim.len() > 255 {
        return Err("维度过长".into());
    }
    let mut frame = GunFrame {
        dim: dim.to_owned(),
        step: r.u64()?,
        ..GunFrame::default()
    };
    for _ in 0..count(&mut r, TURRETS)? {
        let t = GunState {
            space: r.u32()?,
            ring: r.coords()?,
            yaw: r.i32()?,
            pitch: r.i32()?,
            breech: r.u8()?,
            left: r.u32()?,
            heavy: flag(&mut r)?,
            facing: r.i32()?,
            barrel: r.u32()?,
        };
        if t.breech > 2
            || (t.breech == 0 && t.left != 0)
            || !matches!(t.facing, 0 | 90_000 | 180_000 | 270_000)
            || t.yaw.unsigned_abs() > 180_000
            || t.pitch.unsigned_abs() > 90_000
        {
            return Err("炮塔状态无效".into());
        }
        frame.turrets.push(t);
    }
    for _ in 0..count(&mut r, SHELLS)? {
        frame.shells.push(Shot {
            id: r.u64()?,
            at: read_vec(&mut r)?,
            velocity: read_vec(&mut r)?,
            heavy: flag(&mut r)?,
        });
    }
    for _ in 0..count(&mut r, EVENTS)? {
        let e = Strike {
            id: r.u64()?,
            step: r.u64()?,
            at: read_vec(&mut r)?,
            kind: r.u8()?,
            space: r.u32()?,
        };
        if e.kind > 2 || e.step > frame.step {
            return Err("炮弹落点无效".into());
        }
        frame.events.push(e);
    }
    if !r.is_empty() {
        return Err("舰炮快照结尾有多余数据".into());
    }
    Ok(frame)
}

fn count(r: &mut Reader<'_>, max: usize) -> Result<usize, String> {
    let n = r.u32()? as usize;
    if n > max {
        return Err("舰炮快照条目过多".into());
    }
    Ok(n)
}

fn flag(r: &mut Reader<'_>) -> Result<bool, String> {
    match r.u8()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err("舰炮标志无效".into()),
    }
}

fn read_vec(r: &mut Reader<'_>) -> Result<[f64; 3], String> {
    let xyz = [r.u64()?, r.u64()?, r.u64()?].map(f64::from_bits);
    if !xyz.into_iter().all(f64::is_finite) {
        return Err("位置或速度无效".into());
    }
    Ok(xyz)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_coord::Coord;

    #[test]
    fn full_frame_preserves_both_splash_and_hit_and_rejects_damage() {
        let mut frame = GunFrame {
            dim: "base:main".to_owned(),
            step: 333,
            turrets: vec![GunState {
                space: 77,
                ring: [Coord::MIN, -9, Coord::MAX],
                yaw: -555,
                pitch: 1000,
                left: 114,
                heavy: true,
                facing: 180_000,
                barrel: 6,
                breech: 1,
            }],
            shells: vec![Shot {
                id: 6,
                at: [-35000001.17, 6.2, -1.9],
                velocity: [-38.8, 3.4, 5.5],
                heavy: true,
            }],
            events: vec![
                Strike {
                    id: 5,
                    step: 330,
                    at: [1., 2., 3.],
                    kind: 0,
                    space: 0,
                },
                Strike {
                    id: 5,
                    step: 331,
                    at: [1., 1.9, 4.],
                    kind: 2,
                    space: 3,
                },
            ],
        };
        let mut bytes = encode(&frame);
        assert_eq!(decode(&bytes).unwrap(), frame);
        for end in 0..bytes.len() {
            assert!(decode(&bytes[..end]).is_err());
        }
        bytes.push(0);
        assert!(decode(&bytes).is_err());
        frame.shells[0].velocity[2] = f64::NAN;
        assert!(decode(&encode(&frame)).is_err());
        let huge = Writer::new().str("base:main").u64(1).u32(u32::MAX).finish();
        assert!(decode(&huge).is_err());
    }
}
