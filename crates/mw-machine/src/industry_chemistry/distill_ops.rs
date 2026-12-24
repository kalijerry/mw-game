//! 从 `industry_chemistry` 拆出：`distill`、`dispose_light_gas`、`needs_catalyst` 等。

use super::*;

/// Runs a `layers`-layer tower `runs` times: the first `layers` fractions come
/// out, the rest becomes residue.
pub fn distill(layers: u8, runs: u64) -> Result<Distillation, TowerError> {
    if !(1..=MAX_LAYERS).contains(&layers) {
        return Err(TowerError::BadLayers(layers));
    }
    Ok(collect(0, layers, runs))
}

/// Places `ml` of light gas: into `room` first, then burned only if the owner
/// allowed it, else held back.
pub fn dispose_light_gas(ml: u64, room: u64, allow_burn: bool) -> GasDisposition {
    let stored = ml.min(room);
    let rest = ml - stored;
    if allow_burn {
        GasDisposition {
            stored,
            burned: rest,
            held_back: 0,
        }
    } else {
        GasDisposition {
            stored,
            burned: 0,
            held_back: rest,
        }
    }
}

impl CatalystBed {
    /// Whether the next batch needs a fresh catalyst.
    pub fn needs_catalyst(&self) -> bool {
        self.used == 0
    }

    /// Batches left on the catalyst now in the bed.
    pub fn left(&self) -> u32 {
        (BATCHES_PER_CATALYST - self.used) % BATCHES_PER_CATALYST
    }

    /// Catalysts taken so far.
    pub fn consumed(&self) -> u64 {
        self.consumed
    }

    /// Counts one batch, taking a catalyst from `supply` when a window opens.
    /// On failure nothing changes.
    pub fn run_batch(&mut self, supply: &mut u64) -> Result<(), Short> {
        if self.needs_catalyst() {
            *supply = supply.checked_sub(1).ok_or(Short::Catalyst)?;
            self.consumed += 1;
        }
        self.used = (self.used + 1) % BATCHES_PER_CATALYST;
        Ok(())
    }
}

impl ChemMode {
    /// Hydrogen a batch takes, in millilitres.
    pub fn hydrogen_ml(self) -> u64 {
        match self {
            Self::Reaction => 0,
            Self::CrackLight => HYDROGEN_LIGHT_ML,
            Self::CrackHeavy => HYDROGEN_HEAVY_ML,
        }
    }
}

impl ChemController {
    /// A controller of `tier` in reaction mode, or `None` outside tiers 2 to 6.
    pub fn new(tier: u8) -> Option<Self> {
        (2..=6).contains(&tier).then(|| Self {
            tier,
            mode: ChemMode::Reaction,
            bed: CatalystBed::default(),
        })
    }

    /// Block id of this controller.
    pub fn block_id(&self) -> String {
        format!("base:chem_controller_t{}", self.tier)
    }

    /// Starts one batch: checks hydrogen, then catalyst, and takes both or
    /// neither.
    pub fn start_batch(&mut self, hydrogen: &mut u64, catalyst: &mut u64) -> Result<(), Short> {
        let need = self.mode.hydrogen_ml();
        if *hydrogen < need {
            return Err(Short::Hydrogen {
                need,
                have: *hydrogen,
            });
        }
        self.bed.run_batch(catalyst)?;
        *hydrogen -= need;
        Ok(())
    }
}
