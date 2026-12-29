//! 与 `top/relief.wgsl` 同式的像素级步进与自阴影参考实现。
use crate::common::{wgsl_const, HeightMips, Hit, RELIEF_WGSL};

struct GridRay {
    cell: [i32; 2],
    turn: [i32; 2],
    pace: [f32; 2],
    next: [f32; 2],
    corner: f32,
}

impl GridRay {
    fn new(uv: [f32; 2], slope: [f32; 2], size: f32) -> Self {
        let start = [uv[0] * size, uv[1] * size];
        let cell = [start[0].floor() as i32, start[1].floor() as i32];
        let turn = [0, 1].map(|i| if slope[i] >= 0. { 1 } else { -1 });
        let pace = [0, 1].map(|i| 1. / slope[i].abs().max(1e-5));
        let next = [0, 1].map(|i| {
            let frac = if slope[i] >= 0. {
                start[i].floor() + 1. - start[i]
            } else {
                start[i] - start[i].floor()
            };
            frac * pace[i]
        });
        Self {
            cell,
            turn,
            pace,
            next,
            corner: 1e-4 * pace[0].min(pace[1]),
        }
    }

    fn step(&mut self) -> [f32; 2] {
        let crossed = [
            self.next[0] <= self.next[1] + self.corner,
            self.next[1] <= self.next[0] + self.corner,
        ];
        for (i, &hit) in crossed.iter().enumerate() {
            if hit {
                self.cell[i] += self.turn[i];
                self.next[i] += self.pace[i];
            }
        }
        [0, 1].map(|i| if crossed[i] { -self.turn[i] as f32 } else { 0. })
    }
}

pub fn sink_ref(mips: &HeightMips, uv: [f32; 2], d: [f32; 3], shrink: f32) -> Hit {
    let depth = wgsl_const(RELIEF_WGSL, "RELIEF_DEPTH");
    let max_steps = wgsl_const(RELIEF_WGSL, "RELIEF_STEPS") as usize;
    let size = mips.0[0].0 as f32;
    let denom = (-d[2]).max(0.05);
    let go = [d[0] / denom * size, d[1] / denom * size];
    let mut ray = GridRay::new(uv, go, size);
    let (mut z, mut wall, mut landed, mut reads) = (0., [0., 0.], false, 0);
    for _ in 0..max_steps {
        reads += 1;
        let ground_depth = mips.pixel_depth(ray.cell[0], ray.cell[1], depth) * shrink;
        if z > ground_depth + 1e-5 {
            landed = true;
            break;
        }
        wall = [0., 0.];
        let leave = ray.next[0].min(ray.next[1]);
        if leave >= ground_depth {
            z = ground_depth;
            landed = true;
            break;
        }
        z = leave;
        wall = ray.step();
    }
    if !landed {
        wall = [0., 0.];
    }
    let start = [uv[0] * size, uv[1] * size];
    let p = [0, 1].map(|i| {
        (start[i] + go[i] * z).clamp(ray.cell[i] as f32 + 0.02, ray.cell[i] as f32 + 0.98) / size
    });
    Hit {
        uv: p,
        wall,
        deep: z,
        reads,
    }
}

pub fn relief_sun_ref(mips: &HeightMips, base: &Hit, l: [f32; 3], shrink: f32) -> (f32, usize) {
    if l[2] <= 0.01 || base.deep <= 0.008 {
        return (1., 0);
    }
    let depth = wgsl_const(RELIEF_WGSL, "RELIEF_DEPTH");
    let max_steps = wgsl_const(RELIEF_WGSL, "RELIEF_SUN_STEPS") as usize;
    let size = mips.0[0].0 as f32;
    let go = [l[0] / l[2] * size, l[1] / l[2] * size];
    let start_uv = [0, 1].map(|i| base.uv[i] + base.wall[i] * 0.03 / size);
    let mut ray = GridRay::new(start_uv, go, size);
    let mut reads = 0;
    for _ in 0..max_steps {
        let z = base.deep - ray.next[0].min(ray.next[1]);
        if z <= 0. {
            return (1., reads);
        }
        ray.step();
        reads += 1;
        if z > mips.pixel_depth(ray.cell[0], ray.cell[1], depth) * shrink + 1e-4 {
            return (0., reads);
        }
    }
    (1., reads)
}
