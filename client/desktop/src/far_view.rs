//! 超远视距的装配：后台线程按世界生成规则算高度场，走远了就换一张。

use crate::block_colors::BlockColors;
use mw_graphics::Renderer;
use mw_horizon::{Bed, Cell as Spot, Feed, Field, Horizon, Tree, CELL, ID, REACH};
use mw_play::{Canopy, FarTerrain, VoxelGame};
use mw_world::{coord, Coord};
use std::cell::{Cell, RefCell};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender};
use std::sync::{Arc, Weak};

mod cache;
mod cache_codec;
mod cache_disk;
#[cfg(test)]
mod cache_tests;

type Request = ([Coord; 2], Weak<()>, Option<cache_disk::Key>);

struct Requests {
    send: Sender<Request>,
    current: Arc<()>,
    key: Option<cache_disk::Key>,
}

impl Requests {
    // 只有当前请求持有强引用。换世界丢弃整个状态时也会取消后台取样。
    fn send(&mut self, center: [Coord; 2]) -> bool {
        self.current = Arc::new(());
        self.send
            .send((center, Arc::downgrade(&self.current), self.key))
            .is_ok()
    }
}

/// 离上次中心超过这么远（方块）就重算。
const RECENTER: i32 = 384;

struct State {
    feed: Feed,
    ask: Requests,
    ready: Receiver<Field>,
    center: [Coord; 2],
    /// 要了一张还没收到。
    waiting: bool,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    static BASIC: Cell<bool> = const { Cell::new(false) };
    static FAILED: Cell<bool> = const { Cell::new(false) };
}

/// 按当前档位的方块表算颜色，和地图同一套算法。
fn colors(game: &VoxelGame) -> (BlockColors, u64) {
    let blocks = game.tile_blocks();
    let (tiles, _) = crate::voxel_pack::tiles_at(Some(32), &blocks, &game.tile_names());
    let colors = BlockColors::from_tiles(&blocks, &tiles);
    let mut names: Vec<_> = blocks.iter().map(|(name, _)| name.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    let mut identity = DefaultHasher::new();
    for name in names {
        (name, colors.get(name).unwrap_or(FALLBACK_COLOR)).hash(&mut identity);
    }
    (colors, identity.finish())
}

const FALLBACK_COLOR: [u8; 3] = [128; 3];

/// 远景里的一棵树。树干偏在哪边由位置定，免得一排排对齐。
fn shape(tree: Canopy, color: [u8; 3], [x, z]: [Coord; 2]) -> Tree {
    let mixed = (x.wrapping_mul(0x1f35_1f35) ^ z.wrapping_mul(0x5f35_6495)) >> 9;
    Tree {
        rise: tree.rise.clamp(1, 63) as u8,
        thick: tree.thick.clamp(1, 15) as u8,
        pointed: tree.pointed,
        nudge: [mixed & 1 == 1, mixed & 2 == 2],
        color,
    }
}

/// 后台线程：收中心点，算好一张远景发回来。发送端丢掉后自己退出。
fn worker(
    terrain: FarTerrain,
    colors: Arc<BlockColors>,
) -> Result<(Requests, Receiver<Field>), String> {
    let (ask, asked) = channel::<Request>();
    let (done, ready) = sync_channel(1);
    std::thread::Builder::new()
        .name("horizon".into())
        .spawn(move || {
            // 取样图和生成器、颜色表、回传通道同寿命，换世界时一并丢弃。
            let mut sampler = Field::sampler();
            let mut saved = None;
            while let Ok(mut request) = asked.recv() {
                while let Ok(newer) = asked.try_recv() {
                    request = newer;
                }
                let (center, token, key) = request;
                let expired = || token.strong_count() == 0;
                if expired() {
                    continue;
                }
                let origin = Field::origin_around(center);
                let cache = saved.get_or_insert_with(|| key.and_then(cache::Cache::open));
                if let Some(cache) = cache.as_mut() {
                    if !cache.recenter(origin, expired) {
                        continue;
                    }
                }
                let span = (REACH * 2.) as Coord;
                // 整平索引包含边缘外的小村，树冠查询只依赖当前格的世界坐标。
                let hamlets =
                    terrain.hamlet_clearings(origin, [origin[0] + span, origin[1] + span]);
                let sample = |x, z| {
                    let paint = |name: &str, shade: u16| {
                        let color = colors.get(name).unwrap_or(FALLBACK_COLOR);
                        color.map(|v| (u16::from(v) * shade / 100) as u8)
                    };
                    // 小村的平地上没有树。
                    if let Some(y) = hamlets.ground_at(x, z) {
                        return Spot {
                            top: (y + 1) as f32,
                            color: paint("base:grass", 100),
                            water: None,
                            tree: None,
                        };
                    }
                    let size = Coord::from(CELL);
                    let tree = (!hamlets.touches(x, z, size))
                        .then(|| terrain.far_tree(x, z, size))
                        .flatten()
                        // 树叶贴图镂空，远看比平均色暗一些。
                        .map(|(tree, leaves)| shape(tree, paint(leaves, 92), [x, z]));
                    let (y, name) = terrain.column(x, z);
                    let water = name.ends_with("water").then(|| {
                        let (bed, name, tone) = terrain.under_water(x, z);
                        Bed {
                            depth: (y - bed).clamp(0, 255) as u8,
                            color: paint(name, 100),
                            tone,
                        }
                    });
                    // 水面比真的略低，和近处重叠的一圈由真水盖住。
                    let above = if water.is_some() { 0.7 } else { 1. };
                    Spot {
                        top: y as f32 + above,
                        color: paint(name, 100),
                        water,
                        tree,
                    }
                };
                let Some(field) = sampler.recenter_until(origin, expired, |x, z| {
                    let build = || sample(x, z);
                    match cache.as_ref() {
                        Some(cache) => cache.sample(x, z, build),
                        None => build(),
                    }
                }) else {
                    continue;
                };
                if !expired() && done.send(field).is_err() {
                    break;
                }
                if let Some(cache) = cache {
                    cache.save();
                }
            }
        })
        .map_err(|e| format!("远景线程起不来：{e}"))?;
    Ok((
        Requests {
            send: ask,
            current: Arc::new(()),
            key: None,
        },
        ready,
    ))
}

fn here(game: &VoxelGame) -> [Coord; 2] {
    let p = game.player().body.pos;
    [p.x.floor() as Coord, p.z.floor() as Coord]
}

/// 玩家在画面设置里打开后，最低档也画。下一帧的 [`sync`] 生效。
pub fn allow_basic(on: bool) {
    BASIC.set(on);
}

/// 换世界时丢掉旧世界的远景。
pub fn reset(gpu: &mut Renderer) {
    gpu.remove_scene_effect(ID);
    STATE.set(None);
    FAILED.set(false);
}

/// 按当前档位装上或撤掉远景，并保持数据跟着玩家走。低档以上总是装，最低档看设置；
/// 世界给不出远处地表时什么也不画。
pub fn sync(gpu: &mut Renderer, game: &VoxelGame) {
    let top = gpu.voxels().is_some_and(|(v, _)| v.layered());
    let want = (top || BASIC.get()) && game.active_dimension().is_main();
    let installed = STATE.with_borrow(Option::is_some);
    if want && !installed && !FAILED.get() {
        if let Some(terrain) = game.far_terrain() {
            if let Err(why) = install(gpu, game, terrain) {
                eprintln!("超远视距用不了：{why}");
                FAILED.set(true);
            }
            crate::voxel_view::fit_fog(gpu, game.view_distance());
        }
    } else if !want && installed {
        gpu.remove_scene_effect(ID);
        STATE.set(None);
        crate::voxel_view::fit_fog(gpu, game.view_distance());
    }
    frame(game);
}

fn install(gpu: &mut Renderer, game: &VoxelGame, terrain: FarTerrain) -> Result<(), String> {
    let (colors, color_identity) = colors(game);
    let (mut ask, ready) = worker(terrain, Arc::new(colors))?;
    ask.key = game
        .far_terrain_cache_identity()
        .map(|world| cache_disk::Key::new(world, color_identity));
    let feed = Feed::default();
    let own = feed.clone();
    gpu.set_scene_effect(ID, |device| Box::new(Horizon::new(device, own)))?;
    let center = here(game);
    let _ = ask.send(center);
    STATE.set(Some(State {
        feed,
        ask,
        ready,
        center,
        waiting: true,
    }));
    Ok(())
}

/// 开着远景时，雾要推到远处；返回 `None` 表示照原来的。
pub fn fog(radius_chunks: i32) -> Option<[f32; 2]> {
    STATE.with_borrow(|state| state.as_ref().map(|_| fog_range(radius_chunks)))
}

/// 走远了就重算，算好了交给渲染端。
fn frame(game: &VoxelGame) {
    STATE.with_borrow_mut(|state| {
        let Some(state) = state else {
            return;
        };
        let at = here(game);
        if (0..2).any(|i| (at[i] - state.center[i]).abs() > coord(RECENTER)) {
            state.feed.borrow_mut().field = None;
            state.center = at;
            state.waiting = state.ask.send(at);
        }
        let radius = game.view_distance();
        let mut inbox = state.feed.borrow_mut();
        // 刚传送完区块没到时，远景从实际画到的地方接手，不在视距边上切出一圈侧壁。
        inbox.near = game.drawn_reach();
        inbox.floor = Some(game.loaded_floor() as f32 + 16.);
        inbox.fog = fog_range(radius);
        // 近处水面比整格低 0.225。
        inbox.sea = (FarTerrain::SEA + 1) as f32 - 0.225;
        // 计算期间可能又跨过了阈值，只接收仍在请求的那张图。
        let origin = Field::origin_around(state.center);
        if let Some(field) = state.ready.try_iter().find(|f| f.origin == origin) {
            inbox.field = Some(field);
            state.waiting = false;
        }
    });
}

fn fog_range(radius_chunks: i32) -> [f32; 2] {
    [radius_chunks as f32 * 16. * 0.8, REACH * 0.95]
}

/// 离屏截图和测速用：按档位装好，并等远景算出来。
pub fn ready(gpu: &mut Renderer, game: &VoxelGame) {
    sync(gpu, game);
    wait(game);
}

/// 等到要的那张远景算好。
fn wait(game: &VoxelGame) {
    STATE.with_borrow_mut(|state| {
        if let Some(state) = state.as_mut().filter(|s| s.waiting) {
            let origin = Field::origin_around(state.center);
            if let Some(field) = state.ready.iter().find(|f| f.origin == origin) {
                state.feed.borrow_mut().field = Some(field);
                state.waiting = false;
            }
        }
    });
    frame(game);
}
