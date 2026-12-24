//! Chemistry rules of the industry core (group `industry-chemistry`): the
//! fractionating tower, the residue it leaves, the catalyst bed and the
//! controller's three modes.
//!
//! Integer only and clock-free: a run is a count, never a duration. Input
//! volumes, reaction recipes and yields past the table in the shard README are
//! not in the design yet and are not modelled.
mod distill_ops;
pub use distill_ops::dispose_light_gas;
pub use distill_ops::distill;

/// Most layers a tower can have.
pub const MAX_LAYERS: u8 = 5;
/// Batches one catalyst lasts in a catalyst bed.
pub const BATCHES_PER_CATALYST: u32 = 50;
/// Hydrogen, in millilitres, of a light cracking batch.
pub const HYDROGEN_LIGHT_ML: u64 = 20;
/// Hydrogen, in millilitres, of a heavy cracking batch.
pub const HYDROGEN_HEAVY_ML: u64 = 40;

/// The five fractions, named by the tower layer that separates them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fraction {
    /// Layer 1.
    LightGas,
    /// Layer 2.
    Naphtha,
    /// Layer 3; also the target of cracking.
    LightOil,
    /// Layer 4; the feed of cracking.
    HeavyOil,
    /// Layer 5.
    Bitumen,
}

impl Fraction {
    /// All fractions from layer 1 up.
    pub const ALL: [Fraction; 5] = [
        Self::LightGas,
        Self::Naphtha,
        Self::LightOil,
        Self::HeavyOil,
        Self::Bitumen,
    ];

    /// The layer (1 to 5) that separates this fraction.
    pub fn layer(self) -> u8 {
        self as u8 + 1
    }

    /// Millilitres one run of the tower collects.
    pub fn ml(self) -> u64 {
        [100, 300, 250, 250, 100][self as usize]
    }

    /// Fluid id.
    pub fn id(self) -> &'static str {
        [
            "base:light_gas",
            "base:naphtha",
            "base:light_oil",
            "base:heavy_oil",
            "base:bitumen",
        ][self as usize]
    }
}

/// Residue oil id of a tower with `k` layers (only 1 to 4 leave residue).
pub fn residue_id(k: u8) -> Option<String> {
    (1..MAX_LAYERS)
        .contains(&k)
        .then(|| format!("base:residue_oil_k{k}"))
}

/// Why a tower or residue could not be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TowerError {
    /// A tower has 1 to 5 layers.
    BadLayers(u8),
    /// A residue only goes to a tower with more layers than made it.
    NeedsTallerTower {
        /// Layers of the tower that left the residue.
        residue_k: u8,
        /// Layers of the tower offered.
        tower: u8,
    },
}

/// What a tower collected: each fraction's millilitres, and the residue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Distillation {
    /// Collected fractions in layer order, as (fraction, ml).
    pub fractions: Vec<(Fraction, u64)>,
    /// What was not separated; `None` for a five-layer tower.
    pub residue: Option<Residue>,
}

/// Bottom oil of a `k`-layer tower. It keeps the composition of the layers
/// above `k` and no more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Residue {
    /// Layers of the tower that left it.
    pub k: u8,
    /// Runs' worth held.
    pub runs: u64,
}

impl Residue {
    /// Fluid id of this residue.
    pub fn id(&self) -> String {
        residue_id(self.k).expect("k is 1 to 4")
    }

    /// Millilitres of each unseparated fraction still inside.
    pub fn contents(&self) -> Vec<(Fraction, u64)> {
        Fraction::ALL[self.k as usize..]
            .iter()
            .map(|f| (*f, f.ml() * self.runs))
            .collect()
    }

    /// Runs it through a taller tower: collects layers above `k` only.
    pub fn separate(self, tower: u8) -> Result<Distillation, TowerError> {
        if !(1..=MAX_LAYERS).contains(&tower) {
            return Err(TowerError::BadLayers(tower));
        }
        if tower <= self.k {
            return Err(TowerError::NeedsTallerTower {
                residue_k: self.k,
                tower,
            });
        }
        Ok(collect(self.k, tower, self.runs))
    }
}

fn collect(from: u8, layers: u8, runs: u64) -> Distillation {
    let fractions = Fraction::ALL[from as usize..layers as usize]
        .iter()
        .map(|f| (*f, f.ml() * runs))
        .collect();
    let residue = (layers < MAX_LAYERS).then_some(Residue { k: layers, runs });
    Distillation { fractions, residue }
}

/// Where light gas went; every millilitre is in exactly one field.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GasDisposition {
    /// Kept in the tank.
    pub stored: u64,
    /// Burned off; listed as its own loss.
    pub burned: u64,
    /// Left in the tower because burning was not allowed and the tank is full.
    pub held_back: u64,
}

/// A batch could not start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Short {
    /// Not enough hydrogen on the fluid port.
    Hydrogen {
        /// Millilitres needed.
        need: u64,
        /// Millilitres held.
        have: u64,
    },
    /// The supply port has no catalyst for a new bed window.
    Catalyst,
}

/// The catalyst bed: one catalyst covers 50 batches. A catalyst is taken from
/// the supply port when the first batch of a window starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CatalystBed {
    used: u32,
    consumed: u64,
}

/// What a chemistry controller is set to make.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChemMode {
    /// Reaction recipes (no hydrogen).
    Reaction,
    /// Light cracking of heavy oil into light oil.
    CrackLight,
    /// Heavy cracking of heavy oil into light oil.
    CrackHeavy,
}

/// A chemistry controller of one tier (2 to 6) with its catalyst bed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChemController {
    tier: u8,
    /// Current mode; changing it keeps the bed's count.
    pub mode: ChemMode,
    /// The bed inside the structure.
    pub bed: CatalystBed,
}
