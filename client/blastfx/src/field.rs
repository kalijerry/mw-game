//! 烟火场：粗网格上的热气流。速度、温度、烟和尘跟着气流走，碰到方块会绕开。
use glam::{IVec3, Vec3};
use rayon::prelude::*;

/// 三个方向各多少格。
pub const SIZE: [usize; 3] = [96, 80, 96];
pub const NX: usize = SIZE[0];
pub const NY: usize = SIZE[1];
pub const NZ: usize = SIZE[2];
pub const CELLS: usize = NX * NY * NZ;
const SLAB: usize = NX * NY;

/// 快慢和多少，单位是方块和秒。
#[derive(Clone, Copy, Debug)]
pub struct Tuning {
    /// 一个炸药胀出多少立方格的热气。
    pub gas: f32,
    /// 胀开持续的秒数。
    pub burst: f32,
    /// 火每秒冷下去的比例。
    pub cool: f32,
    /// 余温每秒散掉的比例，管烟柱能升多高。
    pub fade_warm: f32,
    pub rise: f32,
    /// 火舌冲出去多快。
    pub jet: f32,
    /// 烟每秒散掉的比例。
    pub thin: f32,
    pub swirl: f32,
    pub drag: f32,
    pub wind: Vec3,
    /// 起爆那一格最多胀多快（每秒几倍）。
    pub cap: f32,
    pub sun: Vec3,
}

pub fn at(x: usize, y: usize, z: usize) -> usize {
    x + NX * (y + NY * z)
}

pub type Quad = [f32; 4];

pub struct Field {
    /// 最小角的世界坐标和每格边长。
    pub origin: Vec3,
    pub cell: f32,
    pub tune: Tuning,
    pub vel: Vec<Quad>,
    /// 火温、烟、尘、余温。
    pub mat: Vec<Quad>,
    pub solid: Vec<bool>,
    /// 往外胀的速率，每秒。
    push: Vec<f32>,
    /// 四周有几面通气，取倒数；方块里是 0。
    open: Vec<f32>,
    span: Span,
    p: Vec<f32>,
    p2: Vec<f32>,
    div: Vec<f32>,
    tmp: Vec<Quad>,
    tmp2: Vec<Quad>,
    pub time: f32,
}

fn mix4(a: Quad, b: Quad, t: f32) -> Quad {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// 三线性取样，`q` 以格子中心为整数；超出边缘取边上的。
#[inline]
pub fn sample(f: &[Quad], q: Vec3) -> Quad {
    let hi = Vec3::new(NX as f32 - 1.001, NY as f32 - 1.001, NZ as f32 - 1.001);
    let q = q.clamp(Vec3::ZERO, hi);
    let (x, y, z) = (q.x as usize, q.y as usize, q.z as usize);
    let (fx, fy, fz) = (q.x - x as f32, q.y - y as f32, q.z - z as f32);
    let i = at(x, y, z);
    let row = |i: usize| mix4(f[i], f[i + 1], fx);
    let sheet = |i: usize| mix4(row(i), row(i + NX), fy);
    mix4(sheet(i), sheet(i + SLAB), fz)
}

fn v3(q: Quad) -> Vec3 {
    Vec3::new(q[0], q[1], q[2])
}

/// 有动静的范围，含头不含尾；外面的格子全是零，不算。
type Span = [[usize; 2]; 3];

fn each<T: Send>(s: Span, out: &mut [T], f: impl Fn(usize, usize, usize, usize, &mut T) + Sync) {
    let [a, b] = s[2];
    out[a * SLAB..b * SLAB].par_chunks_mut(SLAB).enumerate().for_each(|(z, slab)| {
        let z = z + a;
        for y in s[1][0]..s[1][1] {
            for x in s[0][0]..s[0][1] {
                let k = x + NX * y;
                f(x, y, z, k + z * SLAB, &mut slab[k]);
            }
        }
    });
}

impl Field {
    pub fn new(origin: Vec3, cell: f32, tune: Tuning) -> Self {
        let quads = || vec![[0.; 4]; CELLS];
        let ones = || vec![0.; CELLS];
        Self {
            origin,
            cell,
            tune,
            vel: quads(),
            mat: quads(),
            solid: vec![false; CELLS],
            push: ones(),
            open: ones(),
            span: [[0, 0]; 3],
            p: ones(),
            p2: ones(),
            div: ones(),
            tmp: quads(),
            tmp2: quads(),
            time: 0.,
        }
    }

    pub fn centre(&self, x: usize, y: usize, z: usize) -> Vec3 {
        self.origin + (Vec3::new(x as f32, y as f32, z as f32) + 0.5) * self.cell
    }

    /// 哪些格子被方块占着。
    pub fn block(&mut self, solid: impl Fn(IVec3) -> bool) {
        for z in 0..NZ {
            for y in 0..NY {
                for x in 0..NX {
                    let p = self.centre(x, y, z).floor().as_ivec3();
                    self.solid[at(x, y, z)] = solid(p);
                }
            }
        }
        for z in 0..NZ {
            for y in 0..NY {
                for x in 0..NX {
                    let i = at(x, y, z);
                    let shut = |inside: bool, d: isize| {
                        inside && self.solid[(i as isize + d) as usize]
                    };
                    let (a, b) = (NX as isize, SLAB as isize);
                    let n = [
                        shut(x > 0, -1),
                        shut(x + 1 < NX, 1),
                        y == 0 || shut(true, -a),
                        shut(y + 1 < NY, a),
                        shut(z > 0, -b),
                        shut(z + 1 < NZ, b),
                    ];
                    let n = n.iter().filter(|v| !**v).count();
                    self.open[i] = if self.solid[i] || n == 0 { 0. } else { 1. / n as f32 };
                }
            }
        }
    }


    fn ball(&self, middle: Vec3, r: f32) -> Vec<(usize, f32, Vec3)> {
        let q = (middle - self.origin) / self.cell - 0.5;
        let k = r / self.cell;
        let mut out = Vec::new();
        let lo = (q - k).floor().max(Vec3::ZERO).as_ivec3();
        let hi = (q + k).ceil().as_ivec3();
        for z in lo.z..=hi.z.min(NZ as i32 - 1) {
            for y in lo.y..=hi.y.min(NY as i32 - 1) {
                for x in lo.x..=hi.x.min(NX as i32 - 1) {
                    let away = Vec3::new(x as f32, y as f32, z as f32) - q;
                    let d = away.length() / k.max(0.01);
                    let i = at(x as usize, y as usize, z as usize);
                    if d <= 1. && !self.solid[i] {
                        out.push((i, d, away.normalize_or_zero()));
                    }
                }
            }
        }
        out
    }

    /// 在 `middle` 起爆 `charges` 个。先把炸开的格子从 [`Self::block`] 里去掉。
    pub fn detonate(&mut self, middle: Vec3, charges: f32) {
        let r = (0.55 * charges.cbrt()).max(0.9).max(1.8 * self.cell);
        let cells = self.ball(middle, r);
        if cells.is_empty() {
            return;
        }
        let weight: f32 = cells.iter().map(|c| 1.2 - c.1).sum();
        let volume = weight * self.cell.powi(3);
        let rate = self.tune.gas * charges / self.tune.burst / volume;
        // 各个方向胀得不一样快，火球才不是一个正圆。
        let turn = middle.dot(Vec3::new(12.9, 7.8, 3.7));
        let uneven = |out: Vec3| {
            let a = (out.x * 3.1 + turn).sin() * (out.z * 2.7 + turn * 1.7).sin();
            let b = (out.y * 4.3 + out.x * 2. + turn * 0.6).sin();
            (1. + 0.55 * a + 0.35 * b).max(0.15)
        };
        for (i, d, out) in cells {
            self.push[i] = (self.push[i] + rate * (1.2 - d) * uneven(out)).min(self.tune.cap);
            let m = &mut self.mat[i];
            m[0] = m[0].max(1.25);
            m[1] = (m[1] + 0.8).min(1.6);
            m[3] = m[3].max(1.);
        }
        // 几股火舌先冲出去，拖出不规则的边。
        for k in 0..7 {
            let a = turn * 5.3 + k as f32 * 2.399;
            let up = 0.05 + 0.85 * ((turn * 3.1 + k as f32 * 1.71).sin() * 0.5 + 0.5);
            let out = Vec3::new(a.cos(), up, a.sin()).normalize();
            let fast = self.tune.jet * (0.6 + 0.8 * ((a * 7.7).sin() * 0.5 + 0.5));
            for (i, d, _) in self.ball(middle + out * r * 0.8, (r * 0.5).max(1.5 * self.cell)) {
                let v = &mut self.vel[i];
                let add = out * fast * (1. - d * 0.6);
                (v[0], v[1], v[2]) = (v[0] + add.x, v[1] + add.y, v[2] + add.z);
                self.mat[i][0] = 1.25;
                self.mat[i][1] = self.mat[i][1].max(0.9);
            }
        }
    }

    /// 地面上 `r` 格内扬起尘，往外推。
    pub fn kick_dust(&mut self, middle: Vec3, r: f32, amount: f32, speed: f32) {
        for (i, d, out) in self.ball(middle, r) {
            let row = i % SLAB / NX;
            let below = (1..=5).any(|k| row >= k && self.solid[i - NX * k]);
            if !below {
                continue;
            }
            // 一簇一簇地扬起来，不是一个整齐的圈。
            let q = self.centre(i % NX, row, i / SLAB) / r * 9.;
            let lump = (q.x + (q.z * 1.3).sin()).sin() * (q.z + (q.x * 0.9).cos()).cos();
            let k = (1. - d * d) * (0.65 + 0.5 * lump);
            let m = &mut self.mat[i];
            m[2] = (m[2] + amount * k).min(1.4);
            let v = &mut self.vel[i];
            let flat = Vec3::new(out.x, 0.3, out.z) * speed * k;
            v[0] += flat.x;
            v[1] += flat.y;
            v[2] += flat.z;
        }
    }

    /// 飞过的碎块留下一点烟和火。
    pub fn trail(&mut self, p: Vec3, soot: f32, heat: f32) {
        let q = ((p - self.origin) / self.cell).floor().as_ivec3();
        let ok = q.cmpge(IVec3::ZERO).all()
            && q.cmplt(IVec3::new(NX as i32, NY as i32, NZ as i32)).all();
        if ok {
            let m = &mut self.mat[at(q.x as usize, q.y as usize, q.z as usize)];
            m[1] = (m[1] + soot).min(1.);
            m[0] = m[0].max(heat);
        }
    }

    /// 推进 `dt` 秒；气流快时自动分成几小步。返回分了几步。
    pub fn step(&mut self, dt: f32) -> u32 {
        let top = self.vel.par_iter().map(|v| v3(*v).length_squared()).reduce(|| 0., f32::max);
        let hot = self.push.par_iter().copied().reduce(|| 0., f32::max);
        let reach = top.sqrt() * dt / self.cell;
        let n = ((reach / 5.).ceil() as u32).clamp(1, 4).max(if hot > 5. { 3 } else { 1 });
        for _ in 0..n {
            self.once(dt / n as f32);
        }
        self.time += dt;
        n
    }

    /// 找出有动静的范围，四周多留几格。
    fn survey(&self) -> Span {
        const SPARE: usize = 10;
        let empty = [[usize::MAX, 0]; 3];
        let join = |a: Span, b: Span| std::array::from_fn(|i| [a[i][0].min(b[i][0]), a[i][1].max(b[i][1])]);
        let s = (0..NZ).into_par_iter().map(|z| {
            let mut s = empty;
            for y in 0..NY {
                for x in 0..NX {
                    let i = at(x, y, z);
                    let (m, v) = (&self.mat[i], &self.vel[i]);
                    let stir = m[0] + m[1] + m[2] + m[3] > 0.01
                        || self.push[i] > 0.
                        || v3(*v).length_squared() > 1. * self.cell;
                    if stir {
                        for (k, c) in [x, y, z].into_iter().enumerate() {
                            s[k] = [s[k][0].min(c), s[k][1].max(c + 1)];
                        }
                    }
                }
            }
            s
        });
        let s = s.reduce(|| empty, join);
        if s[0][1] == 0 {
            return [[0, 0]; 3];
        }
        std::array::from_fn(|i| [s[i][0].saturating_sub(SPARE), (s[i][1] + SPARE).min(SIZE[i])])
    }

    fn once(&mut self, dt: f32) {
        // 只扩不缩：两份缓冲来回换，缩小以后外面会留着旧数据。
        let new = self.survey();
        if self.span[0][1] == 0 {
            self.span = new;
        } else if new[0][1] > 0 {
            let old = self.span;
            self.span = std::array::from_fn(|i| [old[i][0].min(new[i][0]), old[i][1].max(new[i][1])]);
        }
        let span = self.span;
        if span[0][1] == 0 {
            return;
        }
        let (t, h) = (self.tune, self.cell);
        self.forces(dt);
        self.project();
        // 跟着气流走。速度用一遍，火烟尘再补一遍误差，边缘不糊。
        let (vel, mat, solid) = (&self.vel, &self.mat, &self.solid);
        let back = |x: usize, y: usize, z: usize, i: usize| {
            let q = Vec3::new(x as f32, y as f32, z as f32);
            let v = v3(vel[i]) + t.wind;
            let half = q - v * (0.5 * dt / h);
            let v = v3(sample(vel, half)) + t.wind;
            (q - v * (dt / h), q + v * (dt / h))
        };
        each(span, &mut self.tmp, |x, y, z, i, o| {
            *o = if solid[i] { [0.; 4] } else { sample(mat, back(x, y, z, i).0) };
        });
        let first = &self.tmp;
        each(span, &mut self.tmp2, |x, y, z, i, o| {
            if solid[i] || (first[i][1] + first[i][2] + first[i][3] + mat[i][1] + mat[i][2] + mat[i][3]) < 1e-4 {
                *o = [0.; 4];
                return;
            }
            let (from, to) = back(x, y, z, i);
            let again = sample(first, to);
            let c = from.clamp(Vec3::ZERO, Vec3::new(NX as f32 - 2., NY as f32 - 2., NZ as f32 - 2.));
            let k = at(c.x as usize, c.y as usize, c.z as usize);
            let eight = [k, k + 1, k + NX, k + NX + 1, k + SLAB, k + SLAB + 1, k + SLAB + NX, k + SLAB + NX + 1];
            for c in 0..4 {
                let lo = eight.iter().map(|&e| mat[e][c]).fold(f32::MAX, f32::min);
                let hi = eight.iter().map(|&e| mat[e][c]).fold(0., f32::max);
                o[c] = (first[i][c] + 0.5 * (mat[i][c] - again[c])).clamp(lo, hi);
            }
            // 靠边的淡出，免得贴着边界堆一堵墙。
            let edge = x.min(NX - 1 - x).min(z.min(NZ - 1 - z)).min(NY - 1 - y) as f32;
            let keep = 1. - 0.25 * (1. - (edge / 6.).min(1.));
            o.iter_mut().for_each(|v| *v *= keep);
        });
        each(span, &mut self.tmp, |x, y, z, i, o| {
            *o = if solid[i] { [0.; 4] } else { sample(vel, back(x, y, z, i).0) };
        });
        std::mem::swap(&mut self.vel, &mut self.tmp);
        std::mem::swap(&mut self.mat, &mut self.tmp2);
        let push = &self.push;
        each(span, &mut self.mat, |_, _, _, i, m| {
            // 还在胀的地方不断冒出新的火。
            let fresh = (push[i] * dt * 1.5).min(1.);
            m[0] += (1.25 - m[0]).max(0.) * fresh;
            m[1] += (1. - m[1]).max(0.) * fresh * 0.8;
            m[3] += (1. - m[3]).max(0.) * fresh;
            m[0] *= (-t.cool * dt).exp();
            m[3] *= (-t.fade_warm * dt).exp();
            m[1] = (m[1] * (-t.thin * dt).exp() - 0.012 * dt).max(0.);
            m[2] = (m[2] * (-t.thin * 3. * dt).exp() - 0.05 * dt).max(0.);
        });
        let calm = (-dt / t.burst).exp();
        self.push.par_iter_mut().for_each(|v| *v = if *v < 0.05 { 0. } else { *v * calm });
    }

    fn forces(&mut self, dt: f32) {
        let (t, h) = (self.tune, self.cell);
        let span = self.span;
        let (vel, mat, solid) = (&self.vel, &self.mat, &self.solid);
        // 旋度，用来把被网格抹掉的小卷补回来。
        each(span, &mut self.tmp, |x, y, z, i, o| {
            *o = [0.; 4];
            if x == 0 || y == 0 || z == 0 || x == NX - 1 || y == NY - 1 || z == NZ - 1 {
                return;
            }
            let (dx, dy, dz) = (
                (v3(vel[i + 1]) - v3(vel[i - 1])) * 0.5,
                (v3(vel[i + NX]) - v3(vel[i - NX])) * 0.5,
                (v3(vel[i + SLAB]) - v3(vel[i - SLAB])) * 0.5,
            );
            let c = Vec3::new(dy.z - dz.y, dz.x - dx.z, dx.y - dy.x);
            *o = [c.x, c.y, c.z, c.length()];
        });
        let curl = &self.tmp;
        each(span, &mut self.tmp2, |x, y, z, i, o| {
            if solid[i] {
                *o = [0.; 4];
                return;
            }
            let mut v = v3(vel[i]);
            let m = mat[i];
            v.y += dt * t.rise * (m[3] - 0.12 * m[1] - 0.12 * m[2]);
            if x > 0 && y > 0 && z > 0 && x < NX - 1 && y < NY - 1 && z < NZ - 1 {
                let g = Vec3::new(
                    curl[i + 1][3] - curl[i - 1][3],
                    curl[i + NX][3] - curl[i - NX][3],
                    curl[i + SLAB][3] - curl[i - SLAB][3],
                );
                let busy = (m[1] + m[2] + m[0]).min(1.);
                v += g.normalize_or_zero().cross(v3(curl[i])) * (t.swirl * dt * busy / h * h.sqrt());
            }
            let slow = t.drag * (1. + v.length() * 0.12);
            v *= (-slow * dt).exp();
            *o = [v.x, v.y, v.z, 0.];
        });
        std::mem::swap(&mut self.vel, &mut self.tmp2);
    }

    /// 让气流除了正在胀的地方都不增不减，也不穿进方块。
    fn project(&mut self) {
        let h = self.cell;
        let span = self.span;
        let (vel, solid, push) = (&self.vel, &self.solid, &self.push);
        let face = |i: usize, j: usize, inside: bool, c: usize| {
            if !inside {
                return vel[i][c];
            }
            if solid[i] || solid[j] {
                0.
            } else {
                0.5 * (vel[i][c] + vel[j][c])
            }
        };
        each(span, &mut self.div, |x, y, z, i, o| {
            if solid[i] {
                *o = 0.;
                return;
            }
            let f = |ok: bool, d: isize, c| face(i, (i as isize + if ok { d } else { 0 }) as usize, ok, c);
            let (n, s) = (NX as isize, SLAB as isize);
            let out = f(x + 1 < NX, 1, 0) - f(x > 0, -1, 0) + f(y + 1 < NY, n, 1)
                - if y > 0 { f(true, -n, 1) } else { 0. }
                + f(z + 1 < NZ, s, 2)
                - f(z > 0, -s, 2);
            *o = (out / h - push[i]) * h * h;
        });
        let (div, open) = (&self.div, &self.open);
        // 场边上一圈当作敞开，压力恒为零。
        let inner: Span = std::array::from_fn(|i| [span[i][0].max(1), span[i][1].min(SIZE[i] - 1)]);
        let (x0, x1) = (inner[0][0], inner[0][1]);
        let relax = |a: &[f32], b: &mut [f32]| {
            let [z0, z1] = inner[2];
            b[z0 * SLAB..z1 * SLAB].par_chunks_mut(SLAB).enumerate().for_each(|(z, slab)| {
                for y in inner[1][0]..inner[1][1] {
                    let i = (z + z0) * SLAB + y * NX + x0;
                    let n = x1 - x0;
                    let row = |d: isize| &a[(i as isize + d) as usize..][..n];
                    let (l, r) = (row(-1), row(1));
                    let (u, d) = (row(NX as isize), row(-(NX as isize)));
                    let (f, k) = (row(SLAB as isize), row(-(SLAB as isize)));
                    let (dv, op) = (&div[i..][..n], &open[i..][..n]);
                    let out = &mut slab[y * NX + x0..][..n];
                    for j in 0..n {
                        out[j] = (l[j] + r[j] + u[j] + d[j] + f[j] + k[j] - dv[j]) * op[j];
                    }
                }
            });
        };
        for _ in 0..12 {
            relax(&self.p, &mut self.p2);
            relax(&self.p2, &mut self.p);
        }
        let p = &self.p;
        let solid = &self.solid;
        each(span, &mut self.vel, |x, y, z, i, v| {
            if solid[i] {
                *v = [0.; 4];
                return;
            }
            let g = |inside: bool, d: isize| {
                if !inside {
                    return 0.;
                }
                let j = (i as isize + d) as usize;
                if solid[j] { p[i] } else { p[j] }
            };
            let (n, s) = (NX as isize, SLAB as isize);
            v[0] -= (g(x + 1 < NX, 1) - g(x > 0, -1)) * 0.5 / h;
            let under = if y > 0 { g(true, -n) } else { p[i] };
            v[1] -= (g(y + 1 < NY, n) - under) * 0.5 / h;
            v[2] -= (g(z + 1 < NZ, s) - g(z > 0, -s)) * 0.5 / h;
        });
    }

    /// 还有没有看得见的东西。
    pub fn busy(&self) -> bool {
        self.mat.par_iter().any(|m| m[0] > 0.1 || m[1] + m[2] > 0.05)
    }
}
