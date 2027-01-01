//! 在世界格网上交替平移整行与整列。每步都是整数双射，不会折叠大陆、剖开水系或复制岛屿。
//! 先在整张图上变换再确定区域，陆架、山谷、河道和概览始终使用同一坐标。

use super::{hash2_versioned, Coord, Key};

#[derive(Clone, Debug)]
pub(super) struct Warp {
    seed: i64,
    waves: [Wave; 6],
}

#[derive(Clone, Debug)]
struct Wave {
    layer: u32,
    period: Coord,
    amplitude: Coord,
    anchor: Coord,
}

impl Wave {
    fn sample(&self, seed: i64, v: i128) -> Coord {
        // 中间平移可跨过世界坐标的两个端点，拆分到局部后再转回 Coord。
        let span = i128::from(self.period);
        let phase = v + span * 3 / 8;
        let ix = phase.div_euclid(span) as Coord;
        let value = |k| (hash2_versioned(3, seed, self.layer, k, 0) >> 47) as Coord - 65536;
        let t = phase.rem_euclid(span) as Coord * 65536 / self.period;
        let w = (t * t * (196608 - 2 * t)) >> 32;
        let a = value(ix);
        let n = a + (((value(ix + 1) - a) * w) >> 16);
        n * self.amplitude / 65536
    }
}

impl Warp {
    pub(super) fn new(seed: i64, span: Coord, strength: u32) -> Self {
        // 长波决定大陆的间距与走向，短波切出海岬。零点锚定在原有出生低地。
        let bands = [(129, 34), (37, 6), (111, 30), (29, 5), (73, 17), (19, 3)];
        let waves = std::array::from_fn(|i| {
            let (length, scale) = bands[i];
            let mut wave = Wave {
                layer: 0x1180 + i as u32,
                period: span * length / 100,
                amplitude: span * scale * Coord::from(strength) / 10000,
                anchor: 0,
            };
            wave.anchor = wave.sample(seed, 0);
            wave
        });
        Self { seed, waves }
    }

    fn shift(&self, axis: usize, v: i128) -> i128 {
        let delta = |w: &Wave| w.sample(self.seed, v) - w.anchor;
        i128::from(delta(&self.waves[axis]) + delta(&self.waves[axis + 1]))
    }

    fn forward(&self, x: i128, z: i128) -> [i128; 2] {
        let u = x + self.shift(0, z);
        let v = z + self.shift(2, u);
        [u + self.shift(4, v), v]
    }

    pub(super) fn locate(&self, x: Coord, z: Coord, offset: Coord, span: Coord) -> (Key, Key) {
        let [u, v] = self.forward(x.into(), z.into());
        let split = |p: i128| {
            (
                (p.div_euclid(span.into())) as Coord,
                p.rem_euclid(span.into()) as Coord - span / 2,
            )
        };
        let (a, x) = split(u + i128::from(offset));
        let (b, z) = split(v + i128::from(span / 2));
        ([a, b], [x, z])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_integer_column_has_one_preimage_even_at_the_limits() {
        let w = Warp::new(42, 8192, 90);
        assert_eq!(w.forward(0, 0), [0, 0]);
        for x in [Coord::MIN, -8193, -16, 17, 1_i64 << 55, Coord::MAX] {
            for z in [Coord::MIN, 0, 8191, Coord::MAX] {
                let [u, v] = w.forward(x.into(), z.into());
                let a = u - w.shift(4, v);
                let b = v - w.shift(2, a);
                assert_eq!([a - w.shift(0, b), b], [i128::from(x), i128::from(z)]);
            }
        }
    }
}
