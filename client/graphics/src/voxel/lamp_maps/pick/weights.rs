//! 将灯光权重分给精细阴影图与体素格网遮挡。
use super::{tint, Entry, Lamp, Roster, FADE, LAMPS, REACH};
use bytemuck::Zeroable;
use glam::Vec3;

impl Roster {
    pub fn entries(&self) -> [Entry; LAMPS] {
        self.held.each_ref().map(|held| match held {
            Some(h) if h.drawn => {
                let mut mapped = entry(&h.lamp, h.fade);
                // 单格嵌灯仍取灯心，但也用格网路径的出光方向。
                if self.reservoir.is_some() && h.lamp.side != [0; 3] && mapped.side[3] <= 257. {
                    mapped.side[3] = -1.;
                }
                mapped
            }
            _ => Entry::zeroed(),
        })
    }

    /// 把没有图、或图正在淡入淡出的灯写进 `into`，其余项不动。
    pub fn rest(&self, into: &mut [Entry]) {
        let mapped = |lamp| {
            self.held
                .iter()
                .flatten()
                .find(|h| h.lamp == lamp && h.drawn)
                .map_or(0., |h| h.fade)
        };
        let weighted = |lamp, part| (part > 0.).then(|| entry(&lamp, part));
        if let Some(state) = &self.reservoir {
            // 两边用同一份去重后的可见范围权重，始终按原比例拆分。
            let entries = state
                .fallback()
                .filter_map(|(lamp, total)| weighted(lamp, total - mapped(lamp)));
            for (out, lamp) in into.iter_mut().zip(entries) {
                *out = lamp;
            }
        } else {
            let cut = self.near.get(into.len()).map_or(REACH, |(away, _)| *away);
            let entries = self
                .near
                .iter()
                .take_while(|(away, _)| *away < cut)
                .filter_map(|&(away, lamp)| {
                    let total = ((cut - away) / FADE).clamp(0., 1.);
                    weighted(lamp, (1. - mapped(lamp)).min(total))
                });
            for (out, lamp) in into.iter_mut().zip(entries) {
                *out = lamp;
            }
        }
    }
}

fn entry(lamp: &Lamp, part: f32) -> Entry {
    Entry {
        at: Vec3::from(lamp.at).extend(f32::from(lamp.level)).into(),
        color: tint(lamp).extend(part).into(),
        side: Vec3::from(lamp.side.map(f32::from))
            .extend(f32::from(u16::from_le_bytes(lamp.panel)))
            .into(),
    }
}
