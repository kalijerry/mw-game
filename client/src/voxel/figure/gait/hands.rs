//! 手上动作：拿着东西、挥砍、拉弓上弦、吃喝。叠在走、游、爬这些身体动作之上。

use super::{Pose, State};

fn blend(v: &mut f32, to: f32, k: f32) {
    *v += (to - *v) * k;
}

impl State {
    pub(super) fn bow_raise(&self) -> f32 {
        (self.draw * 4.).min(1.)
    }

    pub(super) fn hands(&self, q: &mut Pose, t: f32, holding: bool) {
        // 右手：拿着东西时抬到身前。
        if holding {
            q.shoulder[1] = q.shoulder[1] * 0.4 + 0.25;
            q.elbow[1] += 0.55;
        }
        // 挥砍：从头侧抡到身前下方，上身跟着压一下。
        let swing = (t * 13.).sin();
        blend(&mut q.shoulder[1], 1.4 + 1.05 * swing, self.act);
        blend(&mut q.elbow[1], 0.4 - 0.3 * swing, self.act);
        q.lean -= self.act * 0.1 * (1. - swing);
        // 拉弓：持弓的右臂伸直指向前方，左手扣弦往脸侧收。
        let d = self.draw;
        if d > 1e-3 {
            let raise = self.bow_raise();
            blend(&mut q.shoulder[1], 1.57 + q.head[1], raise);
            blend(&mut q.elbow[1], 0., raise);
            blend(&mut q.spread[1], -0.06, raise);
            blend(&mut q.shoulder[0], 1.5 - 0.75 * d + q.head[1], raise);
            blend(&mut q.elbow[0], 0.25 + 2. * d, raise);
            blend(&mut q.spread[0], -0.55 + 0.6 * d, raise);
        }
        // 吃喝：右手送到嘴边，一下一下地动。
        let chew = (t * 17.).sin();
        blend(&mut q.shoulder[1], 0.55 + 0.08 * chew, self.eat);
        blend(&mut q.elbow[1], 2.2 + 0.1 * chew, self.eat);
        blend(&mut q.spread[1], -0.32, self.eat);
    }
}
