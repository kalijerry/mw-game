//! F3+H 停住单机的游戏时间，F3+N 走一小步。画面这边只改每帧交给游戏的时长；接着本地
//! 宿主时，同样的操作再发 `/tick` 指令让服务端的世界也停住。

/// 一步的长度，秒。
const STEP: f32 = 0.05;

/// 停住的时候镜头照常转动，世界和玩家都不动。
#[derive(Default)]
pub struct TimeHold {
    held: bool,
    steps: u32,
    /// 世界由本机的宿主推进（每帧由外面告知）。
    pub hosted: bool,
    /// 还没发给服务端的指令。
    lines: Vec<&'static str>,
}

impl TimeHold {
    pub fn held(&self) -> bool {
        self.held
    }

    /// 停住或继续；没走完的步数作废。
    pub fn toggle(&mut self) {
        self.held = !self.held;
        self.steps = 0;
        self.tell(if self.held {
            "/tick freeze on"
        } else {
            "/tick freeze off"
        });
    }

    /// 走一步；时间还在走时先停住。
    pub fn step(&mut self) {
        if self.held {
            self.steps += 1;
            self.tell("/tick step");
        } else {
            self.toggle();
        }
    }

    fn tell(&mut self, line: &'static str) {
        if self.hosted {
            self.lines.push(line);
        }
    }

    /// 取走要发给服务端的指令。
    pub fn take_lines(&mut self) -> Vec<&'static str> {
        std::mem::take(&mut self.lines)
    }

    /// 这一帧该给游戏多长时间。每帧至多走一步，连按几下就分几帧走完。
    pub fn dt(&mut self, real: f32) -> f32 {
        if !self.held {
            return real;
        }
        if self.steps == 0 {
            return 0.;
        }
        self.steps -= 1;
        STEP
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn held_time_only_moves_by_requested_steps() {
        let mut t = TimeHold::default();
        assert_eq!(t.dt(0.016), 0.016);
        t.step();
        assert!(t.held(), "时间在走时，走一步先停住");
        assert_eq!(t.dt(0.016), 0.);
        t.step();
        t.step();
        assert_eq!([t.dt(9.), t.dt(9.), t.dt(9.)], [STEP, STEP, 0.]);
        t.step();
        t.toggle();
        assert_eq!(t.dt(0.016), 0.016);
        t.toggle();
        assert_eq!(t.dt(0.016), 0., "继续以后不补走旧的步数");
    }

    #[test]
    fn a_hosted_world_is_told_the_same_things() {
        let mut t = TimeHold::default();
        t.toggle();
        assert!(t.take_lines().is_empty(), "旧单机不发指令");
        t.toggle();
        t.hosted = true;
        t.step();
        t.step();
        t.toggle();
        assert_eq!(
            t.take_lines(),
            ["/tick freeze on", "/tick step", "/tick freeze off"]
        );
    }

    /// 真的世界：停住时游戏时刻不变，走几步就前进几个 50 毫秒。
    /// 留在旧单机局：远程客户端的 `global_time_ms` 不随服务端的拍子走（测得一直是 0），搬不过去。
    #[test]
    fn a_held_world_keeps_its_clock() {
        let (_, mut game, _) = super::super::tests_rig::local_rig();
        let input = mw_player::FrameInput::default();
        let mut t = TimeHold::default();
        t.toggle();
        let start = game.global_time_ms();
        for _ in 0..5 {
            game.frame(&input, t.dt(0.016));
        }
        assert_eq!(game.global_time_ms(), start);
        for _ in 0..4 {
            t.step();
            game.frame(&input, t.dt(0.016));
        }
        assert_eq!(game.global_time_ms(), start + 200);
    }
}
