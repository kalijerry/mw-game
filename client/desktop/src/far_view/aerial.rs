//! 沿相机实际视锥调度全高度地表取样。交互时不等后台，离屏验收可等到整个视野完成。

use super::{stream::Stream, tiles, STATE};
use mw_horizon::{
    orbit::{Coverage, View},
    Aerial,
};
use mw_play::FarSource;
use mw_scene::scene::Frame;
use mw_world::Coord;
use std::sync::Arc;

fn clear(center: [Coord; 2]) -> Aerial {
    Aerial {
        origin: center,
        links: vec![],
        tiles: vec![],
    }
}

pub(super) struct Flight {
    terrain: Arc<dyn FarSource>,
    stream: Option<Stream>,
    true_scale: bool,
    pub(super) high: Option<bool>,
}

impl Flight {
    pub fn new(terrain: Arc<dyn FarSource>) -> Self {
        Self {
            terrain,
            stream: None,
            true_scale: std::env::var_os("MW_AERIAL").is_some_and(|v| v == "metric"),
            high: None,
        }
    }
}

/// 按实际绘制相机取景，包括望远、自由视角和离屏截图。图形设备只在主线程消费。
pub(crate) fn prepare(frame: &Frame<'_>, size: [u32; 2], wait: bool, overscan: f32, fast: bool) {
    STATE.with_borrow_mut(|state| {
        let Some(state) = state else { return };
        let Some(flight) = &mut state.flight else {
            return;
        };
        let mut feed = state.feed.borrow_mut();
        let h = frame.eye.y as f32 - feed.sea;
        flight.high = Some(h > 8192.);
        let center = [frame.eye.x, frame.eye.z].map(|x| x.floor() as Coord);
        let jumped = flight
            .stream
            .as_ref()
            .and_then(|s| s.wanted)
            .is_some_and(|prev| (0..2).any(|i| center[i].abs_diff(prev.center[i]) > 1 << 20));
        if jumped && flight.stream.take().is_some() {
            feed.aerial = Some(clear(center));
            feed.aerial_height = None;
        }
        if size.contains(&0) {
            return;
        }
        if flight.stream.is_none() {
            flight.stream = Stream::start(flight.terrain.clone());
        }
        let Some(stream) = &mut flight.stream else {
            state.flight = None;
            return;
        };
        stream.buildings(&state.ask.builds);
        stream.coverage(Coverage { overscan, fast });
        let height = if flight.true_scale {
            h
        } else {
            tiles::projected_height(h)
        };
        feed.aerial_height = Some(height.max(1.));
        let view = View {
            center,
            height,
            size,
            fov_y: mw_graphics::fovy(frame.fov, size[0] as f32 / size[1] as f32),
            forward: frame.forward.to_array(),
            pixels: 2.,
        };
        if !stream.update(view, &mut feed.aerial, wait) {
            feed.aerial = Some(clear(center));
            feed.aerial_height = None;
            state.flight = None;
        }
    });
}
