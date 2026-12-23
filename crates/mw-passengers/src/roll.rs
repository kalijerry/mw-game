//! 名册：谁在哪个空间里，每步怎么走，什么时候交还给主世界。
use crate::board::onto_deck;
use crate::body::Build;
use crate::gait::Wish;
use crate::rider::Rider;
use crate::stage::{Frame, Stage};
use mw_space::{Mover, Placed};
use mw_space_store::SpaceKey;
use std::collections::BTreeMap;

/// 落回主世界后慢到这个速度就交还，格每秒。
const SETTLED: f64 = 0.05;

/// 外层世界里的位置、速度和朝向。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// 脚底，格。
    pub at: [f64; 3],
    /// 速度，格每秒。
    pub velocity: [f64; 3],
    /// 朝向，千分之一度，0 朝 +z，90 度朝 +x。
    pub yaw_mdeg: i32,
}

/// 台账里的一只生物或一辆没人开的小载具。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Walker {
    /// 编号。
    pub id: u64,
    /// 身体大小。
    pub build: Build,
    /// 自己走动的速度，毫米每秒；不会走的填 0。
    pub speed_mm_s: i64,
    /// 台账里此刻的位置。
    pub place: Place,
}

/// 一步之后的结果。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moved {
    /// 编号。
    pub id: u64,
    /// 新的位置，外层世界的。
    pub place: Place,
    /// 已经停稳在主世界里，从下一步起由宿主自己推进。
    pub released: bool,
}

/// 在会动的空间里、或刚从里面出来的全部个体。不进存档，读档后按位置重新认。
#[derive(Clone, Debug, Default)]
pub struct Passengers {
    seed: u64,
    riders: BTreeMap<u64, Rider>,
    frames: BTreeMap<SpaceKey, Placed>,
    last: BTreeMap<u64, [f64; 3]>,
}

impl Passengers {
    /// `seed` 是世界种子，决定闲逛的路线。
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            ..Self::default()
        }
    }

    /// 这一只由本名册推进，宿主不要再让它走路或下落。
    #[must_use]
    pub fn holds(&self, id: u64) -> bool {
        self.riders.contains_key(&id)
    }

    /// 名册上一个也没有。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.riders.is_empty()
    }

    /// 在哪个空间里、那里的格子坐标和朝向（千分之一度）。画面用它贴着甲板画。
    #[must_use]
    pub fn aboard(&self, id: u64) -> Option<(SpaceKey, [f64; 3], i32)> {
        let r = self.riders.get(&id)?;
        Some((r.space?, r.mover.at, r.yaw_mdeg))
    }

    /// 脚下的支持力除以质量，格每二次方秒，悬空是 0；不在名册上返回 `None`。
    #[must_use]
    pub fn load(&self, id: u64) -> Option<f64> {
        self.riders.get(&id).map(|r| r.load)
    }

    /// 为甲板上被骑乘的小船或坐骑设置期望的甲板局部水平速度（格每秒）与朝向（千分之一度）。
    ///
    /// 传入 `None` 时恢复静止；不在名册上返回 `false`。
    pub fn set_steer(&mut self, id: u64, steer: Option<([f64; 2], i32)>) -> bool {
        let Some(r) = self.riders.get_mut(&id) else {
            return false;
        };
        r.steer = steer;
        true
    }

    /// 联机权威端同步骑手在甲板上驾驭时的局部位置与朝向（千分之一度）。
    ///
    /// 仅当个体此刻在 `space` 上时更新并返回 `true`。
    pub fn set_aboard_pose(
        &mut self,
        id: u64,
        space: SpaceKey,
        at: [f64; 3],
        yaw_mdeg: i32,
    ) -> bool {
        let Some(r) = self.riders.get_mut(&id).filter(|r| r.space == Some(space)) else {
            return false;
        };
        r.mover.at = at;
        r.yaw_mdeg = yaw_mdeg;
        true
    }

    /// 推进一步。`walkers` 是附近的全部个体，不在名册上的只看有没有踏上甲板。
    ///
    /// 只返回名册上的个体。`stage.steps` 为 0 时什么也不做。
    pub fn step(&mut self, stage: &Stage<'_>, walkers: &[Walker]) -> Vec<Moved> {
        if stage.steps == 0 {
            return Vec::new();
        }
        if stage.decks.is_empty() && self.riders.is_empty() {
            self.frames.clear();
            self.last.clear();
            return Vec::new();
        }
        let frames: Vec<Frame> = stage
            .decks
            .iter()
            .map(|d| Frame::between(self.frames.get(&d.key).copied(), d.placed, d.gravity, stage))
            .collect();
        self.frames = stage.decks.iter().map(|d| (d.key, d.placed)).collect();
        let mut riders = BTreeMap::new();
        let mut last = BTreeMap::new();
        let mut out = Vec::new();
        for who in walkers {
            let was = self.last.get(&who.id).copied().unwrap_or(who.place.at);
            last.insert(who.id, who.place.at);
            let known = self
                .riders
                .get(&who.id)
                .and_then(|r| r.after_host(who, stage));
            let Some(mut rider) = known else {
                let m = Mover {
                    at: who.place.at,
                    velocity: who.place.velocity,
                };
                let Some((key, inner)) = onto_deck(m, was, who.build, stage, &frames, None) else {
                    continue;
                };
                let mut rider = Rider {
                    space: None,
                    mover: m,
                    yaw_mdeg: who.place.yaw_mdeg,
                    load: 0.0,
                    wish: Wish::default(),
                    steer: None,
                    kick: [0.0; 3],
                    shown: who.place,
                };
                rider.switch(Some(key), inner, stage);
                out.push(Moved {
                    id: who.id,
                    place: rider.show(stage),
                    released: false,
                });
                riders.insert(who.id, rider);
                continue;
            };
            rider.advance(who, self.seed, stage, &frames);
            rider.change_space(who, stage, &frames);
            let place = rider.show(stage);
            last.insert(who.id, place.at);
            let speed = rider.mover.velocity.iter().map(|v| v * v).sum::<f64>();
            let released = rider.space.is_none() && rider.held() && speed.sqrt() < SETTLED;
            out.push(Moved {
                id: who.id,
                place,
                released,
            });
            if !released {
                riders.insert(who.id, rider);
            }
        }
        (self.riders, self.last) = (riders, last);
        out
    }
}
