//! 名册上的一只：在所在空间里走一步，换空间，换算成外层世界的位置。
use crate::board::{onto_deck, onto_ground};
use crate::body::tick;
use crate::gait::{climb, think, Wish, THINK_MS};
use crate::roll::{Place, Walker};
use crate::stage::{Frame, Stage};
use mw_motion::Pose;
use mw_space::{Grid, Mover, Placed};
use mw_space_store::SpaceKey;
use mw_space_walk::lerp_placed;

/// 宿主把它挪出这么远就当作传送，格。
const TELEPORT: f64 = 3.0;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Rider {
    /// `None` 是刚离开空间，还在主世界里飞或滑。
    pub(crate) space: Option<SpaceKey>,
    /// 在 `space` 里的位置和相对速度。
    pub(crate) mover: Mover,
    /// 在 `space` 里的朝向。
    pub(crate) yaw_mdeg: i32,
    /// 脚下的支持力除以质量；0 是悬空。
    pub(crate) load: f64,
    pub(crate) wish: Wish,
    /// 骑手给的甲板局部速度（格每秒）与朝向（千分之一度）；`None` 时按普通生物/空车处理。
    pub(crate) steer: Option<([f64; 2], i32)>,
    /// 宿主在两步之间给的速度变化，外层的。
    pub(crate) kick: [f64; 3],
    /// 上一步交给宿主的位置。
    pub(crate) shown: Place,
}

const OUTSIDE: Placed = Placed {
    grid: Grid::Straight,
    pose: Pose::REST,
};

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
    pub(crate) fn held(&self) -> bool {
        self.load > 0.0
    }

    /// 并入宿主在两步之间的改动：击退补到速度上，传送走了就返回 `None`。
    pub(crate) fn after_host(&self, who: &Walker, stage: &Stage<'_>) -> Option<Self> {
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

    pub(crate) fn advance(&mut self, who: &Walker, seed: u64, stage: &Stage<'_>, frames: &[Frame]) {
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
        } else if let Some((pace, yaw_mdeg)) = self.steer {
            self.wish = Wish {
                pace,
                yaw_mdeg,
                step: None,
            };
            self.yaw_mdeg = yaw_mdeg;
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
    pub(crate) fn change_space(&mut self, who: &Walker, stage: &Stage<'_>, frames: &[Frame]) {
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

    pub(crate) fn switch(&mut self, to: Option<SpaceKey>, mover: Mover, stage: &Stage<'_>) {
        let out = placed_in(self.space, stage).turn_at(self.mover.at);
        let way = out.apply(way_of(self.yaw_mdeg));
        let into = placed_in(to, stage).turn_at(mover.at).inverse();
        self.yaw_mdeg = yaw_of(into.apply(way));
        (self.space, self.mover) = (to, mover);
        self.load = 0.0;
        self.wish = Wish::default();
        if to.is_none() {
            self.steer = None;
        }
    }

    pub(crate) fn show(&mut self, stage: &Stage<'_>) -> Place {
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
