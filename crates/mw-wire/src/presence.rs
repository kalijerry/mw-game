//! 移动提议与可见玩家全量帧。身份仅由服务端从票据解析，移动帧不携带姓名或玩家号。
mod motion;
mod place;
mod snapshot;

pub use motion::{
    valid_dim_id, FrameStamp, MotionMode, MotionState, MoveMeta, MAX_DIM_LEN, MAX_REL_SPEED,
    MOTION_EXT_TAG, MOTION_META_FORMAT,
};
pub use place::wire_feet;
pub(crate) use place::Place;

use crate::{
    armor,
    codec::{bytes, put, Input},
    dig, held, open, pull, try_seal, ArmorList, DigList, HeldList, Kind, Pull, WireError,
    WireError::BadRun,
    WIRE_VERSION,
};
use std::f32::consts::{FRAC_PI_2, TAU};

/// 限制单个可见集合的解码和绘制开销。
pub const MAX_VISIBLE_PLAYERS: usize = 256;

/// 站在会动的结构（大环、载具）上时，在它格子里的位姿。结构怎么转都不影响这份坐标，
/// 所以传输延迟不会让人看起来从甲板上滑开。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Aboard {
    /// 附着空间的编号，在所在维度内唯一。
    pub space: u32,
    /// 脚底中心，格子坐标。
    pub feet: [f32; 3],
    /// 偏航，相对格子的轴向。
    pub yaw: f32,
    /// 俯仰，相对格子里的上方。
    pub pitch: f32,
}

/// 与相机使用相同轴向和弧度的位姿。偏航零朝 -Z，右转及仰头为正。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerPose {
    /// 脚底中心，单位为格。写进帧时按 [`wire_feet`] 取整。
    pub feet: [f64; 3],
    /// 身体朝向与视线的水平分量。
    pub yaw: f32,
    /// 视线俯仰。
    pub pitch: f32,
    /// 站在会动的结构上时的格子坐标。此时 `feet` 由服务端按结构此刻的姿态算出，
    /// 客户端报的 `feet` 不采用。
    pub aboard: Option<Aboard>,
    /// 刚用升降台跨层时的方向：跳跃上行、潜行下行。服务端只用来核对本次移动，不转发。
    pub lift: Option<LiftDir>,
    /// 是否处于潜行状态。服务端据此按 1.5 格体高核对碰撞。
    pub crouching: bool,
    /// 身体放平（匍匐或潜游）。服务端按 0.6 格体高核对。
    pub prone: bool,
    /// 手正在挥（挖或打）。服务端只转发，让别人看得到动作。
    pub swinging: bool,
}

/// 升降台跨层的方向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiftDir {
    /// 跳跃上行。
    Up,
    /// 潜行下行。
    Down,
}

/// 零租约、零序号用于领取新租约。其余请求都须带服务端签发的租约。
///
/// 位姿为空代表主动退出；序号是 [`PlayerMove::KEEPALIVE`] 时例外，只续租约。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerMove {
    /// 本次上线的租约。
    pub lease: u64,
    /// 租约内单调递增的输入序号。
    pub sequence: u64,
    /// 有租约时为空代表主动退出。
    pub pose: Option<PlayerPose>,
}

/// 单个可见玩家。显示名不可用于授权。
#[derive(Clone, Debug, PartialEq)]
pub struct VisiblePlayer {
    /// 世界内的稳定玩家编号。
    pub id: u64,
    /// 由服务端选择的显示名，允许同名。
    pub name: String,
    /// 服务端最近一次接受的位姿。
    pub pose: PlayerPose,
}

/// 仅对应本次请求的权威回执。可见名单按玩家号升序，客户端整批替换。
#[derive(Clone, Debug, PartialEq)]
pub struct Presence {
    /// 当前租约。
    pub lease: u64,
    /// 已处理的输入序号。报路径时是最后采纳的那一步。
    pub sequence: u64,
    /// 第几次校正。变了表示位置被服务端改过，客户端要从 `pose` 重新走。
    pub turn: u32,
    /// 请求者自己的权威位姿，用于纠正越界移动。
    pub pose: PlayerPose,
    /// 该请求者可见的其他玩家。
    pub players: Vec<VisiblePlayer>,
    /// 他们手里拿着什么；没变化时为空。
    pub held: Option<HeldList>,
    /// 他们身上穿戴的盔甲；没变化时为空（可选尾随扩展段 `0xA2`）。
    pub armor: Option<ArmorList>,
    /// 最近一次走路被拦下的原因；`turn` 是被它加上去的才有。
    pub why: Option<Pull>,
    /// 他们正在挖掘的方块与裂纹阶段；没变化时为空（可选尾随扩展段 `0xA4`）。
    pub dig: Option<DigList>,
}

/// 允许短的可打印姓名，拒绝空白、控制字符和双向文本覆盖。
pub fn valid_player_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name.trim() == name
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' ' | '·'))
}

/// 朝向：偏航与俯仰。
struct Look(f32, f32);

impl Look {
    fn check(self) -> Result<Self, WireError> {
        if (0.0..=TAU).contains(&self.0) && self.1.abs() <= FRAC_PI_2 {
            Ok(self)
        } else {
            Err(BadRun)
        }
    }

    fn write(self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let Self(yaw, pitch) = self.check()?;
        out.extend(yaw.to_le_bytes());
        out.extend(pitch.to_le_bytes());
        Ok(())
    }

    fn read(input: &mut Input<'_>) -> Result<Self, WireError> {
        Self(float(input)?, float(input)?).check()
    }
}

/// 结构自己的格子坐标不会很大，照单精度写。
fn local(feet: [f32; 3]) -> Result<[f32; 3], WireError> {
    let fits = feet.iter().all(|x| x.abs() <= 16_777_216.);
    fits.then_some(feet).ok_or(BadRun)
}

fn float(input: &mut Input<'_>) -> Result<f32, WireError> {
    Ok(f32::from_le_bytes(input.take(4)?.try_into().unwrap()))
}

impl PlayerPose {
    /// 位置写成和 `base` 的差，返回自己的位置，给下一个当基准。
    pub(crate) fn write(self, base: Place, out: &mut Vec<u8>) -> Result<Place, WireError> {
        let place = Place::of(self.feet)?;
        place.write(base, out);
        Look(self.yaw, self.pitch).write(out)?;
        // 位 0 是“在结构上”，位 1..=2 是升降台方向，位 3 是潜行状态，位 4 是挥手，位 5 是放平；其余高位必须为零。
        let lift = match self.lift {
            None => 0,
            Some(LiftDir::Up) => 1,
            Some(LiftDir::Down) => 2,
        };
        let tag = u8::from(self.aboard.is_some())
            | (lift << 1)
            | (u8::from(self.crouching) << 3)
            | (u8::from(self.swinging) << 4)
            | (u8::from(self.prone) << 5);
        out.push(tag);
        if let Some(a) = self.aboard {
            put(out, u64::from(a.space));
            for v in local(a.feet)? {
                out.extend(v.to_le_bytes());
            }
            Look(a.yaw, a.pitch).write(out)?;
        }
        Ok(place)
    }

    pub(crate) fn read(base: Place, input: &mut Input<'_>) -> Result<(Self, Place), WireError> {
        let place = Place::read(base, input)?;
        let Look(yaw, pitch) = Look::read(input)?;
        let tag = input.byte()?;
        if (tag >> 6) != 0 {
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
        };
        Ok((pose, place))
    }
}

pub(super) fn payload(frame: &[u8], expected: Kind) -> Result<Input<'_>, WireError> {
    let (_, kind, body) = open(frame)?;
    if kind != expected {
        return Err(WireError::BadKind(kind.tag()));
    }
    Input::new(body)
}

impl PlayerMove {
    /// 续租约用的序号：客户端没有位置可报时（地形还没装上）表明自己还在。
    pub const KEEPALIVE: u64 = u64::MAX;

    /// 只续租约、不动也不离开的请求。
    pub fn keepalive(lease: u64) -> Self {
        Self {
            lease,
            sequence: Self::KEEPALIVE,
            pose: None,
        }
    }

    pub(super) fn check(self) -> Result<Self, WireError> {
        if self == Self::default() || (self.lease != 0 && self.sequence != 0) {
            Ok(self)
        } else {
            Err(BadRun)
        }
    }

    pub(super) fn encode_body(self) -> Result<Vec<u8>, WireError> {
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
