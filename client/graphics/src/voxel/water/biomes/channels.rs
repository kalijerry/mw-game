//! 以露天水面在邻域里的长宽分布识别静水河道。只在影视水面且水域图失效时计算。
//! 将二阶矩分成横纵两趟，相邻窗口共享行矩；每列只需两次七格遍历。
use super::super::seas::{Sums, EDGE, SPAN, WIDE};

pub(in crate::voxel::water) fn fill(rows: &[[Sums; WIDE]], map: &mut [[u8; EDGE]; EDGE]) {
    let mut bands = [[[0.; 3]; EDGE]; SPAN];
    for (z, row) in rows.iter().enumerate() {
        let band = &mut bands[z % SPAN];
        if row.iter().all(|s| s[1] == 0.) {
            band.fill([0.; 3]);
        } else {
            for (out, window) in band.iter_mut().zip(row.windows(SPAN)) {
                *out = [0.; 3];
                for (x, sample) in window.iter().enumerate() {
                    let t = x as f32 - (SPAN / 2) as f32;
                    let a = sample[1];
                    out[0] += a;
                    out[1] += a * t;
                    out[2] += a * t * t;
                }
            }
        }
        if z + 1 < SPAN {
            continue;
        }
        let top = z + 1 - SPAN;
        for (x, target) in map[top].iter_mut().enumerate() {
            let mut sum = [0.; 6];
            for j in 0..SPAN {
                let [a, u, uu] = bands[(top + j) % SPAN][x];
                let v = j as f32 - (SPAN / 2) as f32;
                sum[0] += a;
                sum[1] += u;
                sum[2] += a * v;
                sum[3] += uu;
                sum[4] += a * v * v;
                sum[5] += u * v;
            }
            *target = (river_share(sum) * 255.).round() as u8;
        }
    }
}

fn river_share([a, x, z, xx, zz, xz]: [f32; 6]) -> f32 {
    if a < 0.25 {
        return 0.;
    }
    let xx = xx - x * x / a;
    let zz = zz - z * z / a;
    let xz = xz - x * z / a;
    // 协方差两特征值之差与和的比值平方，无需解特征向量，对斜向河道同样有效。
    let trace = (xx + zz).max(0.001);
    let anisotropy = ((xx - zz).powi(2) + 4. * xz * xz) / (trace * trace);
    // 一两列宽的小池即使很扁也没有足够的延伸长度。
    let reach = (trace / a - 1.).clamp(0., 1.);
    let f = ((anisotropy - 0.08) / 0.29).clamp(0., 1.);
    f * f * (3. - 2. * f) * reach
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(wet: impl Fn(isize, isize) -> bool) -> u8 {
        let mut rows = vec![[[0.; 6]; WIDE]; WIDE];
        let mid = (WIDE / 2) as isize;
        for (z, row) in rows.iter_mut().enumerate() {
            for (x, s) in row.iter_mut().enumerate() {
                s[1] = if wet(x as isize - mid, z as isize - mid) {
                    1.
                } else {
                    0.
                };
            }
        }
        let mut map = [[0; EDGE]; EDGE];
        fill(&rows, &mut map);
        map[EDGE / 2][EDGE / 2]
    }

    #[test]
    fn still_rivers_extend_further_than_ponds() {
        assert_eq!(at(|_, _| false), 0);
        assert_eq!(at(|_, _| true), 0);
        assert_eq!(at(|x, z| x * x + z * z <= 5), 0);
        assert_eq!(at(|x, z| x == 0 && z.abs() < 2), 0);
        assert_eq!(at(|x, _| x.abs() < 2), 255);
        assert_eq!(at(|x, z| (x - z).abs() <= 1), 255);
    }
}
