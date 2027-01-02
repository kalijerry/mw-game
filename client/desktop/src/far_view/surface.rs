//! 随相机滑动的逐方块窗口。仅补齐新进入的整片，补齐后才替换上一帧可见的数据。
use super::{BlockColors, Coord, FarTerrain};
use mw_horizon::SurfacePatch;
use mw_play::HamletClearings;
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender};
use std::sync::{Arc, Weak};

const STEP: Coord = 64;
const SIDE: Coord = SurfacePatch::SIDE as Coord;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Window {
    center: [Coord; 2],
    caves: bool,
}

impl Window {
    fn origin(self) -> [Coord; 2] {
        // 与高度场的格界对齐；在世界格里定位，移动浮点原点时无需重建。
        self.center
            .map(|v| v - SIDE / 2 + Coord::from(mw_horizon::CELL) / 2)
    }

    fn near(self, at: [Coord; 2]) -> bool {
        (0..2).all(|i| self.center[i].abs_diff(at[i]) <= (STEP * 3 / 4) as u64)
    }
}

type Request = (Window, Weak<()>);

pub(super) struct Worker {
    ask: Sender<Request>,
    latest: Option<Window>,
    waiting: bool,
    token: Arc<()>,
    ready: Receiver<(Window, SurfacePatch)>,
}

impl Worker {
    pub(super) fn new(terrain: Arc<FarTerrain>, colors: Arc<BlockColors>) -> Result<Self, String> {
        let (ask, requests) = channel::<Request>();
        let (send, ready) = sync_channel(1);
        std::thread::Builder::new()
            .name("horizon-surface".into())
            .spawn(move || {
                let mut old: Option<(Window, SurfacePatch)> = None;
                while let Ok((window, token)) = requests.recv() {
                    let expired = || token.strong_count() == 0;
                    if expired() {
                        continue;
                    }
                    let previous = old
                        .as_ref()
                        .filter(|(w, _)| w.caves == window.caves)
                        .map(|(_, patch)| patch);
                    let Some(patch) = build(window, &terrain, &colors, previous, expired) else {
                        continue;
                    };
                    old = Some((window, patch.clone()));
                    if !expired() && send.send((window, patch)).is_err() {
                        break;
                    }
                }
            })
            .map_err(|e| format!("远景地表线程起不来：{e}"))?;
        Ok(Self {
            ask,
            latest: None,
            waiting: false,
            token: Arc::default(),
            ready,
        })
    }

    pub(super) fn update(
        &mut self,
        at: [Coord; 2],
        wait: bool,
        paused: bool,
        inbox: &mut mw_horizon::Inbox,
    ) {
        // 只依赖本帧传给画面的参数，低档关闭所有逐格细节时不再补采窗口。
        let caves = inbox.range.get_or_insert([512., 1e8, 0.])[2] > 0.;
        if paused || !inbox.surface_enabled() {
            if self.latest.take().is_some() {
                self.token = Arc::default();
            }
            return;
        }
        if !self.latest.is_some_and(|w| w.near(at) && w.caves == caves) {
            let center = at.map(|v| (v + STEP / 2).div_euclid(STEP) * STEP);
            let window = Window { center, caves };
            self.latest = Some(window);
            self.token = Arc::default();
            self.waiting = self.ask.send((window, Arc::downgrade(&self.token))).is_ok();
        }
        // 只在离屏验收中等齐本次细节，已交付的窗口不会重复等待。
        while self.waiting {
            let next = if wait {
                self.ready.recv().ok()
            } else {
                self.ready.try_recv().ok()
            };
            let Some((window, patch)) = next else { break };
            if Some(window) == self.latest {
                self.waiting = false;
                inbox.surface = Some(patch);
            }
        }
    }
}

fn build(
    window: Window,
    terrain: &FarTerrain,
    colors: &BlockColors,
    previous: Option<&SurfacePatch>,
    expired: impl Fn() -> bool,
) -> Option<SurfacePatch> {
    let origin = window.origin();
    let mut patch = SurfacePatch::new(origin, previous);
    // 预留窗口外的树根和邻高；树冠跨片时只写入当前片。
    let clearings = terrain.hamlet_clearings(origin.map(|v| v - 8), origin.map(|v| v + SIDE + 8));
    for dz in (0..SIDE).step_by(STEP as usize) {
        for dx in (0..SIDE).step_by(STEP as usize) {
            if expired() {
                return None;
            }
            let min = [origin[0] + dx, origin[1] + dz];
            if patch.filled(min) {
                continue;
            }
            let max = min.map(|v| v + STEP);
            ground(terrain, colors, &clearings, min, window.caves, &mut patch);
            let mut previous_leaf: Option<(&str, [u8; 3])> = None;
            terrain.forest(min, max, &clearings, |at, lo, hi, leaves| {
                let rgb = leaves.map(|name| {
                    if let Some((_, rgb)) = previous_leaf.filter(|&(last, _)| last == name) {
                        return rgb;
                    }
                    let rgb = colors.of(name).map(|c| (u16::from(c) * 92 / 100) as u8);
                    previous_leaf = Some((name, rgb));
                    rgb
                });
                patch.tree(at, lo, hi, rgb);
            });
        }
    }
    if expired() {
        return None;
    }
    patch.finish();
    Some(patch)
}

fn ground(
    terrain: &FarTerrain,
    colors: &BlockColors,
    clearings: &HamletClearings,
    [x0, z0]: [Coord; 2],
    caves: bool,
    patch: &mut SurfacePatch,
) {
    // 关闭洞口时既不采邻列，也不分配邻高表。
    let mut heights = if caves {
        Vec::with_capacity((STEP * STEP) as usize)
    } else {
        Vec::new()
    };
    let settled = clearings.touches(x0, z0, STEP);
    for z in z0..z0 + STEP {
        for x in x0..x0 + STEP {
            let plain = if settled {
                clearings.ground_at(x, z)
            } else {
                None
            };
            let (y, name) = plain.map_or_else(|| terrain.column(x, z), |y| (y, "base:grass"));
            let water = name.ends_with("water");
            let layers = colors.atlas.layers(name);
            if caves {
                heights.push((y, layers, water, plain.is_some()));
            } else {
                patch.ground([x, z], (!water).then_some(y + 1), layers, [0; 2]);
            }
        }
    }
    for (index, &(y, layers, water, plain)) in heights.iter().enumerate() {
        let i = index as Coord % STEP;
        let j = index as Coord / STEP;
        let at = [x0 + i, z0 + j];
        let opening = terrain.cliff_opening(!water && !plain, at, y, || {
            let neighbor = |x: Coord, z: Coord| {
                if (0..STEP).contains(&x) && (0..STEP).contains(&z) {
                    heights[(z * STEP + x) as usize].0
                } else {
                    clearings
                        .ground_at(x0 + x, z0 + z)
                        .unwrap_or_else(|| terrain.column(x0 + x, z0 + z).0)
                }
            };
            neighbor(i - 4, j)
                .min(neighbor(i + 4, j))
                .min(neighbor(i, j - 4))
                .min(neighbor(i, j + 4))
        });
        patch.ground(at, (!water).then_some(y + 1), layers, opening);
    }
}
