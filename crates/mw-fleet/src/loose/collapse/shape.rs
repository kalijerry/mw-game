//! 以断边为原点，在偏重方向与竖直轴组成的平面内计算，远处世界格不转浮点再作差。
use super::{Cell, CollapseBody, Motion, Stop, LOOSE_CELLS};
use crate::Catalog;
use mw_vehicle::{LONGEST, ROOMIEST};
use mw_world::{in_horizontal_bounds, BlockPos, Coord, Face};

#[derive(Clone, Copy)]
pub(super) struct Turn {
    c: f64,
    s: f64,
}

impl Turn {
    pub fn at(t: f64) -> Self {
        let d = 1.0 + t * t;
        Self {
            c: (1.0 - t * t) / d,
            s: 2.0 * t / d,
        }
    }

    pub fn rotate(self, [x, y]: [f64; 2]) -> [f64; 2] {
        [self.c * x + self.s * y, self.c * y - self.s * x]
    }

    pub fn extent(self) -> f64 {
        0.5 * (self.c + self.s)
    }

    pub fn overlaps(self, center: [f64; 2], fixed: [f64; 2]) -> bool {
        let x = center[0] - fixed[0];
        let y = center[1] - fixed[1];
        let limit = 0.5 + self.extent() - 1e-10;
        x.abs() < limit
            && y.abs() < limit
            && (self.c * x - self.s * y).abs() < limit
            && (self.s * x + self.c * y).abs() < limit
    }
}

#[derive(Debug)]
pub(super) struct Hinge {
    pub pivot: BlockPos,
    pub along_z: bool,
    pub sign: Coord,
    pub centroid: [f64; 2],
    pub inertia: f64,
    pub radius: f64,
    pub shell: Vec<usize>,
}

impl Hinge {
    fn horizontal(&self, p: BlockPos) -> Coord {
        let base = self.pivot;
        self.sign
            * if self.along_z {
                p.z - base.z
            } else {
                p.x - base.x
            }
    }

    pub fn center(&self, p: BlockPos) -> [f64; 2] {
        [
            self.horizontal(p) as f64 + 0.5,
            (p.y - self.pivot.y) as f64 - 0.5,
        ]
    }

    pub fn world(&self, p: BlockPos, u: Coord, v: Coord) -> Result<BlockPos, Stop> {
        let mut at = p;
        if self.along_z {
            at.z = self.pivot.z + self.sign * u;
        } else {
            at.x = self.pivot.x + self.sign * u;
        }
        at.y = self.pivot.y + 1 + v;
        in_horizontal_bounds(at.x, at.z)
            .then_some(at)
            .ok_or(Stop::OutOfRange)
    }

    fn front(&self) -> Face {
        match (self.along_z, self.sign > 0) {
            (true, true) => Face::PosZ,
            (true, false) => Face::NegZ,
            (false, true) => Face::PosX,
            (false, false) => Face::NegX,
        }
    }
}

impl CollapseBody {
    pub(super) fn aligned(&self, p: BlockPos, down: Coord) -> Result<BlockPos, Stop> {
        let mut at = if let Some(h) = &self.hinge {
            h.world(p, p.y - h.pivot.y - 1, -h.horizontal(p) - 1)?
        } else {
            p
        };
        at.y = at.y.checked_sub(down).ok_or(Stop::OutOfRange)?;
        Ok(at)
    }
}

fn check_bounds(cells: &[Cell]) -> Result<Coord, Stop> {
    let mut lo = [Coord::MAX; 3];
    let mut hi = [Coord::MIN; 3];
    for &(p, _) in cells {
        if !in_horizontal_bounds(p.x, p.z) || !(Coord::MIN + 1024..Coord::MAX - 1024).contains(&p.y)
        {
            return Err(Stop::OutOfRange);
        }
        for (i, v) in [p.x, p.y, p.z].into_iter().enumerate() {
            lo[i] = lo[i].min(v);
            hi[i] = hi[i].max(v);
        }
    }
    let mut volume = 1;
    for i in 0..3 {
        let span = hi[i].saturating_sub(lo[i]);
        if span >= Coord::from(LONGEST) {
            return Err(Stop::OutOfRange);
        }
        volume *= span + 1;
    }
    if volume > ROOMIEST {
        return Err(Stop::OutOfRange);
    }
    Ok(lo[1])
}

pub(super) fn build(
    input: &[Cell],
    catalog: &Catalog,
    pivot: Option<BlockPos>,
) -> Result<CollapseBody, Stop> {
    if input.is_empty() {
        return Err(Stop::Empty);
    }
    if input.len() > LOOSE_CELLS {
        return Err(Stop::TooMany);
    }
    // 交接时只排序一次。后续的面查询、连通复核、断裂分段都复用这片连续内存。
    let mut cells = input.to_vec();
    cells.sort_unstable_by_key(|c| c.0);
    let base_y = check_bounds(&cells)?;
    if cells.windows(2).any(|w| w[0].0 == w[1].0) {
        return Err(Stop::OutOfRange);
    }
    let contains = |at| cells.binary_search_by_key(&at, |c| c.0).is_ok();
    if let Some(p) = pivot {
        if p.y != base_y - 1 || !contains(p.neighbor(Face::PosY)) {
            return Err(Stop::OutOfRange);
        }
    }
    let mut mass = 0.0;
    let mut offset = [0.0; 2];
    for &(p, block) in &cells {
        let c = catalog.cell(block).ok_or(Stop::OutOfRange)?;
        if !c.is_valid() || !c.solid || c.mass <= 0.0 {
            return Err(Stop::OutOfRange);
        }
        let m = f64::from(c.mass);
        mass += m;
        if let Some(base) = pivot {
            offset[0] += (p.x - base.x) as f64 * m;
            offset[1] += (p.z - base.z) as f64 * m;
        }
    }
    let mut hinge = pivot.map(|p| {
        // 对称柱沿 +X 断开。存在偏重时优先取偏心最大的水平分量。
        let along_z = offset[1].abs() > offset[0].abs();
        Hinge {
            pivot: p,
            along_z,
            sign: if offset[usize::from(along_z)] < 0.0 {
                -1
            } else {
                1
            },
            centroid: [0.0; 2],
            inertia: 0.0,
            radius: 0.0,
            shell: Vec::new(),
        }
    });
    let mut bottom = Vec::new();
    for (i, &(p, block)) in cells.iter().enumerate() {
        let exposed = |face| !contains(p.neighbor(face));
        let below = if let Some(h) = &mut hinge {
            let m = f64::from(catalog.cell(block).ok_or(Stop::OutOfRange)?.mass);
            let [x, y] = h.center(p);
            h.centroid[0] += x * m / mass;
            h.centroid[1] += y * m / mass;
            // 单位立方体绕中心轴的转动惯量 m/6，再由平行轴定理移至断边。
            h.inertia += m * (x * x + y * y + 1.0 / 6.0);
            h.radius = h
                .radius
                .max(((x.abs() + 0.5).powi(2) + (y + 0.5).powi(2)).sqrt());
            let f = h.front();
            if [f, f.opposite(), Face::PosY, Face::NegY]
                .into_iter()
                .any(exposed)
            {
                h.shell.push(i);
            }
            f
        } else {
            Face::NegY
        };
        if exposed(below) {
            bottom.push(i);
        }
    }
    if !super::impact::connected(&cells) {
        return Err(Stop::OutOfRange);
    }
    Ok(CollapseBody {
        cells,
        mass,
        hinge,
        bottom,
        motion: Motion::default(),
    })
}
