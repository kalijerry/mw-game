//! 场里的光：太阳和天光穿过烟还剩多少，火照亮四周的烟多少，以及几盏代表火光的灯。
use crate::field::{at, Field, CELLS, NX, NY, NZ};
use glam::Vec3;
use rayon::prelude::*;

const SLAB: usize = NX * NY;

/// 送进显卡的两张体积贴图，每格四字节。
pub struct Packed {
    /// 火温、烟、尘、天光。
    pub a: Vec<[u8; 4]>,
    /// 太阳光、火光、方块、空。
    pub b: Vec<[u8; 4]>,
    /// 位置和强度，最多八盏。
    pub lamps: Vec<[f32; 4]>,
}

pub fn heat_light(t: f32) -> f32 {
    let k = ((t - 0.22) / 0.8).clamp(0., 1.);
    k * k
}

impl Field {
    /// 从顶上一层层往下算，`lean` 是每下一层往旁边挪几格。
    fn sweep(&self, lean: [f32; 2], thick: f32, soft: bool) -> Vec<f32> {
        let mut out = vec![1f32; CELLS];
        let long = (1. + lean[0] * lean[0] + lean[1] * lean[1]).sqrt();
        let (nx, nz) = (NX as i32, NZ as i32);
        for y in (0..NY - 1).rev() {
            let layer: Vec<f32> = (0..NX * NZ)
                .into_par_iter()
                .map(|k| {
                    let (x, z) = (k % NX, k / NX);
                    let read = |dx: f32, dz: f32| {
                        let (px, pz) = (x as f32 + lean[0] + dx, z as f32 + lean[1] + dz);
                        let (ix, iz) = (px.floor() as i32, pz.floor() as i32);
                        let (fx, fz) = (px - ix as f32, pz - iz as f32);
                        let one = |x: i32, z: i32| {
                            if x < 0 || z < 0 || x >= nx || z >= nz {
                                return 1.;
                            }
                            let i = at(x as usize, y + 1, z as usize);
                            let m = self.mat[i];
                            out[i] * (-(m[1] + m[2]) * thick * self.cell.sqrt() * long).exp()
                        };
                        let near = one(ix, iz) * (1. - fx) + one(ix + 1, iz) * fx;
                        let far = one(ix, iz + 1) * (1. - fx) + one(ix + 1, iz + 1) * fx;
                        near * (1. - fz) + far * fz
                    };
                    if soft {
                        (read(1.3, 0.) + read(-1.3, 0.) + read(0., 1.3) + read(0., -1.3)) * 0.25
                    } else {
                        read(0., 0.)
                    }
                })
                .collect();
            for z in 0..NZ {
                for x in 0..NX {
                    out[at(x, y, z)] = layer[x + NX * z];
                }
            }
        }
        out
    }

    /// 火光往四周散开。
    fn glow(&self) -> Vec<f32> {
        let mut g: Vec<f32> = self.mat.par_iter().map(|m| heat_light(m[0])).collect();
        let mut next = g.clone();
        for step in [1usize, 2, 4] {
            for axis in 0..3 {
                let read = &g;
                next.par_chunks_mut(SLAB).enumerate().for_each(|(z, slab)| {
                    for y in 0..NY {
                        for x in 0..NX {
                            let q = [x, y, z];
                            let n = [NX, NY, NZ][axis];
                            let one = |d: isize| {
                                let mut q = q;
                                q[axis] = (q[axis] as isize + d).clamp(0, n as isize - 1) as usize;
                                read[at(q[0], q[1], q[2])]
                            };
                            let s = step as isize;
                            slab[x + NX * y] = one(0) * 0.4 + (one(s) + one(-s)) * 0.3;
                        }
                    }
                });
                std::mem::swap(&mut g, &mut next);
            }
        }
        g
    }

    fn lamps(&self) -> Vec<[f32; 4]> {
        let mut sums = [[0f32; 4]; 8];
        let mut middle = [0f32; 4];
        let mut all = |f: &mut dyn FnMut(Vec3, f32)| {
            for z in (0..NZ).step_by(2) {
                for y in (0..NY).step_by(2) {
                    for x in (0..NX).step_by(2) {
                        let e = heat_light(self.mat[at(x, y, z)][0]);
                        if e > 0.01 {
                            f(self.centre(x, y, z), e);
                        }
                    }
                }
            }
        };
        let add = |s: &mut [f32; 4], p: Vec3, e: f32| {
            s[0] += p.x * e;
            s[1] += p.y * e;
            s[2] += p.z * e;
            s[3] += e;
        };
        all(&mut |p, e| add(&mut middle, p, e));
        if middle[3] <= 0. {
            return Vec::new();
        }
        let m = Vec3::new(middle[0], middle[1], middle[2]) / middle[3];
        all(&mut |p, e| {
            let k = usize::from(p.x > m.x) + 2 * usize::from(p.y > m.y) + 4 * usize::from(p.z > m.z);
            add(&mut sums[k], p, e);
        });
        // 发光体的亮度按表面积算。
        let face = (self.cell * 2.).powi(3);
        sums.iter()
            .filter(|s| s[3] > 0.)
            .map(|s| [s[0] / s[3], s[1] / s[3], s[2] / s[3], (s[3] * face).powf(2. / 3.)])
            .collect()
    }

    /// 测速用。
    pub fn show_bytes(&self) -> usize {
        self.pack().a.len()
    }

    pub fn pack(&self) -> Packed {
        let sun = self.tune.sun;
        let lean = [sun.x / sun.y.max(0.2), sun.z / sun.y.max(0.2)];
        let through = self.sweep(lean, 0.34, false);
        let open = self.sweep([0., 0.], 0.2, true);
        let glow = self.glow();
        let byte = |v: f32| (v.clamp(0., 1.) * 255. + 0.5) as u8;
        let a = self.mat.par_iter().zip(&open).map(|(m, &o)| {
            [byte(m[0] / 1.25), byte(m[1] / 1.6), byte(m[2] / 1.6), byte(o)]
        });
        let b = through.par_iter().zip(&glow).zip(&self.solid).map(|((&s, &g), &hard)| {
            [byte(s), byte(g), if hard { 255 } else { 0 }, 0]
        });
        Packed { a: a.collect(), b: b.collect(), lamps: self.lamps() }
    }
}
