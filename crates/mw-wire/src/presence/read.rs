//! 从 `presence` 拆出：`read`、`payload`、`keepalive` 等。

use super::*;

pub(in super::super) fn payload(frame: &[u8], expected: Kind) -> Result<Input<'_>, WireError> {
    let (_, kind, body) = open(frame)?;
    if kind != expected {
        return Err(WireError::BadKind(kind.tag()));
    }
    Input::new(body)
}

impl PlayerPose {
    pub(crate) fn read(base: Place, input: &mut Input<'_>) -> Result<(Self, Place), WireError> {
        let place = Place::read(base, input)?;
        let Look(yaw, pitch) = Look::read(input)?;
        let tag = input.byte()?;
        if (tag >> 7) != 0 {
            return Err(BadRun);
        }
        let lift = match (tag >> 1) & 0x03 {
            0 => None,
            1 => Some(LiftDir::Up),
            2 => Some(LiftDir::Down),
            _ => return Err(BadRun),
        };
        let crouching = (tag & 0x08) != 0;
        let swinging = (tag & 0x10) != 0;
        let prone = (tag & 0x20) != 0;
        let hand = match tag & 0x40 {
            0 => HandUse::Idle,
            _ => match input.byte()? {
                0 => HandUse::Eating,
                n => HandUse::Drawing(n),
            },
        };
        let aboard = match tag & 1 {
            0 => None,
            1 => {
                let space = u32::try_from(input.num()?).map_err(|_| BadRun)?;
                let feet = local([float(input)?, float(input)?, float(input)?])?;
                let Look(yaw, pitch) = Look::read(input)?;
                Some(Aboard {
                    space,
                    feet,
                    yaw,
                    pitch,
                })
            }
            _ => return Err(BadRun),
        };
        let pose = Self {
            feet: place.feet(),
            yaw,
            pitch,
            aboard,
            lift,
            crouching,
            prone,
            swinging,
            hand,
        };
        Ok((pose, place))
    }
}

impl PlayerMove {
    /// 只续租约、不动也不离开的请求。
    pub fn keepalive(lease: u64) -> Self {
        Self {
            lease,
            sequence: Self::KEEPALIVE,
            pose: None,
        }
    }

    pub(in super::super) fn check(self) -> Result<Self, WireError> {
        if self == Self::default() || (self.lease != 0 && self.sequence != 0) {
            Ok(self)
        } else {
            Err(BadRun)
        }
    }

    pub(in super::super) fn encode_body(self) -> Result<Vec<u8>, WireError> {
        self.check()?;
        let mut out = Vec::new();
        put(&mut out, self.lease);
        put(&mut out, self.sequence);
        out.push(u8::from(self.pose.is_some()));
        if let Some(pose) = self.pose {
            pose.write(Place::default(), &mut out)?;
        }
        Ok(out)
    }

    /// 编码一帧入场、移动或离开请求。
    pub fn seal(self) -> Result<Vec<u8>, WireError> {
        try_seal(WIRE_VERSION, Kind::PlayerMove, &self.encode_body()?)
    }

    /// 解码完整移动帧，拒绝非有限坐标、无效租约与多余字节。
    pub fn open(frame: &[u8]) -> Result<Self, WireError> {
        let mut input = payload(frame, Kind::PlayerMove)?;
        let mv = Self::read_body(&mut input)?;
        input.end()?;
        Ok(mv)
    }
}
