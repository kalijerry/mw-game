//! 大型设备景象的实体载荷：种类、半径、强弱共 4 字节，位置放在实体坐标里。
//! 监控屏在后面多带画面里的格子、探头朝向和位置，位置的字节数随坐标宽度变。

use mw_world::spectacle::{Spectacle, SpectacleKind};
use mw_world::{put_pos, take_pos, BlockPos, Coord};

/// 公开场景中代表大型设备景象的实体类型编号：位置是那一格的毫米坐标。
pub const SPECTACLE_ENTITY_KIND: u16 = 2;

/// 叶轮和换料桥各按四个朝向占四个种类编号。
const ROTOR: u8 = 3;
const ROTOR_LAST: u8 = ROTOR + 3;
const BRIDGE: u8 = ROTOR_LAST + 1;
const BRIDGE_LAST: u8 = BRIDGE + 3;
const MONITOR: u8 = BRIDGE_LAST + 1;
const MONITOR_LAST: u8 = MONITOR + 3;
/// 光束按六个朝向占六个种类编号。
const BEAM: u8 = MONITOR_LAST + 1;
const BEAM_LAST: u8 = BEAM + 5;
const GYRO: u8 = BEAM_LAST + 1;
const GYRO_LAST: u8 = GYRO + 3;
const JUKEBOX: u8 = GYRO_LAST + 1;

/// 实体坐标和载荷。
pub fn encode_spectacle(s: &Spectacle) -> ([Coord; 3], Vec<u8>) {
    let kind = match s.kind {
        SpectacleKind::StarForge => 0,
        SpectacleKind::PoolGlow => 1,
        SpectacleKind::Plume => 2,
        SpectacleKind::Rotor { turn } => ROTOR + turn % 4,
        SpectacleKind::RefuelBridge { turn } => BRIDGE + turn % 4,
        SpectacleKind::Monitor { face, .. } => MONITOR + face % 4,
        SpectacleKind::Beam { axis } => BEAM + axis % 6,
        SpectacleKind::Gyro { turn } => GYRO + turn % 4,
        SpectacleKind::Jukebox { .. } => JUKEBOX,
    };
    let [low, high] = s.permille.min(1000).to_le_bytes();
    let pos = [s.at.x, s.at.y, s.at.z].map(|n| n.saturating_mul(1000));
    let mut data = vec![kind, s.radius, low, high];
    if let SpectacleKind::Monitor {
        cell, camera, look, ..
    } = s.kind
    {
        data.extend(cell);
        data.push(look);
        put_pos(&mut data, camera);
    } else if let SpectacleKind::Jukebox {
        track,
        next,
        playing,
        start_ms,
    } = s.kind
    {
        data.extend([track, next, u8::from(playing)]);
        data.extend(start_ms.to_le_bytes());
    }
    (pos, data)
}

/// 读回 [`encode_spectacle`] 的结果；不认得的种类和超范围的强弱都算坏数据，返回 `None`。
pub fn decode_spectacle(pos: [Coord; 3], data: &[u8]) -> Option<Spectacle> {
    let &[kind, radius, low, high, ref rest @ ..] = data else {
        return None;
    };
    let monitor = (MONITOR..=MONITOR_LAST).contains(&kind);
    let jukebox = kind == JUKEBOX;
    if !monitor && !jukebox && !rest.is_empty() {
        return None;
    }
    let kind = match kind {
        0 => SpectacleKind::StarForge,
        1 => SpectacleKind::PoolGlow,
        2 => SpectacleKind::Plume,
        ROTOR..=ROTOR_LAST => SpectacleKind::Rotor { turn: kind - ROTOR },
        BRIDGE..=BRIDGE_LAST => SpectacleKind::RefuelBridge {
            turn: kind - BRIDGE,
        },
        MONITOR..=MONITOR_LAST => monitor_kind(kind - MONITOR, rest)?,
        BEAM..=BEAM_LAST => SpectacleKind::Beam { axis: kind - BEAM },
        GYRO..=GYRO_LAST => SpectacleKind::Gyro { turn: kind - GYRO },
        JUKEBOX => jukebox_kind(rest)?,
        _ => return None,
    };
    let permille = u16::from_le_bytes([low, high]);
    if permille > 1000 {
        return None;
    }
    let [x, y, z] = pos.map(|n| n.div_euclid(1000));
    Some(Spectacle {
        kind,
        at: BlockPos::new(x, y, z),
        radius,
        permille,
    })
}

fn monitor_kind(face: u8, rest: &[u8]) -> Option<SpectacleKind> {
    let (&[col, row, cols, rows, look], mut at) = rest.split_first_chunk::<5>()?;
    let camera = take_pos(&mut at).ok()?;
    (col < cols && row < rows && look < 6 && at.is_empty()).then_some(())?;
    Some(SpectacleKind::Monitor {
        face,
        cell: [col, row, cols, rows],
        camera,
        look,
    })
}

fn jukebox_kind(rest: &[u8]) -> Option<SpectacleKind> {
    let raw: &[u8; 11] = rest.try_into().ok()?;
    let (track, next, playing) = (raw[0], raw[1], raw[2]);
    if track > 15 || next > 15 || playing > 1 {
        return None;
    }
    let start_ms = u64::from_le_bytes(raw[3..11].try_into().ok()?);
    Some(SpectacleKind::Jukebox {
        track,
        next,
        playing: playing == 1,
        start_ms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spectacles_roundtrip_and_bad_bytes_are_refused() {
        let plume = Spectacle {
            kind: SpectacleKind::Plume,
            at: BlockPos::new(-97, 58, -56),
            radius: 13,
            permille: 700,
        };
        let (pos, data) = encode_spectacle(&plume);
        assert_eq!(pos, [-97_000, 58_000, -56_000]);
        assert_eq!(data, [2, 13, 0xBC, 0x02]);
        assert_eq!(decode_spectacle(pos, &data), Some(plume));
        for turn in 0..4 {
            let kinds = [
                (SpectacleKind::Rotor { turn }, 3 + turn),
                (SpectacleKind::RefuelBridge { turn }, 7 + turn),
                (SpectacleKind::Gyro { turn }, 21 + turn),
            ];
            for (kind, code) in kinds {
                let turned = Spectacle { kind, ..plume };
                let (pos, data) = encode_spectacle(&turned);
                assert_eq!(data[0], code);
                assert_eq!(decode_spectacle(pos, &data), Some(turned));
            }
        }
        let screen = Spectacle {
            kind: SpectacleKind::Monitor {
                face: 3,
                cell: [1, 0, 2, 1],
                camera: BlockPos::new(-5, 70, 300),
                look: 4,
            },
            ..plume
        };
        let (at, sent) = encode_spectacle(&screen);
        // 九字节之后是探头位置，变长。
        let camera = 1 + 2 + 2;
        assert_eq!((sent[0], sent.len()), (14, 9 + camera));
        assert_eq!(decode_spectacle(at, &sent), Some(screen));
        assert!(decode_spectacle(at, &sent[..sent.len() - 1]).is_none());
        for axis in 0..6 {
            let beam = Spectacle::beam(BlockPos::new(1, 2, -3), axis, 12, axis % 2 == 0);
            let (at, sent) = encode_spectacle(&beam);
            assert_eq!(decode_spectacle(at, &sent), Some(beam));
        }
        assert!(decode_spectacle(pos, &[GYRO_LAST + 1, 0, 0, 0]).is_none());
        let jb = Spectacle {
            kind: SpectacleKind::Jukebox {
                track: 15,
                next: 3,
                playing: true,
                start_ms: 42_000,
            },
            at: BlockPos::new(10, 64, -20),
            radius: 48,
            permille: 1000,
        };
        let (at, sent) = encode_spectacle(&jb);
        assert_eq!(decode_spectacle(at, &sent), Some(jb));
        assert!(
            decode_spectacle(at, &[JUKEBOX, 48, 0, 0, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]).is_none()
        );
        assert!(decode_spectacle(pos, &[JUKEBOX + 1, 0, 0, 0]).is_none());
        assert!(decode_spectacle(pos, &[]).is_none());
        assert!(decode_spectacle(pos, &[2, 13, 0xFF, 0xFF]).is_none());
    }
}
