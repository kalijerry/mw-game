//! 每帧的历史安排，与离线推理 `temporal.py` 一致：机位不动走静止累积，动了走回查；
//! 两种状态切换时清掉另一边，只带上一帧过去。

use crate::gpu::{Params, Pose, HISTORY};

/// 引擎每帧给的、决定历史安排的量。
#[derive(Clone, Copy, Debug)]
pub(crate) struct View {
    pub reprojection: [f32; 16],
    pub jitter: [f32; 2],
    pub near: f32,
    pub far: f32,
    pub reset: bool,
}

/// 机位和上一帧完全一样时，重投影只剩抵消抖动的平移。
pub(crate) fn still_camera(view: &View, render: [u32; 2]) -> bool {
    let shift = [
        view.jitter[0] * 2. / render[0] as f32,
        view.jitter[1] * -2. / render[1] as f32,
    ];
    let mut expect = [0.; 16];
    for i in 0..4 {
        expect[i * 5] = 1.;
    }
    (expect[12], expect[13], expect[14]) = (-shift[0], -shift[1], 1.);
    view.reprojection
        .iter()
        .zip(expect)
        .all(|(a, b)| (a - b).abs() < 2e-5)
}

/// 这一帧要做什么。
#[derive(Debug)]
pub(crate) struct Step {
    pub params: Params,
    /// 切到静止时，先用上一帧把累积热起来。
    pub prime: bool,
    pub moving: bool,
    /// 本帧输出写进哪个缓冲。
    pub output: usize,
}

/// 跨帧记着的东西。
#[derive(Default)]
pub(crate) struct Plan {
    /// 走动回查用的历史，新的在前。
    frames: Vec<Pose>,
    last: Option<Pose>,
    planes: [f32; 2],
    moving: bool,
    age: u32,
    index: u32,
}

impl Plan {
    pub fn next(&mut self, view: &View, render: [u32; 2], display: [u32; 2]) -> Step {
        let planes = [view.near, view.far];
        if view.reset || self.planes != planes {
            *self = Self {
                planes,
                index: self.index,
                ..Self::default()
            };
        }
        let slot = self.index % HISTORY;
        let output = (self.index % 2) as usize;
        self.index = self.index.wrapping_add(1);
        let first = self.last.is_none();
        let moving = !first && !still_camera(view, render);
        let m = view.reprojection;
        let pose = Pose {
            a: [
                view.jitter[0],
                view.jitter[1],
                slot as f32,
                f32::from(u8::from(moving)),
            ],
            z: [m[3], m[7], m[11], m[15]],
            p: [view.near, view.far, 0., 0.],
        };
        // 清掉静止累积：刚重置，或刚从走动停下。
        let mut clear = first;
        let mut prime = false;
        if !first && moving != self.moving {
            self.age = 0;
            self.frames.clear();
            if moving {
                // 只预热几何采样：上一帧当作静止帧放进历史。
                if let Some(mut last) = self.last {
                    last.a[3] = 0.;
                    self.frames.push(last);
                }
            } else {
                prime = true;
                clear = false;
                self.age = 1;
            }
        }
        self.moving = moving;
        if moving {
            self.frames.insert(0, pose);
            self.frames.truncate(HISTORY as usize);
        }
        let mut params = Params {
            size: [render[0], render[1], render[0] * 2, render[1] * 2],
            info: [
                slot,
                self.last.map_or(slot, |p| p.a[2] as u32),
                if moving { self.frames.len() as u32 } else { 1 },
                self.age,
            ],
            flags: [u32::from(clear), u32::from(moving), u32::from(first), 0],
            target: [display[0], display[1], 0, 0],
            ..Params::default()
        };
        if moving {
            params.pose[..self.frames.len()].copy_from_slice(&self.frames);
        } else {
            params.pose[0] = pose;
            if let Some(last) = self.last {
                params.pose[1] = last;
            }
        }
        self.last = Some(pose);
        self.age = self.age.saturating_add(1);
        Step {
            params,
            prime,
            moving,
            output,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(dx: f32, reset: bool) -> View {
        let jitter = [0.25, -0.1];
        let mut m = [0.; 16];
        for i in 0..4 {
            m[i * 5] = 1.;
        }
        m[12] = -jitter[0] * 2. / 100. + dx;
        m[13] = jitter[1] * 2. / 50.;
        m[14] = 1.;
        View {
            reprojection: m,
            jitter,
            near: 0.1,
            far: 64.,
            reset,
        }
    }

    #[test]
    fn switching_between_standing_and_walking_carries_one_frame() {
        let mut plan = Plan::default();
        let size = ([100, 50], [200, 100]);
        let mut next = |dx, reset| plan.next(&view(dx, reset), size.0, size.1);
        let a = next(0., true);
        assert_eq!(
            (a.moving, a.params.flags, a.params.info[3]),
            (false, [1, 0, 1, 0], 0)
        );
        assert_eq!(next(0., false).params.info[3], 1);
        let walk = next(0.1, false);
        assert!(walk.moving);
        assert_eq!((walk.params.info[2], walk.params.info[3]), (2, 0));
        assert_eq!(walk.params.pose[1].a[3], 0.);
        assert_eq!(next(0.1, false).params.info[2], 3);
        let stop = next(0., false);
        assert!(stop.prime && !stop.moving);
        assert_eq!((stop.params.flags[0], stop.params.info[3]), (0, 1));
    }

    #[test]
    fn history_is_capped() {
        let mut plan = Plan::default();
        plan.next(&view(0., true), [100, 50], [200, 100]);
        for _ in 0..30 {
            let s = plan.next(&view(0.1, false), [100, 50], [200, 100]);
            assert!(s.params.info[2] <= HISTORY);
        }
    }
}
