//! 元胞阵核页：代数、活格数、产能中的活格和存能。

use super::{SitePage, SiteValue};
use mw_mod_magic::{LatticeView, LATTICE_BLOCK};
use mw_runtime::sites::SiteViews;
use mw_runtime::{BlockPos, Coord, World};

pub(super) fn is_block(block: &str) -> bool {
    block == LATTICE_BLOCK
}

pub(super) fn describe(sim: &World, [x, y, z]: [Coord; 3]) -> Option<SitePage> {
    let (_, views) = sim.snapshot::<SiteViews<LatticeView>>()?;
    views.get(&BlockPos::new(x, y, z)).map(|v| page(v))
}

fn page(view: &LatticeView) -> SitePage {
    let text = |n: u64| SiteValue::Text(n.to_string());
    let rows = vec![
        ("lattice_gen".into(), text(view.generation.into())),
        ("lattice_cells".into(), text(view.cells.into())),
        ("lattice_mature".into(), text(view.mature.into())),
        ("lattice_energy".into(), text(view.stored_mu / 1000)),
    ];
    SitePage {
        kind: "lattice".into(),
        rows,
        actions: Vec::new(),
    }
}
