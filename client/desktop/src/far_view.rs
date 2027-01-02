//! 超远视距的装配：后台线程按世界生成规则算高度场，走远了就换一张。

use crate::block_colors::BlockColors;
use mw_graphics::Renderer;
use mw_horizon::{Bed, Cell as Spot, Feed, Field, Horizon, Tree, CELL, ID, REACH};
use mw_play::{Canopy, FarTerrain, VoxelGame};
use mw_world::{coord, Coord};
use std::cell::{Cell, RefCell};
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender};
use std::sync::{Arc, Weak};

mod cache;
mod cache_codec;
mod cache_disk;
#[cfg(test)]
mod cache_tests;
mod city;
#[cfg(test)]
mod continent_flight;

use cache::buildings::{Buildings, Snapshot};
type Request = ([Coord; 2], Weak<()>, Option<cache_disk::Key>, Arc<Snapshot>);

type Ready = Receiver<(Weak<()>, Field)>;

struct Requests {
    send: Sender<Request>,
    current: Arc<()>,
    key: Option<cache_disk::Key>,
    builds: Arc<Snapshot>,
}

impl Requests {
    // 只有当前请求持有强引用。换世界丢弃整个状态时也会取消后台取样。
    fn send(&mut self, center: [Coord; 2]) -> bool {
        self.current = Arc::new(());
        self.send
            .send((
                center,
                Arc::downgrade(&self.current),
                self.key,
                self.builds.clone(),
            ))
            .is_ok()
    }
}

/// 离上次中心超过这么远（方块）就重算。
const RECENTER: i32 = 384;

mod aerial;
#[cfg(test)]
mod aerial_tests;
mod drive;
mod outer;
mod stream;
mod surface;
mod tiles;
pub(crate) use drive::prepare;
use drive::{fog_range, frame, wait};
pub(crate) use stream::remote::bind_remote;

mod identity;
use identity::{colors, world_key, WorldKey};

struct State {
    world: WorldKey,
    sea: Coord,
    feed: Feed,
    flight: Option<aerial::Flight>,
    outer: Option<outer::Outer>,
    surface: Option<surface::Worker>,
    motion: drive::Motion,
    extended: bool,
    ask: Requests,
    ready: Ready,
    buildings: Option<Buildings>,
    center: [Coord; 2],
    /// 要了一张还没收到。
    waiting: bool,
    /// 高空独占画面时暂缓发起近地请求，下降后先补一次。
    paused: bool,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    static BASIC: Cell<bool> = const { Cell::new(false) };
    static FAILED: Cell<bool> = const { Cell::new(false) };
}

const FALLBACK_COLOR: [u8; 3] = [128; 3];

mod worker;
use worker::worker;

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
    stream::remote::reset();
    gpu.remove_scene_effect(ID);
    STATE.set(None);
    FAILED.set(false);
}

/// 按当前档位装上或撤掉远景，并保持数据跟着玩家走。低档以上总是装，最低档看设置；
/// 世界给不出远处地表时什么也不画。
pub fn sync(gpu: &mut Renderer, game: &VoxelGame) {
    let lit = gpu.voxels().is_some_and(|(v, _)| v.tier().lit());
    let want = lit || BASIC.get();
    let world = world_key(game);
    if STATE.with_borrow(|s| s.as_ref().is_some_and(|s| s.world != world)) {
        reset(gpu);
    }
    let installed = STATE.with_borrow(Option::is_some);
    stream::remote::sync(
        gpu,
        game,
        want && game.far_terrain_cache_identity().is_none()
            && game.city_horizon().is_none()
            && crate::far_options::current().enabled,
    );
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
    frame(gpu, game, false);
}

fn install(gpu: &mut Renderer, game: &VoxelGame, terrain: FarTerrain) -> Result<(), String> {
    let terrain = Arc::new(terrain);
    let (colors, color_identity) = colors(game);
    let skyline = game.city_horizon().map(ToOwned::to_owned);
    let colors = Arc::new(colors);
    let surface = skyline
        .is_none()
        .then(|| surface::Worker::new(terrain.clone(), colors.clone()))
        .transpose()?;
    let (mut ask, ready) = worker(Arc::clone(&terrain), colors.clone(), skyline)?;
    let world = world_key(game);
    let sea = terrain.sea();
    ask.key = world.terrain.map(|key| {
        cache_disk::Key::new(key, color_identity ^ world.dimension).with_definition(world.digest)
    });
    let key = identity::fingerprint((world.terrain, world.digest, world.dimension, color_identity));
    let buildings = Buildings::start(game, terrain.clone(), colors.clone(), key);
    let feed = Feed::default();
    feed.borrow_mut().materials = Some(colors.atlas.clone());
    let own = feed.clone();
    gpu.set_scene_effect(ID, |device| Box::new(Horizon::new(device, own)))?;
    let center = here(game);
    let off = std::env::var_os("MW_OUTER").is_some_and(|v| v == "0");
    let outer = if game.city_horizon().is_some() || off {
        None
    } else {
        outer::Outer::start(Arc::clone(&terrain), crate::block_colors::current(), center)
    };
    let flight = (outer.is_some() && std::env::var_os("MW_AERIAL").is_none_or(|s| s != "0"))
        .then(|| aerial::Flight::new(terrain));
    STATE.set(Some(State {
        world,
        sea,
        feed,
        flight,
        outer,
        extended: false,
        surface,
        motion: drive::Motion::default(),
        ask,
        ready,
        buildings,
        center,
        waiting: false,
        paused: true,
    }));
    Ok(())
}

/// 开着远景时，雾要推到远处；返回 `None` 表示照原来的。
pub fn fog(radius_chunks: i32) -> Option<[f32; 2]> {
    if !crate::far_options::current().enabled {
        return None;
    }
    STATE
        .with_borrow(|state| state.as_ref().map(|s| fog_range(radius_chunks, s.extended)))
        .or_else(|| stream::remote::fog(radius_chunks))
}

/// 离屏截图和测速用：按档位装好，并等远景算出来。
pub fn ready(gpu: &mut Renderer, game: &VoxelGame) {
    sync(gpu, game);
    wait(gpu, game);
}
