//! 船舱里没进水的格子。主世界的水方块在船舱所在的地方仍然在，画水面和找准星目标时要跳过这些格子。
use super::Placement;
use glam::DVec3;
use std::sync::Arc;

/// 一艘船的干格子，船自己的坐标。每格一位，先 x、再 y、再 z。
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DryHull {
    lo: [i32; 3],
    size: [u32; 3],
    bits: Vec<u32>,
}

impl DryHull {
    /// 一格都没有时返回 `None`。
    #[must_use]
    pub fn new(cells: &[[i32; 3]]) -> Option<Self> {
        let first = *cells.first()?;
        let (lo, hi) = cells.iter().fold((first, first), |(lo, hi), c| {
            (
                std::array::from_fn(|i| lo[i].min(c[i])),
                std::array::from_fn(|i| hi[i].max(c[i])),
            )
        });
        let size = std::array::from_fn(|i| hi[i].abs_diff(lo[i]) + 1);
        let volume = size.iter().map(|&n| n as usize).product::<usize>();
        let mut hull = Self {
            lo,
            size,
            bits: vec![0; volume.div_ceil(32)],
        };
        for &c in cells {
            if let Some(k) = hull.index(c) {
                hull.bits[k / 32] |= 1 << (k % 32);
            }
        }
        Some(hull)
    }

    fn index(&self, c: [i32; 3]) -> Option<usize> {
        let mut at = [0usize; 3];
        for i in 0..3 {
            let d = u32::try_from(i64::from(c[i]) - i64::from(self.lo[i])).ok()?;
            at[i] = (d < self.size[i]).then_some(d as usize)?;
        }
        let [w, h, _] = self.size.map(|n| n as usize);
        Some(at[0] + w * (at[1] + h * at[2]))
    }

    /// 最小的一角。
    #[must_use]
    pub fn lo(&self) -> [i32; 3] {
        self.lo
    }

    /// 三个方向各几格。
    #[must_use]
    pub fn size(&self) -> [u32; 3] {
        self.size
    }

    /// 每格一位，次序见类型说明。
    #[must_use]
    pub fn bits(&self) -> &[u32] {
        &self.bits
    }

    /// 船自己坐标里的一点是不是在干格子里。
    #[must_use]
    pub fn contains(&self, p: DVec3) -> bool {
        let cell = p.floor().to_array().map(|v| v as i32);
        self.index(cell)
            .is_some_and(|k| self.bits[k / 32] >> (k % 32) & 1 != 0)
    }
}

/// 摆在世界里的一份干船舱。
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PlacedHull {
    pub place: Placement,
    #[serde(serialize_with = "write_hull", deserialize_with = "read_hull")]
    pub hull: Arc<DryHull>,
}

fn write_hull<S: serde::Serializer>(hull: &DryHull, s: S) -> Result<S::Ok, S::Error> {
    serde::Serialize::serialize(hull, s)
}

fn read_hull<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Arc<DryHull>, D::Error> {
    let h: DryHull = serde::Deserialize::deserialize(d)?;
    let volume = h
        .size
        .iter()
        .try_fold(1usize, |n, &x| n.checked_mul(x as usize));
    if !volume.is_some_and(|n| n > 0 && n.div_ceil(32) == h.bits.len()) {
        return Err(serde::de::Error::custom("invalid dry hull"));
    }
    Ok(Arc::new(h))
}

impl PlacedHull {
    /// 世界里的一点是不是在这个干船舱里。
    #[must_use]
    pub fn contains(&self, world: DVec3) -> bool {
        self.hull
            .contains(self.place.turn.inverse() * (world - self.place.at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::DQuat;

    #[test]
    fn only_the_listed_cells_are_dry() {
        let cells = [[-2, 0, 5], [40, 3, 5], [0, 1, 6]];
        let hull = DryHull::new(&cells).unwrap();
        assert_eq!((hull.lo(), hull.size()), ([-2, 0, 5], [43, 4, 2]));
        let middle = |c: [i32; 3]| DVec3::from(c.map(f64::from)) + 0.5;
        assert!(cells.iter().all(|&c| hull.contains(middle(c))));
        for wet in [[-1, 0, 5], [-3, 0, 5], [41, 3, 5], [0, 1, 7], [0, -1, 6]] {
            assert!(!hull.contains(middle(wet)), "{wet:?}");
        }
        assert!(DryHull::new(&[]).is_none());
    }

    #[test]
    fn a_heeled_hull_keeps_its_own_cells_dry_far_from_the_origin() {
        let place = Placement {
            at: DVec3::new(4.0e9, 62., -7.0e8),
            turn: DQuat::from_rotation_z(0.6) * DQuat::from_rotation_y(1.1),
        };
        let placed = PlacedHull {
            place,
            hull: Arc::new(DryHull::new(&[[3, 1, -4]]).unwrap()),
        };
        let out = |p: DVec3| place.at + place.turn * p;
        assert!(placed.contains(out(DVec3::new(3.9, 1.1, -3.1))));
        assert!(!placed.contains(out(DVec3::new(4.1, 1.1, -3.1))));
        assert!(!placed.contains(out(DVec3::new(3.9, 0.9, -3.1))));
    }
}
