//! Plain data describing a grid. Nothing here reads a world.

/// Power rate in whole units per second.
pub type Power = u64;
/// Milliunits.
pub type Energy = u64;

/// Highest valid energy tier index (`7`); higher values clamp in [`rated_power`].
pub const MAX_TIER: u8 = 7;

/// Rated power of an energy tier: 10 units/s at tier 0, tripling per tier.
pub fn rated_power(tier: u8) -> Power {
    10 * 3u64.pow(u32::from(tier.min(MAX_TIER)))
}

/// An energy port. `seq` orders attachment: the earliest source or store in a
/// segment fixes its tier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Port {
    /// Node index in [`GridSpec`] where this port attaches.
    pub node: usize,
    /// Energy tier of the port (highest accepted tier for loads).
    pub tier: u8,
    /// Port width multiplier applied to [`rated_power`].
    pub width: u8,
    /// Attachment sequence; the earliest source or positive-capacity store fixes its segment's tier.
    pub seq: u32,
}

impl Port {
    /// Maximum power this port can transfer: `rated_power(tier) * width`.
    pub fn capacity(&self) -> Power {
        rated_power(self.tier) * u64::from(self.width)
    }
}

/// Kind of connection between two nodes in [`GridSpec::links`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkKind {
    /// Usable only in a segment whose tier is at most `rated_tier`.
    Cable {
        /// Maximum segment tier this cable can safely carry.
        rated_tier: u8,
    },
    /// Joins tier `high_tier` on side `a` to `high_tier - 1` on side `b`.
    Transformer {
        /// Tier required on side `a`; side `b` runs at `high_tier.saturating_sub(1)`.
        high_tier: u8,
    },
    /// Busbar terminal: side `a` is a grid segment that must run at `tier`,
    /// side `b` is a tierless busbar segment. Energy flows both ways, so any
    /// tier of segment can share one bus without a chain of transformers.
    Terminal {
        /// Tier required on grid-side node `a`.
        tier: u8,
    },
    /// One end pair of a remote link: both sides are grid segments of the
    /// same tier, anywhere in the world. A segment with no tier takes its
    /// partner's.
    Remote,
    /// One-way valve: energy flows only from side `a` to side `b`. Both sides are grid
    /// segments of the same tier (a segment with no tier takes its partner's), as for a
    /// remote link, and `capacity` limits the forward flow.
    Diode,
}

/// Connection between two nodes with a power cap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link {
    /// First endpoint node index (high side for transformers, grid side for terminals, input for diodes).
    pub a: usize,
    /// Second endpoint node index (low side for transformers, bus side for terminals, output for diodes).
    pub b: usize,
    /// Link type determining tier compatibility and directionality.
    pub kind: LinkKind,
    /// Units per second, shared by both directions.
    pub capacity: Power,
}

/// Energy supply behavior of a [`Source`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceKind {
    /// Burns stored fuel energy on demand, one-to-one.
    Fuel,
    /// Sun, wind, water or heat: output is set externally and cannot be stored.
    Free,
}

/// Generator or external power input attached to a grid port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Source {
    /// Connection port and tier-fixing sequence.
    pub port: Port,
    /// Whether output consumes fuel or comes from an external free rate.
    pub kind: SourceKind,
    /// Lower value is drawn first.
    pub priority: u8,
    /// Maximum units per second this source can deliver.
    pub max_output: Power,
}

/// Which sources may charge a store.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChargeMode {
    /// Accepts charging only from [`SourceKind::Free`] sources.
    FreeOnly,
    /// Accepts charging from any source kind.
    Any,
}

/// Energy storage terminal attached to a grid port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Store {
    /// Connection port (zero-capacity stores neither fix segment tiers nor participate in dispatch).
    pub port: Port,
    /// Maximum energy held, in milliunits.
    pub capacity: Energy,
    /// Units per second lost while energy is held.
    pub leak: Power,
    /// Which source kinds may charge this store.
    pub charge: ChargeMode,
    /// Discharge priority; lower value is drawn first.
    pub priority: u8,
    /// 同一台储能的附加端口填主条目下标，存量、漏电和功率上限都记在主条目上。
    /// 主条目与单端口储能为 `None`。见 [`crate::Grid::add_store_port`]。
    pub shared: Option<usize>,
}

/// A consumer asks for exactly `demand` or nothing, as with a whole batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadReq {
    /// Caller-chosen identifier echoed back in allocation results.
    pub id: usize,
    /// `port.tier` is the highest tier the device accepts.
    pub port: Port,
    /// Lowest segment tier accepted by this load.
    pub min_tier: u8,
    /// Exact power required in units per second (all or nothing).
    pub demand: Power,
}

/// Plain specification of a power grid's nodes, links, sources, and stores.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GridSpec {
    /// Total number of nodes (`0..nodes`).
    pub nodes: usize,
    /// Links connecting nodes; link order breaks shortest-path ties.
    pub links: Vec<Link>,
    /// Source terminals attached to the grid.
    pub sources: Vec<Source>,
    /// Store terminals attached to the grid.
    pub stores: Vec<Store>,
}

/// Static usability status of a source, store, or load terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TermStatus {
    /// Terminal is compatible with its segment tier and may participate.
    Ok,
    /// Another terminal fixed a different tier on this segment first.
    TierConflict,
    /// Segment tier above what the device accepts. Only this face is isolated.
    Overvoltage,
    /// Segment tier below what the recipe needs.
    TierTooLow,
    /// The segment has no tier because nothing feeds it.
    NoSupply,
}

/// 可跨线程传递的电网只读状态快照。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PowerSnapshot {
    /// 发电机可用总功率，单位/秒。
    pub available: u64,
    /// 负载申请的总功率，单位/秒。
    pub requested: u64,
    /// 经过线路限制和整批分配后实际获得的功率，单位/秒。
    pub granted: u64,
    /// 从世界开局起实际供给的累计电量，毫单位。
    pub delivered: u128,
}
