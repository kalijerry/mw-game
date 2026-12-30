//! 两套 v2 基准共用的洞穴与地表阶段。

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use mw_world::Coord;
use mw_worldgen::access::{ChunkAccess, SIZE};
use mw_worldgen::cave_aquifer::AquiferPass;
use mw_worldgen::cave_basalt::BasaltLavaPass;
use mw_worldgen::cave_karst::KarstPass;
use mw_worldgen::cave_micro::CaveMicroPass;
use mw_worldgen::cave_pipeline::{CavePassSlot, CavePipelineSlots, CaveStageV2};
use mw_worldgen::cave_tectonic::{FaultOreBoostStage, TectonicFungalPass};
use mw_worldgen::cave_thermal::DeepChamberPass;
use mw_worldgen::generator::{GenCtx, Stage};
use mw_worldgen::landforms::{
    alluvial, bridge3d, glacial, karst, mesa_slot, shelter, travertine_surface, volcano_coast,
    yardang,
};
use mw_worldgen::portals::{DefaultPortals, PortalSource};
use mw_worldgen::province::{LandformProvince, LayeredProvinces, ProvinceSource};
use mw_worldgen::surface_ctx::{NoExclusion, SurfaceCtx};
use mw_worldgen::v2_dispatch::CaveBlocksV2;

fn build_cave_v2() -> CaveStageV2 {
    let portals: Arc<dyn PortalSource> = Arc::new(DefaultPortals);
    let pipe = CavePipelineSlots::standard(CaveBlocksV2::default(), Arc::clone(&portals))
        .with_slot(
            CavePassSlot::Hall4b,
            Box::new(KarstPass::with_portals(Arc::clone(&portals))),
        )
        .with_slot(CavePassSlot::Hall4c, Box::new(TectonicFungalPass::new()))
        .with_slot(CavePassSlot::Deep5a, Box::new(BasaltLavaPass::new()))
        .with_slot(CavePassSlot::Deep5b, Box::new(AquiferPass::new()))
        .with_slot(CavePassSlot::Deep5c, Box::new(DeepChamberPass::new()))
        .with_slot(CavePassSlot::Decor6a, Box::new(CaveMicroPass::new()))
        .build();
    CaveStageV2::new(pipe, portals)
}

pub(super) struct CaveLayers {
    cave: CaveStageV2,
    fault: FaultOreBoostStage,
}

impl CaveLayers {
    pub(super) fn new() -> Self {
        Self {
            cave: build_cave_v2(),
            fault: FaultOreBoostStage::new(),
        }
    }
}

impl Stage for CaveLayers {
    fn name(&self) -> &'static str {
        "bench-v2-cave"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let mask = self.cave.run_with_mask(ctx, chunk);
        self.fault.apply_with_mask(ctx, Some(&mask), chunk);
    }
}

type ColumnMasks = Mutex<HashMap<(Coord, Coord), u8>>;

#[derive(Default)]
pub(super) struct SurfaceLayers {
    provinces: LayeredProvinces,
    // 一个基准实例只用一个种子和地貌省来源，上下层区块复用掩码。
    masks: Option<ColumnMasks>,
}

impl SurfaceLayers {
    pub(super) fn masked() -> Self {
        Self {
            masks: Some(ColumnMasks::default()),
            ..Self::default()
        }
    }

    fn candidates(&self, seed: i64, ox: Coord, oz: Coord) -> u8 {
        let Some(masks) = &self.masks else {
            return u8::MAX;
        };
        let mut masks = masks.lock().unwrap();
        let mut mask = |x, z| {
            *masks
                .entry((x, z))
                .or_insert_with(|| self.provinces.chunk_mask(seed, x, z))
        };
        let own = mask(ox, oz);
        let yardang = LandformProvince::YardangField.bit();
        if own & yardang != 0 {
            return own;
        }

        // 红崖和冲积只改写本省列，雅丹的石林锚点还可能落在邻块。
        let reach = (yardang::REACH_HOODOO + SIZE - 1) / SIZE;
        let neighbor_has_yardang = (-reach..=reach).any(|dz| {
            (-reach..=reach).any(|dx| {
                (dx, dz) != (0, 0) && mask(ox + dx * SIZE, oz + dz * SIZE) & yardang != 0
            })
        });
        if neighbor_has_yardang {
            own | yardang
        } else {
            own
        }
    }
}

impl Stage for SurfaceLayers {
    fn name(&self) -> &'static str {
        "bench-v2-surface"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, _, oz) = chunk.origin();
        let candidates = self.candidates(ctx.seed, ox, oz);
        let surface = SurfaceCtx {
            gen: ctx,
            provinces: &self.provinces,
            portals: &DefaultPortals,
            exclusions: &NoExclusion,
        };
        karst::apply(&surface, chunk);
        bridge3d::apply(&surface, chunk);
        if candidates & LandformProvince::MesaSlot.bit() != 0 {
            mesa_slot::apply(&surface, chunk);
        }
        if candidates & LandformProvince::YardangField.bit() != 0 {
            yardang::apply(&surface, chunk);
        }
        glacial::apply(&surface, chunk);
        travertine_surface::apply(&surface, chunk);
        volcano_coast::apply(&surface, chunk);
        if candidates & LandformProvince::AlluvialPlain.bit() != 0 {
            alluvial::apply(&surface, chunk);
        }
        shelter::apply(&surface, chunk);
    }
}
