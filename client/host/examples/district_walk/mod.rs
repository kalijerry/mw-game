//! 只读制作存档。路径规划给出目标点，实际到达由正式玩家控制器判定。
use super::{read_request_line, Bounds};
use anyhow::{ensure, Context, Result};
use glam::DVec3;
use mw_network::authority::block_definitions;
use mw_network::save_read::{block_registry, validate_save_metadata};
use mw_player::{PlayerConfig, WorldView};
use mw_save::{read_world_meta, ChunkStore, DirStore};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Coord, AIR};
use serde_json::json;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::io::{self, BufRead, Write};
use std::path::Path;

mod distance;
mod plan;
mod travel;

const RETRIES: usize = 12;
const DOOR_BATCH_AREA: u128 = 4_194_304;
const LARGE_DOOR_BATCH: usize = 1024;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
struct Stop {
    x: Coord,
    y_mm: i64,
    z: Coord,
}

impl Stop {
    fn cell(x: Coord, y: Coord, z: Coord) -> Self {
        Self {
            x,
            y_mm: y * 1000,
            z,
        }
    }

    fn feet(self) -> DVec3 {
        DVec3::new(
            self.x as f64 + 0.5,
            self.y_mm as f64 / 1000.0,
            self.z as f64 + 0.5,
        )
    }
}

#[derive(Clone, Copy)]
struct Door {
    index: usize,
    outside_xz: [Coord; 2],
    threshold: Stop,
    inside: Stop,
}

fn read_doors(input: &mut impl BufRead, bounds: Bounds) -> Result<Vec<Door>> {
    let mut doors = Vec::new();
    let mut line = String::new();
    while read_request_line(input, &mut line, 1024)? {
        let values: Vec<i64> = line
            .split_whitespace()
            .map(str::parse)
            .collect::<Result<_, _>>()?;
        let [index, x, y, z, dx, dz]: [Coord; 6] =
            values.try_into().ok().context("入口需要编号、坐标和门向")?;
        ensure!(
            matches!((dx, dz), (1 | -1, 0) | (0, 1 | -1)),
            "入口门向无效"
        );
        ensure!(bounds.contains(x, z) && (1..383).contains(&y), "入口越界");
        let outside_xz = [x + dx, z + dz];
        if bounds.contains(outside_xz[0], outside_xz[1]) && bounds.contains(x - dx, z - dz) {
            doors.try_reserve(1)?;
            doors.push(Door {
                index: usize::try_from(index)?,
                outside_xz,
                threshold: Stop::cell(x, y, z),
                inside: Stop::cell(x - dx, y, z - dz),
            });
        }
    }
    ensure!(!doors.is_empty(), "没有有效入口");
    Ok(doors)
}

struct SavedBlocks {
    bounds: Bounds,
    store: RefCell<DirStore>,
    chunks: RefCell<HashMap<ChunkPos, Option<Chunk>>>,
    names: Vec<Option<BlockId>>,
    issue: RefCell<Option<String>>,
}

impl SavedBlocks {
    fn check(&self) -> Result<()> {
        if let Some(message) = self.issue.borrow().as_ref() {
            anyhow::bail!("{message}");
        }
        let store = self.store.borrow();
        ensure!(
            !store.fell_back() && store.problems().is_empty(),
            "存档区域异常或发生回退"
        );
        Ok(())
    }
}

impl BlockAccess for SavedBlocks {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        if !self.bounds.contains(pos.x, pos.z) || !(0..384).contains(&pos.y) {
            return None;
        }
        let chunk = pos.chunk();
        let mut chunks = self.chunks.borrow_mut();
        let found =
            chunks
                .entry(chunk)
                .or_insert_with(|| match self.store.borrow_mut().get(chunk) {
                    Ok(value) => value,
                    Err(error) => {
                        self.issue
                            .borrow_mut()
                            .get_or_insert_with(|| format!("读取区块 {chunk:?}: {error}"));
                        None
                    }
                });
        match found {
            Some(data) => {
                let saved = data.get(pos.local());
                let id = self.names.get(saved.0 as usize).copied().flatten();
                if id.is_none() {
                    self.issue
                        .borrow_mut()
                        .get_or_insert_with(|| format!("未登记的碰撞方块 {saved:?} @ {pos:?}"));
                }
                id
            }
            None if chunk.y > 4 => Some(AIR), // 平坦街区空柱可省略高层空气区块。
            None => {
                self.issue
                    .borrow_mut()
                    .get_or_insert_with(|| format!("地面区块缺失 {chunk:?}"));
                None
            }
        }
    }
}

pub(super) fn run(dir: &Path, input: &mut impl BufRead) -> Result<()> {
    let _lock = mw_migrate::SaveLock::acquire(dir)?;
    let meta = read_world_meta(dir)?;
    validate_save_metadata(dir, &meta)?;
    let bounds = Bounds::from_meta(&meta)?;
    let mut doors = read_doors(input, bounds)?;
    ensure!(meta.records.contains_key(super::KEY), "来源不是街区存档");
    ensure!(
        meta.records
            .get("generator.preset")
            .is_some_and(|p| p == "flat"),
        "街区预设无效"
    );
    let [x, y, z] = meta.spawn.context("缺少出生点")?;
    ensure!(bounds.contains(x, z) && (1..383).contains(&y), "出生点越界");
    let spawn = Stop::cell(x, y, z);
    let saved = block_registry(meta.names.names().iter().map(String::as_str))?;
    let registry = block_definitions()?;
    let store = DirStore::open_readonly(dir, &saved)?;
    ensure!(
        store.domain_file_name("players").is_none() && store.domain_file_name("actors").is_none(),
        "不接受已游玩的存档"
    );
    let blocks = SavedBlocks {
        bounds,
        store: RefCell::new(store),
        chunks: RefCell::new(HashMap::new()),
        names: meta
            .names
            .names()
            .iter()
            .map(|name| registry.lookup(name))
            .collect(),
        issue: RefCell::new(None),
    };
    let view = WorldView::new(&blocks, registry);
    let cfg = PlayerConfig::default();
    ensure!(
        plan::standable(&view, &cfg, spawn),
        "出生点缺少实际支撑或净空 @ {:?}",
        spawn.feet()
    );
    let batch_size = if bounds.area() > DOOR_BATCH_AREA || doors.len() > 65_536 {
        doors.sort_by_key(|door| {
            let [x, z] = door.outside_xz;
            x.abs_diff(spawn.x) + z.abs_diff(spawn.z)
        });
        LARGE_DOOR_BATCH
    } else {
        doors.len()
    };
    let mut banned = HashSet::new();
    let mut failures = Vec::new();
    let mut unusable = Vec::new();
    let mut search_limit = false;
    let mut out = io::stdout().lock();
    for candidates in doors.chunks(batch_size) {
        let mut planner = plan::Planner::new(&view, &cfg, candidates, bounds);
        while failures.len() < RETRIES {
            let Some(path) = planner.search(spawn, &banned) else {
                break;
            };
            match travel::walk(&view, &cfg, spawn, &path) {
                Ok(mut evidence) => {
                    blocks.check()?;
                    evidence["retries"] = json!(failures);
                    writeln!(out, "{evidence}")?;
                    return Ok(());
                }
                Err((edge, evidence)) => {
                    banned.insert(edge);
                    failures.push(evidence);
                }
            }
        }
        search_limit |= planner.search_limit();
        unusable.extend(planner.into_unusable());
        blocks.check()?;
        if failures.len() >= RETRIES {
            break;
        }
    }
    writeln!(
        out,
        "{}",
        json!({"ok": false, "reason": "no_walk", "spawn": spawn.feet().to_array(),
        "retries": failures, "unusable_entries": unusable, "search_limit": search_limit})
    )?;
    anyhow::bail!("原生实走无法到达任一门内")
}
