//! 从 `world` 拆出：`hydro_status`、`query_broad`、`terrain_chunks` 等。

use super::*;

pub(crate) fn cover(lo: Vector, hi: Vector, out: &mut BTreeSet<Cell3>) {
    let f = |v: Vector| chunk_of([v.x, v.y, v.z].map(|v| v.floor() as i32));
    let (a, b) = (f(lo), f(hi));
    for x in a[0]..=b[0] {
        for y in a[1]..=b[1] {
            for z in a[2]..=b[2] {
                out.insert([x, y, z]);
            }
        }
    }
}

pub(crate) fn vector(v: [f64; 3]) -> Vector {
    Vector::new(v[0] as f32, v[1] as f32, v[2] as f32)
}

pub(super) fn wide(v: Vector) -> [f64; 3] {
    [f64::from(v.x), f64::from(v.y), f64::from(v.z)]
}

impl World {
    /// 水动力与静稳性诊断读数（供遥测、调试与测试使用）。
    #[must_use]
    pub fn hydro_status(&self, id: CraftId) -> Option<HydroStatus> {
        self.crafts.get(&id).map(|c| c.hydro_status)
    }

    /// 只含这一步新装或换过外形的碰撞体：求解器更新粗筛时跳过没变过的，所以要和原来那份一起查。
    pub(crate) fn query_broad(&self) -> rp::DefaultBroadPhase {
        let handles: Vec<_> = self.colliders.iter().map(|(h, _)| h).collect();
        let mut bp = rp::DefaultBroadPhase::new();
        let params = rp::IntegrationParameters {
            dt: self.dt,
            ..Default::default()
        };
        bp.update(
            &params,
            &self.colliders,
            &self.bodies,
            &handles,
            &[],
            &mut Vec::new(),
        );
        bp
    }

    /// 装入的地形块数，调试用。
    #[must_use]
    pub fn terrain_chunks(&self) -> usize {
        self.terrain.loaded()
    }

    pub(crate) fn pose_of(&self, c: &Craft) -> Pose {
        let b = &self.bodies[c.body];
        let (p, q) = (b.translation(), b.rotation());
        Pose {
            at: wide(p),
            turn: Quat([q.x, q.y, q.z, q.w].map(f64::from)),
            velocity: wide(b.linvel() + b.angvel().cross(p - b.center_of_mass())),
            spin: wide(b.angvel()),
        }
    }

    /// 姿态。原点是格子原点，速度也是原点处的速度。
    #[must_use]
    pub fn pose(&self, id: CraftId) -> Option<Pose> {
        self.crafts.get(&id).map(|c| self.pose_of(c))
    }

    /// 某格地形变了，下一步会重新读它。附近停着的载具会醒过来。
    pub fn ground_changed(&mut self, at: Cell3) {
        self.terrain.change(at);
        self.wake(at, 4.0);
    }

    /// 整块地形装入或卸载了，下一步会重新读它与相邻块，并叫醒附近载具。
    pub fn ground_chunk_changed(&mut self, chunk: Cell3) {
        self.terrain.change_chunk(chunk);
        let center = chunk.map(|v| {
            v.saturating_mul(crate::terrain::SIDE)
                .saturating_add(crate::terrain::SIDE / 2)
        });
        self.wake(center, crate::terrain::SIDE as f32);
    }

    /// 地形事件流水溢出后重装所有已装入的块，并叫醒全部载具。
    pub fn ground_reset(&mut self) {
        self.terrain.invalidate_all();
        for c in self.crafts.values() {
            self.bodies[c.body].wake_up(true);
        }
    }

    /// 叫醒这一点附近停着的载具：水位变了、下面的机关动了时用。
    pub fn wake(&mut self, at: Cell3, radius: f32) {
        let p = Vector::new(at[0] as f32, at[1] as f32, at[2] as f32);
        for c in self.crafts.values() {
            let b = &mut self.bodies[c.body];
            if (b.center_of_mass() - p).length() < c.reach + radius {
                b.wake_up(true);
            }
        }
    }
}
