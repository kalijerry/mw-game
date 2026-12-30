//! 从 `conduit` 拆出：`from_registry`、`junction`、`variant` 等。

use super::*;

impl ConduitBlocks {
    /// Looks up every legal name, so only blocks the pack really defines appear.
    pub fn from_registry(reg: &dyn BlockRegistry) -> Self {
        let mut by_id = BTreeMap::new();
        for f in Family::ALL {
            for tier in 0..=MAX_TIER {
                if let Some(id) = reg.lookup(&block_name(f, tier)) {
                    by_id.insert(id, (f, tier));
                }
            }
            if let Some(id) = reg.lookup(f.stem()) {
                by_id.entry(id).or_insert((f, 0));
            }
        }
        let mut variants = BTreeMap::new();
        for v in Variant::EXTRA {
            for tier in 0..=MAX_TIER {
                if let Some(id) = reg.lookup(&variant_name(v, tier)) {
                    by_id.insert(id, (Family::ItemPipe, tier));
                    variants.insert(id, v);
                }
            }
        }
        let mut specials = BTreeMap::new();
        for sp in Special::ALL {
            if let Some(id) = reg.lookup(sp.block()) {
                by_id.insert(id, (Family::ItemPipe, 0));
                specials.insert(id, sp);
            }
        }
        let mut junctions = BTreeMap::new();
        for k in JunctionKind::ALL {
            if let Some(id) = reg.lookup(k.block_name()) {
                by_id.insert(id, (Family::ItemPipe, 0));
                junctions.insert(id, k);
            }
        }
        let mut parts = BTreeMap::new();
        for p in Part::ALL {
            if let Some(id) = reg.lookup(p.block()) {
                parts.insert(id, p);
            }
        }
        Self {
            by_id,
            variants,
            specials,
            parts,
            junctions,
        }
    }

    /// Whether this block is a fork or sorter piece.
    pub fn junction(&self, id: BlockId) -> Option<JunctionKind> {
        self.junctions.get(&id).copied()
    }

    /// Build variant of an item pipe block; plain pipes are [`Variant::Open`].
    pub fn variant(&self, id: BlockId) -> Variant {
        self.variants.get(&id).copied().unwrap_or(Variant::Open)
    }

    /// The special part a block is, if any.
    pub fn special(&self, id: BlockId) -> Option<Special> {
        self.specials.get(&id).copied()
    }

    /// The drive part a block is, if any. Parts are not conduits.
    pub fn part(&self, id: BlockId) -> Option<Part> {
        self.parts.get(&id).copied()
    }

    /// Returns the conduit family and tier of `id`, if registered as one.
    pub fn get(&self, id: BlockId) -> Option<(Family, u8)> {
        self.by_id.get(&id).copied()
    }

    /// Block ids of one family, for `WorldTopology::conduits`.
    pub fn ids(&self, family: Family) -> Vec<BlockId> {
        self.by_id
            .iter()
            .filter(|(_, v)| v.0 == family)
            .map(|(&k, _)| k)
            .collect()
    }
}
