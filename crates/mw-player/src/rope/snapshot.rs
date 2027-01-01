//! 绳索物理步边界的快照，同一份数据用于存档和权威同步。
//! 宿主按玩家和时刻排序，并另存环境、配置与后续输入；不发送指针或渲染姿态。

use super::{valid_velocity, Body, CellVec, DVec3, Rope, RopeAnchor, MIN_LENGTH};
use mw_world::{in_horizontal_bounds, in_horizontal_bounds_f64, put_pos, take_pos, BlockPos};

const VERSION: u8 = 1;

fn put_point(buf: &mut Vec<u8>, point: DVec3) {
    for component in point.to_array() {
        buf.extend_from_slice(&component.to_le_bytes());
    }
}

fn read<const N: usize>(src: &mut &[u8]) -> Option<[u8; N]> {
    let (head, tail) = src.split_first_chunk::<N>()?;
    *src = tail;
    Some(*head)
}

fn point(src: &mut &[u8]) -> Option<DVec3> {
    let mut xyz = [0.0; 3];
    for n in &mut xyz {
        *n = f64::from_le_bytes(read(src)?);
    }
    let p = DVec3::from(xyz);
    (p.is_finite() && in_horizontal_bounds_f64(p.x, p.z)).then_some(p)
}

impl Body {
    /// 导出绳索、外层位置速度及碰撞需要的身体状态。解绳帧也保留速度。
    pub fn rope_snapshot(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(96);
        out.push(VERSION);
        put_point(&mut out, self.pos);
        for component in self.vel.to_array() {
            out.extend_from_slice(&component.to_le_bytes());
        }
        out.extend_from_slice(&self.apex_y.to_le_bytes());
        out.extend_from_slice(&self.eye_height.to_le_bytes());
        out.push(
            u8::from(self.on_ground)
                | u8::from(self.in_liquid) << 1
                | u8::from(self.crouching) << 2
                | u8::from(self.prone) << 3
                | u8::from(self.crawl) << 4
                | u8::from(self.jump_down) << 5,
        );
        if let Some(rope) = self.rope {
            match rope.anchor {
                RopeAnchor::Cell(p) => {
                    out.push(1);
                    put_pos(&mut out, BlockPos::new(p.x, p.y, p.z));
                }
                RopeAnchor::Space { key, local } => {
                    out.push(2);
                    out.extend_from_slice(&key.to_le_bytes());
                    put_point(&mut out, local);
                }
            }
            out.extend_from_slice(&rope.tick.to_le_bytes());
            out.extend_from_slice(&rope.length.to_le_bytes());
            out.push(u8::from(rope.taut));
        } else {
            out.push(0);
        }
        out
    }

    /// 接收宿主确认的绳索物理快照。格式或数值错误时返回 `false`，不改身体。
    /// 下一物理步从世界重新核对锚点，已拆除则解绳。
    pub fn restore_rope(&mut self, bytes: &[u8]) -> bool {
        let mut restored = self.clone();
        if restored.read_rope(bytes).is_none() {
            return false;
        }
        *self = restored;
        true
    }

    fn read_rope(&mut self, mut src: &[u8]) -> Option<()> {
        if read(&mut src)? != [VERSION] {
            return None;
        }
        self.pos = point(&mut src)?;
        for i in 0..3 {
            self.vel[i] = f32::from_le_bytes(read(&mut src)?);
        }
        self.apex_y = f64::from_le_bytes(read(&mut src)?);
        self.eye_height = f32::from_le_bytes(read(&mut src)?);
        let [flags] = read(&mut src)?;
        if !valid_velocity(self.vel)
            || !self.apex_y.is_finite()
            || !self.eye_height.is_finite()
            || flags > 63
            || flags & 12 == 12
        {
            return None;
        }
        self.on_ground = flags & 1 != 0;
        self.in_liquid = flags & 2 != 0;
        self.crouching = flags & 4 != 0;
        self.prone = flags & 8 != 0;
        self.crawl = flags & 16 != 0;
        self.jump_down = flags & 32 != 0;
        let anchor = match read(&mut src)? {
            [0] => None,
            [1] => {
                let p = take_pos(&mut src).ok()?;
                if !in_horizontal_bounds(p.x, p.z) {
                    return None;
                }
                Some(RopeAnchor::Cell(CellVec::new(p.x, p.y, p.z)))
            }
            [2] => Some(RopeAnchor::Space {
                key: u32::from_le_bytes(read(&mut src)?),
                local: point(&mut src)?,
            }),
            _ => return None,
        };
        self.rope = if let Some(anchor) = anchor {
            let tick = u64::from_le_bytes(read(&mut src)?);
            let length = f64::from_le_bytes(read(&mut src)?);
            let [taut] = read(&mut src)?;
            if !length.is_finite() || length < MIN_LENGTH || taut > 1 {
                return None;
            }
            Some(Rope {
                anchor,
                tick,
                length,
                taut: taut != 0,
            })
        } else {
            None
        };
        self.reset_rope_motion();
        src.is_empty().then_some(())
    }
}
