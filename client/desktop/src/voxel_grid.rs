//! 把相机周围加载和改动的区块送进渲染器的体素网格，并算好每种方块的颜色、发光和贴图。
//! 高档和最高档的倒影和实验版的间接光共用这一份；没人要用时什么也不做。

mod lamps;
mod shapes;
mod table;

use mw_graphics::grid::{cell, links, GridWriter, UploadStats, CELLS};
use mw_graphics::Renderer;
use mw_play::{FrameOutput, VoxelGame};
use mw_world::{BlockPos, ChunkPos, Coord};
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

mod queue;
use queue::Queue;
use table::Table;
pub(crate) use table::{build as prepare_materials, Prepared};

/// 每帧读区块最多花这么久，至少读一个。
const PER_FRAME: Duration = Duration::from_micros(300);

mod window;
use window::{in_window, Coverage};

struct State {
    /// 写进的是哪一张网格。渲染器换了新的就要从头写。
    serial: u64,
    table: Table,
    queue: Queue,
    /// 相机所在区块，网格窗口以它为中心。
    center: [Coord; 3],
    /// 已经送进网格的区块。
    resident: BTreeSet<[Coord; 3]>,
    /// 读取成功时覆盖全部 4096 格，每帧反复使用这一块。
    cells: Box<[u32; CELLS]>,
}

impl State {
    /// 排队等读。有方块却还没读到的区块先在网格里记一笔；全是空气的本来就看得穿，不用记。
    fn queue(&mut self, grid: &mut GridWriter<'_>, game: &VoxelGame, key: [Coord; 3]) {
        let coverage = in_window(grid.range(), self.center, key);
        if coverage == Coverage::Outside {
            return;
        }
        let known = self.resident.contains(&key);
        let [x, y, z] = key;
        if self.queue.push(key, known) && !known && game.has_blocks(ChunkPos { x, y, z }) {
            if coverage == Coverage::Near {
                grid.expect(key);
            } else {
                grid.expect_distant(key);
            }
        }
    }

    fn drop_chunk(&mut self, grid: &mut GridWriter<'_>, key: [Coord; 3]) {
        let waiting = self.queue.cancel(key);
        if self.resident.remove(&key) || waiting {
            grid.remove(key);
        }
    }

    /// 相机换了区块：撤掉出窗口的，补上进窗口的。
    fn recenter(&mut self, grid: &mut GridWriter<'_>, game: &VoxelGame) {
        let center = chunk_of(game);
        if center == self.center {
            return;
        }
        let before = self.center;
        self.center = center;
        let mut gone = Vec::new();
        let mut entering = Vec::new();
        for &key in self.resident.iter().chain(self.queue.iter()) {
            let old = in_window(grid.range(), before, key);
            let new = in_window(grid.range(), center, key);
            match (old, new) {
                (_, Coverage::Outside) => gone.push(key),
                (Coverage::Near, Coverage::Far) => grid.release_fine(key),
                (Coverage::Far, Coverage::Near) => entering.push(key),
                _ => {}
            }
        }
        for key in gone {
            self.drop_chunk(grid, key);
        }
        // 细节重读走已有的更新预算，交接期间粗砖仍可遮挡。
        for key in entering {
            self.queue.push(key, true);
        }
        self.queue_loaded(grid, game);
    }

    /// 远距最多覆盖 64³ 个区块，只访问已加载的，避免全窗口探测。
    fn queue_loaded(&mut self, grid: &mut GridWriter<'_>, game: &VoxelGame) {
        if grid.range().outer == 0 {
            for key in window::standard(self.center) {
                let [x, y, z] = key;
                if !self.resident.contains(&key) && game.is_chunk_loaded(ChunkPos { x, y, z }) {
                    self.queue(grid, game, key);
                }
            }
        } else {
            for ChunkPos { x, y, z } in game.loaded_chunks() {
                let key = [x, y, z];
                if !self.resident.contains(&key) {
                    self.queue(grid, game, key);
                }
            }
        }
        crate::probe::timed("grid.queue.sort", || self.queue.sort(self.center));
    }
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn chunk_of(game: &VoxelGame) -> [Coord; 3] {
    game.player()
        .body
        .pos
        .to_array()
        .map(|v| (v.floor() as Coord).div_euclid(16))
}

/// 加载页最后一次跟随出生点后再装表。渲染器若已降档，不为用不到的网格分配显存。
pub(crate) fn warm(gpu: &mut Renderer, game: &VoxelGame, prepared: Prepared) {
    let state = gpu.grid_writer().map(|mut grid| {
        let (state, stats) = grid.batch(|grid| start(grid, game, prepared));
        report_upload(stats);
        state
    });
    STATE.set(state);
}

fn start(grid: &mut GridWriter<'_>, game: &VoxelGame, prepared: Prepared) -> State {
    let Prepared {
        table,
        materials,
        shapes,
    } = prepared;
    crate::probe::timed("grid.materials", || {
        grid.set_shaped_materials(materials, shapes)
    });
    let mut new = State {
        serial: grid.serial(),
        table,
        queue: Queue::default(),
        center: chunk_of(game),
        resident: BTreeSet::new(),
        cells: Box::new([0; CELLS]),
    };
    crate::probe::timed("grid.queue", || new.queue_loaded(grid, game));
    new
}

fn read(
    game: &VoxelGame,
    table: &Table,
    [x, y, z]: [Coord; 3],
    cells: &mut [u32; CELLS],
    fine: bool,
) -> bool {
    game.each_cell(ChunkPos { x, y, z }, |i, block, light| {
        cells[i] = table.cell(block) | cell(0, light >> 4, light & 15);
        if fine && table.has_arms(block) {
            let (a, b, c) = (
                (i % 16) as Coord,
                (i / 256) as Coord,
                (i / 16 % 16) as Coord,
            );
            let at = BlockPos::new(x * 16 + a, y * 16 + b, z * 16 + c);
            cells[i] |= links(game.links(at));
        }
    })
}

fn report_upload(stats: UploadStats) {
    if let Some(hub) = crate::probe::telemetry_hub() {
        hub.gauge("grid.upload.bytes", stats.bytes as f64);
        hub.gauge("grid.upload.writes", stats.writes as f64);
    }
}

/// 每帧在区块网格上传之前调用：重建过网格的区块重读，卸载的清掉。
pub fn update(gpu: &mut Renderer, game: &VoxelGame, out: &FrameOutput) {
    STATE.with_borrow_mut(|slot| {
        let Some(mut grid) = gpu.grid_writer() else {
            *slot = None;
            report_upload(UploadStats::default());
            return;
        };
        let (_, stats) = crate::probe::timed("grid.upload.batch", || {
            grid.batch(|grid| {
                if slot.as_ref().is_some_and(|s| s.serial != grid.serial()) {
                    *slot = None;
                }
                // 远程连接、运行中换档或重建网格没有加载页的交接，仍按当前世界即时重建。
                let state = slot.get_or_insert_with(|| {
                    let prepared = crate::probe::timed("upload.table", || table::build(game));
                    start(grid, game, prepared)
                });
                for &key in &out.removed {
                    state.drop_chunk(grid, key);
                }
                state.recenter(grid, game);
                for mesh in &out.meshes {
                    state.queue(grid, game, mesh.key.map(|v| v as Coord));
                }
                crate::probe::timed("grid.backlog", || {
                    let start = Instant::now();
                    while let Some(key) = state.queue.pop() {
                        let distant = in_window(grid.range(), state.center, key) == Coverage::Far;
                        if read(game, &state.table, key, &mut state.cells, !distant) {
                            if distant {
                                grid.set_distant(key, &state.cells);
                            } else {
                                grid.set(key, &state.cells);
                            }
                            state.resident.insert(key);
                        } else {
                            state.resident.remove(&key);
                            grid.remove(key);
                        }
                        if start.elapsed() >= PER_FRAME {
                            break;
                        }
                    }
                });
            })
        });
        report_upload(stats);
    });
}

/// 还有区块等着送进网格。离屏截图要等它清空。
pub fn busy() -> bool {
    STATE.with_borrow(|state| state.as_ref().is_some_and(|s| !s.queue.is_empty()))
}
