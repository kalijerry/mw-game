//! 单调三次 Hermite 曲线。分段缓存在常量缓冲里，运行时每通道只需选段、求值。
pub(super) fn coefficients(mut points: [i16; 7]) -> [[f32; 4]; 6] {
    let mut floor = 0;
    for v in &mut points {
        *v = (*v).clamp(floor, 100);
        floor = *v;
    }
    let y = points.map(|v| f32::from(v) / 100.);
    let h = [0.10, 0.15, 0.25, 0.25, 0.15, 0.10];
    let secant = |k: usize| (y[k + 1] - y[k]) / h[k];
    // 两端取单侧斜率，内部取相邻割线的加权调和平均；平台两侧导数为零。
    let slope = |i: usize| {
        if i == 0 {
            return secant(0);
        }
        if i == 6 {
            return secant(5);
        }
        let (a, b) = (secant(i - 1), secant(i));
        if a == 0. || b == 0. {
            return 0.;
        }
        let (wa, wb) = (h[i - 1] + 2. * h[i], 2. * h[i - 1] + h[i]);
        (wa + wb) / (wa / a + wb / b)
    };
    std::array::from_fn(|i| {
        let dy = y[i + 1] - y[i];
        let a = h[i] * slope(i);
        let b = h[i] * slope(i + 1);
        [a + b - 2. * dy, 3. * dy - 2. * a - b, a, y[i]]
    })
}
