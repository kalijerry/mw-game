//! 无种子的桌面远景。只有完整且已向当前权威端复核的低精度覆盖才能挂入画面。
mod sample;

use super::super::{colors, drive, here, Feed, Field, Horizon, Renderer, VoxelGame, ID, RECENTER};
use mw_net::{far::Link, NetSession, RemoteChunkSource};
use mw_world::Coord;
use std::cell::RefCell;
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{Arc, Weak};

thread_local! {
    static BOUND: RefCell<Weak<RemoteChunkSource>> = const {RefCell::new(Weak::new())};
    static REMOTE: RefCell<Option<Remote>> = const {RefCell::new(None)};
}

struct Remote {
    link: Weak<Link>,
    ask: SyncSender<[Coord; 2]>,
    ready: Receiver<Option<Field>>,
    center: [Coord; 2],
    feed: Feed,
    shown: bool,
}

/// 在进服回复落地时绑定。弱引用不延长旧游戏局寿命，重建渲染器时仍能取回当前订阅。
pub(crate) fn bind_remote(session: &NetSession, no_seed: bool) {
    BOUND.set(if no_seed {
        Arc::downgrade(&session.chunk_source())
    } else {
        Weak::new()
    });
}

pub(crate) fn reset() {
    REMOTE.set(None);
}

pub(crate) fn fog(radius: i32) -> Option<[f32; 2]> {
    REMOTE.with_borrow(|s| {
        s.as_ref()
            .filter(|s| s.shown)
            .map(|_| drive::fog_range(radius, false))
    })
}

impl Remote {
    fn start(game: &VoxelGame, link: &Arc<Link>) -> Option<Self> {
        let (ask, requests) = sync_channel(1);
        let (done, ready) = sync_channel(1);
        let center = here(game);
        let (colors, _) = colors(game);
        let feed = Feed::default();
        let owned = Arc::downgrade(link);
        std::thread::Builder::new()
            .name("far-stream".into())
            .spawn(move || sample::run(owned, colors, requests, done))
            .ok()?;
        ask.try_send(center).ok()?;
        Some(Self {
            link: Arc::downgrade(link),
            ask,
            ready,
            center,
            feed,
            shown: false,
        })
    }
}

pub(crate) fn sync(gpu: &mut Renderer, game: &VoxelGame, want: bool) {
    let link = BOUND
        .with_borrow(|s| s.upgrade())
        .and_then(|s| s.far_link())
        .filter(|link| want && link.dimension() == game.active_dimension().as_str());
    let changed = REMOTE.with_borrow_mut(|slot| {
        let mut changed = false;
        if slot.as_ref().is_some_and(|old| {
            link.as_ref()
                .is_none_or(|link| !old.link.ptr_eq(&Arc::downgrade(link)))
        }) {
            if slot.take().is_some_and(|s| s.shown) {
                gpu.remove_scene_effect(ID);
                changed = true;
            }
        }
        let Some(link) = link else {
            return changed;
        };
        if slot.is_none() {
            *slot = Remote::start(game, &link);
        }
        let Some(state) = slot else {
            return changed;
        };
        let at = here(game);
        if (0..2).any(|i| at[i].abs_diff(state.center[i]) > RECENTER as u64)
            && state.ask.try_send(at).is_ok()
        {
            state.center = at;
        }
        if let Ok(field) = state.ready.try_recv() {
            let Some(field) = field else {
                if state.shown {
                    gpu.remove_scene_effect(ID);
                    state.shown = false;
                    changed = true;
                }
                return changed;
            };
            if field.origin == Field::origin_around(state.center) {
                if !state.shown {
                    let own = state.feed.clone();
                    if gpu
                        .set_scene_effect(ID, |device| Box::new(Horizon::new(device, own)))
                        .is_err()
                    {
                        return changed;
                    }
                    state.shown = true;
                    changed = true;
                }
                state.feed.borrow_mut().field = Some(field);
            }
        }
        let mut inbox = state.feed.borrow_mut();
        drive::configure(&mut inbox);
        inbox.near = 0.;
        inbox.floor = Some(game.loaded_floor() as f32 + 16.);
        inbox.sea = mw_play::FarTerrain::SEA as f32 + 0.775;
        let previous = inbox.fog;
        inbox.fog = drive::fog_range(game.view_distance(), false);
        changed || previous != inbox.fog
    });
    if changed {
        crate::voxel_view::fit_fog(gpu, game.view_distance());
    }
}
