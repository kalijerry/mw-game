//! 一条直线路线的勘测记录：哪几格见过、哪几格是实心的。

/// 按路线上的序号记两张位图。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Survey {
    pub(super) steps: usize,
    pub(super) seen: Vec<u8>,
    pub(super) solid: Vec<u8>,
}

impl Survey {
    pub(super) fn new(steps: usize) -> Self {
        let bytes = steps.div_ceil(8);
        Self {
            steps,
            seen: vec![0; bytes],
            solid: vec![0; bytes],
        }
    }

    pub(super) fn seen(&self, i: usize) -> bool {
        self.seen
            .get(i / 8)
            .is_some_and(|b| b & (1 << (i % 8)) != 0)
    }

    pub(super) fn record(&mut self, i: usize, solid: bool) {
        if i >= self.steps {
            return;
        }
        let bit = 1 << (i % 8);
        self.seen[i / 8] |= bit;
        if solid {
            self.solid[i / 8] |= bit;
        } else {
            self.solid[i / 8] &= !bit;
        }
    }

    pub(super) fn unsurveyed(&self) -> u32 {
        let seen: u32 = self.seen.iter().map(|b| b.count_ones()).sum();
        self.steps as u32 - seen
    }

    /// 全部见过才给出挡着几格。
    pub(super) fn blocked(&self) -> Option<u32> {
        (self.unsurveyed() == 0).then(|| self.solid.iter().map(|b| b.count_ones()).sum())
    }
}
