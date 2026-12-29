//! 身体姿态：站、潜行、匍匐。身高和眼高只在这里定，单机、客户端和服务端共用。
//!
//! 匍匐有两个来源：玩家切换（[`Body::crawl`]），以及在水里向前疾跑游泳时身体自动放平。
//! 两者用同一套 0.6 格身高，钻得过一格高的洞和水道。头顶放不下时保持低姿态。

use crate::body::Body;
use crate::collide::{any_solid, Aabb};
use crate::config::PlayerConfig;
use crate::input::MoveInput;
use crate::voxel::VoxelView;

/// 身体此刻的姿态。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Posture {
    /// 匍匐或放平游泳。
    Prone,
    /// 潜行。
    Crouching,
    /// 站立。
    #[default]
    Standing,
}

impl Posture {
    /// 从联机姿态里的两个标志得到姿态。
    pub fn of(crouching: bool, prone: bool) -> Self {
        match (prone, crouching) {
            (true, _) => Self::Prone,
            (false, true) => Self::Crouching,
            (false, false) => Self::Standing,
        }
    }

    /// 默认手感下的身体高度，格。
    pub fn height(self) -> f32 {
        match self {
            Self::Prone => 0.6,
            Self::Crouching => 1.5,
            Self::Standing => 1.8,
        }
    }

    /// 默认手感下眼睛离脚底的高度，格。
    pub fn eye_height(self) -> f32 {
        match self {
            Self::Prone => 0.4,
            Self::Crouching => 1.27,
            Self::Standing => 1.62,
        }
    }
}

impl PlayerConfig {
    /// 这套手感下某个姿态的身体高度。
    pub fn height_of(&self, posture: Posture) -> f32 {
        match posture {
            Posture::Prone => self.prone_height,
            Posture::Crouching => self.crouch_height,
            Posture::Standing => self.height,
        }
    }

    /// 这套手感下某个姿态的眼高。
    pub fn eye_of(&self, posture: Posture) -> f32 {
        match posture {
            Posture::Prone => self.prone_eye_height,
            Posture::Crouching => self.crouch_eye_height,
            Posture::Standing => self.eye_height,
        }
    }
}

impl Body {
    /// 当前姿态。
    pub fn posture(&self) -> Posture {
        Posture::of(self.crouching, self.prone)
    }

    fn set_posture(&mut self, posture: Posture) {
        self.prone = posture == Posture::Prone;
        self.crouching = posture == Posture::Crouching;
    }

    /// 回到站姿并取消匍匐，给不支持匍匐的地方（舱内、飞行、座位）用。
    pub fn stop_crawling(&mut self) {
        self.crawl = false;
        self.prone = false;
        self.stop_gliding();
    }

    /// 按输入和周围空间换姿态。`in_water` 指身体泡在可以疾跑游泳的液体里，
    /// `head_under` 指头也没进去了。
    pub(crate) fn update_posture<V: VoxelView + ?Sized>(
        &mut self,
        v: &V,
        c: &PlayerConfig,
        i: &MoveInput,
        in_water: bool,
        head_under: bool,
    ) {
        // 陆地上按跳就起身。
        if self.crawl && i.jump && !in_water {
            self.crawl = false;
        }
        let now = self.posture();
        // 放平游泳要没顶才开始，开始以后浮到水面也保持。
        let flat = in_water && i.sprint && i.forward > 0.1 && (head_under || self.prone);
        let want = if self.crawl || flat || self.gliding {
            Posture::Prone
        } else if i.sneak {
            Posture::Crouching
        } else {
            Posture::Standing
        };
        let fits = |p| !any_solid(v, &Aabb::from_feet(self.pos, c.radius, c.height_of(p)));
        let next = if want < now {
            want
        } else if fits(now) {
            [Posture::Standing, Posture::Crouching]
                .into_iter()
                .find(|&p| p <= want && p > now && fits(p))
                .unwrap_or(now)
        } else {
            // 身体已经埋住（沙子落下、进场时人在矮洞里）：缩到放得下的姿态。
            [Posture::Crouching, Posture::Prone]
                .into_iter()
                .find(|&p| p < now && fits(p))
                .unwrap_or(now)
        };
        self.set_posture(next);
    }
}
