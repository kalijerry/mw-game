//! 直连打洞探测包格式：`MWRP`、类型字节（1=Ping，2=Pong）、8 字节随机号。

const MAGIC: &[u8; 4] = b"MWRP";
/// 探测包固定字节数。
pub const PUNCH_LEN: usize = 13;

/// 打洞探测与保活消息。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PunchMessage {
    /// 探测对端直连是否通畅，并带上随机号防伪造回包。
    Ping(u64),
    /// 原样回显收到的随机号，确认双向直连已打通。
    Pong(u64),
}

/// 编成固定长度的探测数据报。
pub fn encode_punch(msg: PunchMessage) -> [u8; PUNCH_LEN] {
    let mut out = [0u8; PUNCH_LEN];
    out[..4].copy_from_slice(MAGIC);
    let (kind, nonce) = match msg {
        PunchMessage::Ping(n) => (1, n),
        PunchMessage::Pong(n) => (2, n),
    };
    out[4] = kind;
    out[5..13].copy_from_slice(&nonce.to_le_bytes());
    out
}

/// 解析探测数据报；长度或魔数不对返回 `None`。
pub fn decode_punch(data: &[u8]) -> Option<PunchMessage> {
    if data.len() != PUNCH_LEN || &data[..4] != MAGIC {
        return None;
    }
    let nonce = u64::from_le_bytes(data[5..13].try_into().ok()?);
    match data[4] {
        1 => Some(PunchMessage::Ping(nonce)),
        2 => Some(PunchMessage::Pong(nonce)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn punch_round_trips_and_rejects_noise() {
        for msg in [PunchMessage::Ping(0x1234_5678), PunchMessage::Pong(99)] {
            assert_eq!(decode_punch(&encode_punch(msg)), Some(msg));
        }
        assert_eq!(decode_punch(b"MWR1\x01"), None);
        assert_eq!(decode_punch(&[0; PUNCH_LEN]), None);
    }
}
