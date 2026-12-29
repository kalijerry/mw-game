//! 十万格级海试的固定水域、船身和区块授权。
mod link;
pub(super) use link::Client;

use anyhow::{anyhow, Context, Result};
use mw_coord::Coord;
use mw_network::authority::{hash_ticket, AuthorityGrants, CommandPerm};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::PlayerId;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;

pub const HELM: [Coord; 3] = [14, 46, 0];
pub const DECK: [Coord; 3] = [17, 45, 1];
pub const DRIVER: [u8; 32] = [60; 32];
pub const OBSERVER: [u8; 32] = [61; 32];

const KEEL: Coord = 14;
const HULL: &str = "base:steel_hull_welded";
const PLANK: &str = "base:planks";

pub fn grants(path: &Path) -> Result<AuthorityGrants> {
    let hex = |ticket| {
        hash_ticket(ticket)
            .iter()
            .fold(String::new(), |mut hex, byte| {
                write!(hex, "{byte:02x}").unwrap();
                hex
            })
    };
    let (driver, observer) = (hex(&DRIVER), hex(&OBSERVER));
    // 旁观者只有出生区块的精确写权，船身其余区块只读。
    let mut access = format!(
        "revision 1\nregion 7 edit -3 -1 -8 3 3 8\nregion 8 read -3 -1 -8 3 3 8\n{observer} 8 1 0 2 0\n"
    );
    // 船在水中的原始方块可编辑。它甲板外上方的 y=3 留在盘上，特意不预载。
    for x in -2..=1 {
        for y in 0..=2 {
            for z in -6..=6 {
                writeln!(access, "{driver} 7 1 {x} {y} {z}")?;
            }
        }
    }
    std::fs::write(path, access)?;
    let (_, mut grants) = AuthorityGrants::from_access_file(path)?;
    grants.grant_commands(PlayerId(7), vec![CommandPerm::Give, CommandPerm::Creative]);
    Ok(grants)
}

pub fn shipyard(dir: &Path) -> Result<(Registry, usize)> {
    let mut blocks = Registry::new();
    let as_error = |err: String| anyhow!(err);
    mw_worldgen::Palette::register(&mut blocks).map_err(as_error)?;
    mw_sandbox::blocks::register_basic_blocks(&mut blocks).map_err(as_error)?;
    mw_sandbox::construction::register_construction_blocks(&mut blocks).map_err(as_error)?;
    mw_packs::vehicle::register_blocks(&mut blocks).map_err(as_error)?;
    let id = |name: &str| blocks.lookup(name).with_context(|| format!("缺少 {name}"));
    let plate = blocks.variant(id(HULL)?, 2).context("沿船身铺的钢板")?;
    let water = id("base:water")?;
    let planks = id(PLANK)?;
    let helm = blocks
        .variant(id(mw_fleet::CORE)?, 2)
        .context("向北的驾驶座")?;
    let engine = id(mw_fleet::ENGINE)?;
    let propeller = id(mw_fleet::PROPELLER)?;
    let mut sea = BTreeMap::new();
    // 边缘是一片可接续加载的同深度水域，上方在盘上预存空区块。
    let mut surface = Chunk::default();
    for x in 0..16 {
        for y in 0..9 {
            for z in 0..16 {
                surface.set(LocalPos::new(x, y, z), water);
            }
        }
    }
    let deep = Chunk::filled(water);
    for x in -3..=3 {
        for y in -1..=3 {
            for z in -8..=8 {
                let chunk = match y {
                    -1 | 0 => deep.clone(),
                    1 => surface.clone(),
                    _ => Chunk::default(),
                };
                sea.insert(ChunkPos::new(x, y, z), chunk);
            }
        }
    }

    let mut total = 0;
    let mut put = |x, y, z, id| {
        let at = BlockPos::new(x, y, z);
        sea.get_mut(&at.chunk())
            .expect("船台区块")
            .set(at.local(), id);
        total += 1;
    };
    for z in -94..=95 {
        for y in KEEL..=DECK[1] {
            for x in -25..=26 {
                let skin = x == -25 || x == 26 || z == -94 || z == 95 || y == KEEL || y == DECK[1];
                if skin {
                    put(x, y, z, plate);
                } else if (y - KEEL) % 6 == 0 || z % 8 == 0 {
                    put(x, y, z, planks);
                }
            }
        }
    }
    let [x, y, z] = HELM;
    put(x, y, z, helm);
    for x in -12..=13 {
        for z in 34..=57 {
            put(x, y, z, engine);
        }
    }
    for x in [-8, -6, -4, -2, 3, 5, 7, 9] {
        put(x, 17, 96, propeller);
    }
    assert!(total >= 100_000, "固定船身只有 {total} 格");
    let meta = WorldMeta {
        spawn: Some([HELM[0], HELM[1], 2]),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    store.begin_batch();
    for (pos, chunk) in &sea {
        store.put(*pos, chunk);
    }
    store.flush()?;
    Ok((blocks, total))
}
