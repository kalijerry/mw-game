//! 从 `chip` 拆出：`is_idle`、`run`、`step` 等。

use super::*;

impl Chip {
    /// 输入不变的话，再推进多少步都一样。
    pub fn is_idle(&self) -> bool {
        self.still >= SETTLED
    }

    /// 推进 `steps` 步，返回实际算了几步。
    pub fn run(&mut self, steps: u32) -> u32 {
        for done in 0..steps {
            if self.is_idle() {
                return done;
            }
            self.step();
        }
        steps
    }

    pub(super) fn step(&mut self) {
        let d = &*self.design;
        let first = 1 + d.inputs;
        let (fixed, joined) = self.value.split_at_mut(first + d.gates());
        for (v, p) in fixed[first..].iter_mut().zip(&self.pipe) {
            *v = *p as u8 & 15;
        }
        for (v, range) in joined.iter_mut().zip(&d.joins) {
            let by = &d.drivers[range.clone()];
            *v = by.iter().fold(0, |m, &r| m.max(fixed[r as usize]));
        }
        let mut moved = false;
        for (op, range) in &d.runs {
            let at = range.clone();
            let (value, wiring, delay) = (&self.value, &d.wiring[at.clone()], &d.delay[at.clone()]);
            let (goal, pipe) = (&mut self.goal[at.clone()], &mut self.pipe[at]);
            // 每种运算各编译一份循环，不必逐个元件判断种类。
            macro_rules! sweep {
                ($($op:ident),*) => { match op {
                    $(Op::$op => sweep(value, wiring, delay, goal, pipe, |a, l, r, h| Op::$op.eval(a, l, r, h)),)*
                } };
            }
            moved |= sweep!(Pass, Not, And, Xor, Compare, Subtract, Latch);
        }
        self.still = if moved { 0 } else { self.still + 1 };
    }

    /// 编码运行状态，不含图纸。
    pub fn save(&self) -> Vec<u8> {
        let first = 1 + self.design.inputs;
        let mut out = vec![self.still];
        out.extend(&self.value[1..first]);
        for (i, goal) in self.goal.iter().enumerate() {
            out.push((self.value[first + i] << 4) | goal);
            out.extend(self.pipe[i].to_le_bytes());
        }
        out
    }

    /// 按同一张图纸还原 [`Chip::save`] 的状态。
    pub fn load(design: Arc<Design>, bytes: &[u8]) -> Result<Self, String> {
        let mut me = Self::new(design);
        let (inputs, gates) = (me.design.inputs, me.design.gates());
        if bytes.len() != 1 + inputs + gates * 5 || bytes[0] > SETTLED {
            return Err("芯片状态与图纸对不上".into());
        }
        me.still = bytes[0];
        let (levels, rest) = bytes[1..].split_at(inputs);
        if levels.iter().any(|&v| v > MAX_LEVEL) {
            return Err("芯片输入强度越界".into());
        }
        me.value[1..=inputs].copy_from_slice(levels);
        for (i, b) in rest.chunks_exact(5).enumerate() {
            me.value[1 + inputs + i] = b[0] >> 4;
            me.goal[i] = b[0] & 15;
            me.pipe[i] = u32::from_le_bytes([b[1], b[2], b[3], b[4]]);
            let bits = 4 * u32::from(me.design.delay[i]);
            if me.pipe[i].checked_shr(bits).unwrap_or(0) != 0 {
                return Err("芯片延时超出上限".into());
            }
        }
        let fixed = 1 + inputs + gates;
        for (k, range) in me.design.joins.iter().enumerate() {
            let by = &me.design.drivers[range.clone()];
            me.value[fixed + k] = by.iter().fold(0, |m, &r| m.max(me.value[r as usize]));
        }
        Ok(me)
    }
}
