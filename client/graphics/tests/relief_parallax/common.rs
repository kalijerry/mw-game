//! 视差参考实现共用的高度图、常数读取与命中结构。
pub const RELIEF_WGSL: &str = include_str!("../../src/voxel/shaders/top/relief.wgsl");
pub const SMOOTH_WGSL: &str = include_str!("../../src/voxel/shaders/top/relief_smooth.wgsl");

pub fn wgsl_const(src: &str, name: &str) -> f32 {
    let prefix = format!("const {name} = ");
    let line = src
        .lines()
        .find(|l| l.starts_with(&prefix))
        .unwrap_or_else(|| panic!("missing const {name}"));
    let raw = line[prefix.len()..].split(';').next().unwrap().trim();
    raw.parse()
        .unwrap_or_else(|_| panic!("bad float {name}: {raw}"))
}

pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

#[derive(Clone)]
pub struct HeightMips(pub Vec<(i32, Vec<f32>)>);

impl HeightMips {
    pub fn from_bytes(side: i32, data: Vec<u8>) -> Self {
        let mut cur: Vec<f32> = data.into_iter().map(|v| f32::from(v) / 255.).collect();
        let mut levels = vec![(side, cur.clone())];
        let mut n = side;
        while n > 1 {
            let half = n / 2;
            let next: Vec<f32> = (0..half * half)
                .map(|i| {
                    let (x, y) = (2 * (i % half), 2 * (i / half));
                    let at = |dx, dy| cur[((y + dy) * n + x + dx) as usize];
                    (at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1)) * 0.25
                })
                .collect();
            levels.push((half, next.clone()));
            cur = next;
            n = half;
        }
        Self(levels)
    }

    pub fn pixel_depth(&self, cx: i32, cy: i32, depth: f32) -> f32 {
        let (side, data) = &self.0[0];
        let h = data[(cy.rem_euclid(*side) * *side + cx.rem_euclid(*side)) as usize];
        if h == 0. {
            0.
        } else {
            (1. - h) * depth
        }
    }

    fn linear_depth(&self, u: f32, v: f32, level: i32, depth: f32) -> f32 {
        let (side, data) = &self.0[level as usize];
        let (fx, fy) = (u * *side as f32 - 0.5, v * *side as f32 - 0.5);
        let (x0, y0) = (fx.floor() as i32, fy.floor() as i32);
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let at =
            |x: i32, y: i32| data[(y.rem_euclid(*side) * *side + x.rem_euclid(*side)) as usize];
        let top = at(x0, y0) * (1. - tx) + at(x0 + 1, y0) * tx;
        let bot = at(x0, y0 + 1) * (1. - tx) + at(x0 + 1, y0 + 1) * tx;
        (1. - (top * (1. - ty) + bot * ty)) * depth
    }

    pub fn smooth_depth(&self, u: f32, v: f32, lod: f32, depth: f32) -> f32 {
        let most = (self.0.len() - 1) as i32;
        let lod = lod.clamp(0., most as f32);
        let l0 = lod.floor() as i32;
        let l1 = (l0 + 1).min(most);
        let f = lod - l0 as f32;
        let h0 = self.linear_depth(u, v, l0, depth);
        if f == 0. || l0 == l1 {
            h0
        } else {
            h0 * (1. - f) + self.linear_depth(u, v, l1, depth) * f
        }
    }

    pub fn level_for(&self, wide: f32, finest: i32) -> f32 {
        let most = (self.0.len() - 1) as f32;
        (wide * self.0[0].0 as f32)
            .max(1.)
            .log2()
            .clamp(finest as f32, most)
    }
}

pub struct Hit {
    pub uv: [f32; 2],
    pub wall: [f32; 2],
    pub deep: f32,
    pub reads: usize,
}
