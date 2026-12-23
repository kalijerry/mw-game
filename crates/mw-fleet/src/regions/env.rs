//! 区域共享的物理环境配置：重力场、介质场与维度标识。
use crate::region::Region;
use mw_physics::{AtmosphereProfile, DimensionId, MediumField, MediumSample, UniformGravity};
use std::sync::Arc;

/// 可在多个区域与驾驶预测之间零拷贝共享的介质场包装。
#[derive(Clone)]
pub(crate) struct SharedMedium(Arc<dyn MediumField + Send + Sync>);

impl SharedMedium {
    pub fn new<F>(field: F) -> Self
    where
        F: MediumField + Send + Sync + 'static,
    {
        Self(Arc::new(field))
    }

    pub fn overworld() -> Self {
        Self::new(AtmosphereProfile::overworld())
    }
}

impl MediumField for SharedMedium {
    fn sample(&self, dim: &str, pos: [f64; 3], time_ms: u64) -> MediumSample {
        self.0.sample(dim, pos, time_ms)
    }
}

/// 维度级统一外场配置，供新建区域与驾驶预测复用。
#[derive(Clone)]
pub(crate) struct RegionEnv {
    pub gravity: Option<UniformGravity>,
    pub medium: Option<SharedMedium>,
    pub dimension: Option<DimensionId>,
}

impl Default for RegionEnv {
    fn default() -> Self {
        Self {
            gravity: None,
            medium: Some(SharedMedium::overworld()),
            dimension: None,
        }
    }
}

impl RegionEnv {
    pub fn apply(&self, region: &mut Region) {
        if let Some(field) = self.gravity {
            region.physics.set_gravity_field(field);
        }
        match &self.medium {
            Some(medium) => region.physics.set_medium_field(medium.clone()),
            None => region.physics.clear_medium_field(),
        }
        if let Some(dim) = &self.dimension {
            region.physics.set_dimension(dim.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::regions::Regions;
    use mw_motion::Pose;
    use mw_physics::{MediumTable, UniformMedium};
    use mw_vehicle::{Cell, Grid, Tune};

    fn far_body(r: &mut Regions, x: f64, y: f64) -> crate::regions::Body {
        let mut grid = Grid::new();
        grid.set([0; 3], Cell::block(1.0, 50.0));
        r.add(
            grid,
            &Pose {
                at: [x, y, 0.0],
                ..Pose::REST
            },
            false,
        )
        .unwrap()
    }

    #[test]
    fn env_propagates_to_new_regions_and_supports_uniform_override() {
        let mut r = Regions::new(1.0 / 120.0, Tune::default());
        let b1 = far_body(&mut r, 40_960.0, 1616.0);
        assert_eq!(b1.region, 1);
        let reg1 = r.of(b1).unwrap();
        assert_eq!(
            reg1.physics
                .medium_sample([0.0, 1616.0, 0.0], 0)
                .air_density,
            0.0
        );
        assert!(reg1.physics.medium_sample([0.0, 32.0, 0.0], 0).air_density > 0.02);

        // 显式均匀介质与维度表同样透传到新增区域和 RegionEnv 快照。
        r.set_medium_field(UniformMedium::overworld());
        let b2 = far_body(&mut r, -40_960.0, 1616.0);
        let got = r
            .of(b2)
            .unwrap()
            .physics
            .medium_sample([0.0, 1616.0, 0.0], 0);
        assert!((got.air_density - 0.026).abs() < 1e-12);

        let orbit = DimensionId::new("base:orbit").unwrap();
        let mut table = MediumTable::default();
        table.set_dimension(orbit.clone(), AtmosphereProfile::vacuum(1.0));
        r.set_medium_field(table);
        r.set_dimension(orbit.clone());
        let mut pred = Region::new(1.0 / 120.0, Tune::default());
        r.env().apply(&mut pred);
        assert_eq!(pred.physics.dimension(), &orbit);
        assert_eq!(
            pred.physics.medium_sample([0.0, 32.0, 0.0], 0).air_density,
            0.0
        );

        r.clear_medium_field();
        let mut cleared = Region::new(1.0 / 120.0, Tune::default());
        r.env().apply(&mut cleared);
        assert!(
            cleared
                .physics
                .medium_sample([0.0, 1616.0, 0.0], 0)
                .air_density
                > 0.02
        );
    }
}
