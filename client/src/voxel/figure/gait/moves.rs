//! 整个身体的动作：蹲、游、飞、爬梯、匍匐。

use super::{Pose, State};
use std::f32::consts::{FRAC_PI_2, PI};

/// 趴下时胯部下沉多少格，身子正好贴着地。
const CRAWL_DROP: f32 = 0.56;

impl State {
    pub(super) fn sneaking(&self, q: &mut Pose) {
        let k = self.sneak;
        q.lean -= 0.45 * k;
        q.drop += 0.16 * k;
        for i in 0..2 {
            q.hip[i] += 0.75 * k;
            q.knee[i] -= 1.25 * k;
            q.shoulder[i] += 0.3 * k;
        }
    }

    pub(super) fn swimming(&self, q: &mut Pose, t: f32, diving: bool) {
        let k = self.water;
        if k < 1e-3 {
            return;
        }
        // 不动时直立踩水，游起来趴平划臂；潜游姿态停着也平着。
        let go = if diving {
            1.
        } else {
            (self.speed / 2.).min(1.)
        };
        q.prone -= 1.35 * go * k;
        let kick = (t * 7.).sin() * 0.4;
        let stroke = t * (2.5 + 2. * go);
        for (i, side) in [1.0_f32, -1.0].into_iter().enumerate() {
            q.hip[i] += k * (side * kick - q.hip[i] * 0.8);
            q.knee[i] += k * (-0.35 - q.knee[i] * 0.8);
            let phase = stroke + i as f32 * PI;
            let reach = FRAC_PI_2 + 1.3 * phase.sin();
            let tread = 0.5 + 0.3 * phase.sin();
            q.shoulder[i] += k * (tread + go * (reach - tread) - q.shoulder[i]);
            q.spread[i] += k * (0.45 - 0.25 * go);
            q.elbow[i] += k * (0.5 + 0.3 * phase.cos() - q.elbow[i]);
        }
    }

    pub(super) fn flying(&self, q: &mut Pose, t: f32) {
        let k = self.fly;
        if k < 1e-3 {
            return;
        }
        let go = (self.speed / 14.).min(1.);
        q.prone -= 1.15 * go * k;
        let sway = (t * 2.2).sin() * 0.06;
        for i in 0..2 {
            q.hip[i] += k * (if i == 0 { 0.2 } else { -0.05 } * (1. - go) + sway - q.hip[i]);
            q.knee[i] += k * (-0.3 * (1. - go) - q.knee[i]);
            q.shoulder[i] += k * (-0.35 * go - q.shoulder[i]);
            q.spread[i] += k * (0.3 - 0.15 * go);
        }
    }

    /// 爬梯：直立贴着梯子，手脚交替，步子按爬了多高走。
    pub(super) fn climbing(&self, q: &mut Pose) {
        let k = self.climb;
        if k < 1e-3 {
            return;
        }
        let s = self.rung.sin();
        for (i, side) in [1.0_f32, -1.0].into_iter().enumerate() {
            let reach = side * s;
            q.shoulder[i] += k * (2.25 + 0.55 * reach - q.shoulder[i]);
            q.elbow[i] += k * (0.55 - 0.4 * reach - q.elbow[i]);
            q.spread[i] += k * (0.12 - q.spread[i]);
            q.hip[i] += k * (0.55 - 0.5 * reach - q.hip[i]);
            q.knee[i] += k * (-0.95 + 0.6 * reach - q.knee[i]);
        }
        q.lean += k * (-0.08 - q.lean);
    }

    /// 匍匐：整个人趴到地上，前臂撑地交替往前挪。
    pub(super) fn crawling(&self, q: &mut Pose) {
        let k = self.crawl;
        if k < 1e-3 {
            return;
        }
        let go = self.speed.min(1.);
        let s = self.phase.sin() * go;
        q.prone += k * (-FRAC_PI_2 - q.prone);
        q.drop += k * (CRAWL_DROP - q.drop);
        q.lean += k * (0.06 - q.lean);
        for (i, side) in [1.0_f32, -1.0].into_iter().enumerate() {
            let reach = side * s;
            q.shoulder[i] += k * (2.45 + 0.45 * reach - q.shoulder[i]);
            q.elbow[i] += k * (0.75 - 0.45 * reach - q.elbow[i]);
            q.spread[i] += k * (0.35 - q.spread[i]);
            q.hip[i] += k * (0.05 - 0.2 * reach - q.hip[i]);
            q.knee[i] += k * (-0.15 - 0.35 * (-reach).max(0.) - q.knee[i]);
        }
    }
}
