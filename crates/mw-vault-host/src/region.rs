//! 区域封存盘的规则：手持盘右键区域封存口，空盘封存、满盘放回。单机与服务端同一份。
//!
//! 区域是封存口正上方的立方体，水平居中、底面紧贴封存口上沿，边长由盘的级别定。
//! 封存的内容放在物品附加数据的 [`REGION_ENTRY`] 键下。这里只算出要改哪些格、盘变成什么，
//! 由宿主一起落地，整体成败。

use mw_items::{ItemRegistry, ItemStack};
use mw_machine::machine_block_names;
use mw_vault_site::{edge_of, Capsule, SpatialError};
use mw_world::{BlockPos, BlockRegistry, World, UNBREAKABLE};

/// 封存内容在物品附加数据里的键名。
pub const REGION_ENTRY: &str = "vault.region";

/// 区域封存口的方块名。
pub const REGION_PORT: &str = "base:vault_spatial_io";

const AIR_NAME: &str = "base:air";

/// 区域封存盘的级别，从物品标识读出；不是封存盘返回 `None`。
pub fn region_tier(key: &str) -> Option<u8> {
    key.strip_prefix("vault_disk_region_")?.parse().ok()
}

/// 带自己状态的方块不能封存：机器、库网设备、箱子。库网矿石是普通方块，可以。
fn stateful(name: &str) -> bool {
    name.starts_with("base:chest")
        || matches!(name, "base:furnace" | "base:warehouse")
        || (name.starts_with("base:vault_") && !name.starts_with("base:vault_ore"))
        || machine_block_names().any(|n| n == name)
}

/// 方块能不能被封存：认得、挖得动、不是流体、不带自己的状态。
fn sealable(blocks: &dyn BlockRegistry, name: &str) -> bool {
    blocks.lookup(name).is_some_and(|id| {
        let liquid = blocks.def(id).is_none_or(|d| d.liquid);
        !liquid && blocks.break_ms(id) != UNBREAKABLE && !stateful(name)
    })
}

/// 做成的一步。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegionDone {
    /// 封存了这么多个方块。
    Sealed(usize),
    /// 放回了 `placed` 个，另有 `skipped` 个本局不认识、丢掉了。
    Unsealed {
        /// 放回的个数。
        placed: usize,
        /// 跳过的个数。
        skipped: usize,
    },
}

/// 一次右键要落地的全部改动。
#[derive(Clone, Debug)]
pub struct RegionPlan {
    /// 要写的格子与方块名。
    pub edits: Vec<(BlockPos, String)>,
    /// 手上那张盘换成的样子。
    pub disk: ItemStack,
    /// 做了什么。
    pub done: RegionDone,
}

/// 做不成的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegionError {
    /// 区域本身不满足条件；`placing` 表示这次是在放回。
    Spatial {
        /// 原因。
        error: SpatialError,
        /// 是否在放回。
        placing: bool,
    },
    /// 盘里的内容读不出。
    Corrupt(String),
}

/// 手持 `held` 右键 `port` 处的封存口。手上不是封存盘返回 `None`。
/// `name_at` 给出一格的方块名（空气为 `Some(None)`，未加载为 `None`）；
/// `blocks` 是按名称查方块性质的注册表，也决定本局认得哪些方块。
pub fn region_plan(
    items: &ItemRegistry,
    held: ItemStack,
    port: BlockPos,
    blocks: &dyn BlockRegistry,
    name_at: &dyn Fn(BlockPos) -> Option<Option<String>>,
) -> Option<Result<RegionPlan, RegionError>> {
    let tier = region_tier(&items.get(held.item).key)?;
    let edge = edge_of(tier)? as i32;
    let origin = port.offset([-(edge / 2), 1, -(edge / 2)]);
    let spatial = |placing| move |error| RegionError::Spatial { error, placing };
    let Some(bytes) = items.entry(held, REGION_ENTRY) else {
        let sealed = Capsule::plan_seal(origin, tier, name_at, &|n| sealable(blocks, n)).map(
            |(c, taken)| RegionPlan {
                edits: taken
                    .into_iter()
                    .map(|p| (p, AIR_NAME.to_owned()))
                    .collect(),
                disk: items.with_entry(held, REGION_ENTRY, Some(c.to_bytes())),
                done: RegionDone::Sealed(c.blocks()),
            },
        );
        return Some(sealed.map_err(spatial(false)));
    };
    let capsule = match Capsule::from_bytes(&bytes) {
        Ok(c) => c,
        Err(e) => return Some(Err(RegionError::Corrupt(e.to_string()))),
    };
    let planned = capsule.plan_unseal(origin, name_at).map(|writes| {
        let all = writes.len();
        let edits: Vec<_> = writes
            .into_iter()
            .filter(|(_, n)| blocks.lookup(n).is_some())
            .map(|(p, n)| (p, n.to_owned()))
            .collect();
        RegionPlan {
            done: RegionDone::Unsealed {
                placed: capsule.blocks(),
                skipped: all - edits.len(),
            },
            edits,
            disk: items.with_entry(held, REGION_ENTRY, None),
        }
    });
    Some(planned.map_err(spatial(true)))
}

/// 单机把 [`RegionPlan::edits`] 落进世界。服务端不用它，改动走地形域提交。
pub fn region_apply(world: &mut World, blocks: &dyn BlockRegistry, edits: &[(BlockPos, String)]) {
    for (pos, name) in edits {
        if let Some(id) = blocks.lookup(name) {
            world.set_block(*pos, id);
        }
    }
}
