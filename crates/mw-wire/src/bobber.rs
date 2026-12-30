//! 钓鱼浮漂实体载荷：位置放在实体 64 位毫米坐标里，载荷带所属玩家、阶段、速度、咬钩时刻、
//! 水花轨迹种子与开放水域标记。飞行阶段随物理步同步位置与速度，落水后仅状态迁移时重编区块。

/// 公开场景中代表钓鱼浮漂的实体类型编号（1 为掉落物，2 为大型设备景象）。
pub const BOBBER_ENTITY_KIND: u16 = 3;

const PAYLOAD_LEN: usize = 1 + 8 + 12 + 8 + 8 + 1;

/// 浮漂在线上的阶段编码。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum BobberWireState {
    /// 抛物线飞行中。
    Flying = 0,
    /// 水面漂浮等待。
    Floating = 1,
    /// 咬钩前水花轨迹向浮漂汇聚。
    Trail = 2,
    /// 正在咬钩，浮漂猛沉。
    Biting = 3,
}

impl BobberWireState {
    /// 从线上字节值解析浮漂阶段；未知取值返回 `None`。
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Flying),
            1 => Some(Self::Floating),
            2 => Some(Self::Trail),
            3 => Some(Self::Biting),
            _ => None,
        }
    }
}

/// 一根已抛出的浮漂的定长复制载荷。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BobberPayload {
    /// 抛出该浮漂的玩家编号。
    pub owner: u64,
    /// 当前浮漂阶段。
    pub state: BobberWireState,
    /// 线速度，单位毫米/秒（`[x, y, z]`）。
    pub vel_mm_s: [i32; 3],
    /// 预计咬钩时刻（游戏毫秒）。
    pub bite_at_ms: u64,
    /// 水花轨迹随机种子。
    pub trail_seed: u64,
    /// 是否处于开放水域。
    pub open_water: bool,
}

/// 编码浮漂载荷（固定 38 字节）。
pub fn encode_bobber(b: &BobberPayload) -> Vec<u8> {
    let mut out = Vec::with_capacity(PAYLOAD_LEN);
    out.push(b.state as u8);
    out.extend_from_slice(&b.owner.to_le_bytes());
    for v in b.vel_mm_s {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&b.bite_at_ms.to_le_bytes());
    out.extend_from_slice(&b.trail_seed.to_le_bytes());
    out.push(u8::from(b.open_water));
    out
}

/// 解码浮漂载荷；长度、状态或标志异常时返回 `None`。
pub fn decode_bobber(data: &[u8]) -> Option<BobberPayload> {
    if data.len() != PAYLOAD_LEN {
        return None;
    }
    let state = BobberWireState::from_u8(data[0])?;
    let owner = u64::from_le_bytes(data[1..9].try_into().ok()?);
    let vel_mm_s = [
        i32::from_le_bytes(data[9..13].try_into().ok()?),
        i32::from_le_bytes(data[13..17].try_into().ok()?),
        i32::from_le_bytes(data[17..21].try_into().ok()?),
    ];
    let bite_at_ms = u64::from_le_bytes(data[21..29].try_into().ok()?);
    let trail_seed = u64::from_le_bytes(data[29..37].try_into().ok()?);
    let open = data[37];
    if open > 1 {
        return None;
    }
    Some(BobberPayload {
        owner,
        state,
        vel_mm_s,
        bite_at_ms,
        trail_seed,
        open_water: open == 1,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bobber_payload_round_trips_and_rejects_bad_bytes() {
        let p = BobberPayload {
            owner: 42,
            state: BobberWireState::Trail,
            vel_mm_s: [1200, -450, 300],
            bite_at_ms: 98_765,
            trail_seed: 123_456_789,
            open_water: true,
        };
        let bytes = encode_bobber(&p);
        assert_eq!(bytes.len(), PAYLOAD_LEN);
        assert_eq!(decode_bobber(&bytes), Some(p));
        assert_eq!(decode_bobber(&bytes[..bytes.len() - 1]), None);
        let mut bad_state = bytes.clone();
        bad_state[0] = 9;
        assert_eq!(decode_bobber(&bad_state), None);
        let mut bad_flag = bytes;
        *bad_flag.last_mut().unwrap() = 2;
        assert_eq!(decode_bobber(&bad_flag), None);
    }
}
