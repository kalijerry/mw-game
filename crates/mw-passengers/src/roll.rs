//! 名册：谁在哪个空间里，每步怎么走，什么时候交还给主世界。
use crate::board::{onto_deck, onto_ground};
use crate::body::{tick, Build};
use crate::gait::{climb, think, Wish, THINK_MS};
use crate::stage::{Frame, Stage};
use mw_motion::Pose;
use mw_space::{Grid, Mover, Placed};
use mw_space_store::SpaceKey;
use mw_space_walk::lerp_placed;
use std::collections::BTreeMap;

/// 宿主把它挪出这么远就当作传送，格。
const TELEPORT: f64 = 3.0;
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

#[derive(Clone, Copy, Debug)]
struct Rider {
    /// `None` 是刚离开空间，还在主世界里飞或滑。
    space: Option<SpaceKey>,
    /// 在 `space` 里的位置和相对速度。
    mover: Mover,
    /// 在 `space` 里的朝向。
    yaw_mdeg: i32,
    /// 脚下的支持力除以质量；0 是悬空。
    load: f64,
    wish: Wish,
    /// 宿主在两步之间给的速度变化，外层的。
    kick: [f64; 3],
    /// 上一步交给宿主的位置。
    shown: Place,
}

/// 在会动的空间里、或刚从里面出来的全部个体。不进存档，读档后按位置重新认。
#[derive(Clone, Debug, Default)]
pub struct Passengers {
    seed: u64,
    riders: BTreeMap<u64, Rider>,
    frames: BTreeMap<SpaceKey, Placed>,
    last: BTreeMap<u64, [f64; 3]>,
}

const OUTSIDE: Placed = Placed {
    grid: Grid::Straight,
    pose: Pose::REST,
};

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

fn placed_in(space: Option<SpaceKey>, stage: &Stage<'_>) -> Placed {
    let deck = space.and_then(|k| stage.decks.iter().find(|d| d.key == k));
    deck.map_or(OUTSIDE, |d| d.placed)
}

fn yaw_of([x, _, z]: [f64; 3]) -> i32 {
    ((x.atan2(z).to_degrees() * 1_000.0).round() as i32).rem_euclid(360_000)
}

fn way_of(yaw_mdeg: i32) -> [f64; 3] {
    let a = f64::from(yaw_mdeg) / 1_000.0;
    [a.to_radians().sin(), 0.0, a.to_radians().cos()]
}

/// 台账按整毫米记，先按同样的精度取整，才分得清宿主有没有改过。
fn rounded(v: [f64; 3]) -> [f64; 3] {
    v.map(|v| (v * 1_000.0).round() / 1_000.0)
}

impl Rider {
    fn held(&self) -> bool {
        self.load > 0.0
    }

    /// 并入宿主在两步之间的改动：击退补到速度上，传送走了就返回 `None`。
    fn after_host(&self, who: &Walker, stage: &Stage<'_>) -> Option<Self> {
        let off = |a: [f64; 3], b: [f64; 3]| [0, 1, 2].map(|i| a[i] - b[i]);
        let dt = f64::from(stage.steps) * mw_physics::FIXED_DT;
        let gap = off(who.place.at, self.shown.at);
        // 台账自己会按速度匀速推进，挪了那么远不算传送。
        let glide = self.shown.velocity.map(|v| v * dt);
        let far = |g: [f64; 3]| g.into_iter().fold(0.0, |m: f64, v| m.max(v.abs()));
        if far(gap).min(far(off(gap, glide))) > TELEPORT {
            return None;
        }
        let kick = off(who.place.velocity, self.shown.velocity);
        Some(Self { kick, ..*self })
    }

    fn advance(&mut self, who: &Walker, seed: u64, stage: &Stage<'_>, frames: &[Frame]) {
        let found = self
            .space
            .and_then(|k| stage.decks.iter().zip(frames).find(|(d, _)| d.key == k));
        if self.space.is_some() && found.is_none() {
            // 空间没了：带着原来的外层速度留在原处。
            self.space = None;
            self.mover = Mover {
                at: self.shown.at,
                velocity: self.shown.velocity,
            };
            self.yaw_mdeg = self.shown.yaw_mdeg;
        }
        let still = Frame::between(None, OUTSIDE, stage.gravity, stage);
        let (view, frame) = found.map_or((stage.world, &still), |(d, f)| (d.view, f));
        let turn = frame.from.turn_at(self.mover.at).inverse();
        for (v, k) in self.mover.velocity.iter_mut().zip(turn.apply(self.kick)) {
            *v += k;
        }
        let from_ms = stage.now_ms.saturating_sub(u64::from(stage.steps) * 25 / 3);
        if self.space.is_none() || !self.held() {
            self.wish = Wish {
                yaw_mdeg: self.yaw_mdeg,
                ..Wish::default()
            };
        } else if stage.now_ms / THINK_MS != from_ms / THINK_MS {
            let at = self.mover.at;
            self.wish = think(who, seed, stage.now_ms, at, self.yaw_mdeg, view);
            self.yaw_mdeg = self.wish.yaw_mdeg;
            climb(&mut self.mover.at, &self.wish, who, view);
        }
        let mut before = frame.from;
        for n in 1..=stage.steps {
            let k = f64::from(n) / f64::from(stage.steps);
            let after = lerp_placed(&frame.from, &frame.to, k);
            let motion = (&before, &after, frame);
            let pace = self.wish.pace;
            self.load = tick(&mut self.mover, who.build, view, motion, stage, pace);
            before = after;
        }
    }

    /// 悬空时看看有没有落到别处；出了空间的范围就回到主世界。
    fn change_space(&mut self, who: &Walker, stage: &Stage<'_>, frames: &[Frame]) {
        if self.held() {
            return;
        }
        let here = placed_in(self.space, stage);
        let outer = here.leave(self.mover);
        let last = self.shown.at;
        if let Some((key, inner)) = onto_deck(outer, last, who.build, stage, frames, self.space) {
            self.switch(Some(key), inner, stage);
            return;
        }
        let Some(key) = self.space else { return };
        if let Some(landed) = onto_ground(outer, last, stage) {
            self.switch(None, landed, stage);
            return;
        }
        let deck = stage.decks.iter().find(|d| d.key == key);
        if deck.is_none_or(|d| !d.holds(self.mover.at)) {
            self.switch(None, outer, stage);
        }
    }

    fn switch(&mut self, to: Option<SpaceKey>, mover: Mover, stage: &Stage<'_>) {
        let out = placed_in(self.space, stage).turn_at(self.mover.at);
        let way = out.apply(way_of(self.yaw_mdeg));
        let into = placed_in(to, stage).turn_at(mover.at).inverse();
        self.yaw_mdeg = yaw_of(into.apply(way));
        (self.space, self.mover) = (to, mover);
        self.load = 0.0;
        self.wish = Wish::default();
    }

    fn show(&mut self, stage: &Stage<'_>) -> Place {
        let placed = placed_in(self.space, stage);
        let outer = placed.leave(self.mover);
        let way = placed.turn_at(self.mover.at).apply(way_of(self.yaw_mdeg));
        self.shown = Place {
            at: rounded(outer.at),
            velocity: rounded(outer.velocity),
            yaw_mdeg: yaw_of(way),
        };
        self.shown
    }
}
