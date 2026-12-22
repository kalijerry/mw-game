//! 周围的环境声：开着的机器、火、流水和风。同一类不管有多少处只响一路，越多越近越响。
//!
//! 每帧只扫一层方块，扫完一圈更新一次统计，大工厂里也不会卡顿。

use mw_audio::{Cue, Sound};
use mw_play::VoxelGame;
use mw_world::{BlockId, BlockPos, BlockRegistry};
use std::collections::HashMap;

/// 扫描范围：水平和上下各几格。
const REACH: i32 = 12;
const HEIGHT: i32 = 6;
/// 每段环境声隔多久接下一段（秒）：默认包的片段长 4 秒，首尾各叠 0.8 秒。
const EVERY: f32 = 3.2;
/// 高出这个高度风声渐强，到再高 `WIND_SPAN` 格最响。
const WIND_FROM: f32 = 80.0;
const WIND_SPAN: f32 = 80.0;

/// 方块发出哪一路环境声。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Machine,
    Fire,
    Water,
}

const SOURCES: [(Source, Sound); 3] = [
    (Source::Machine, Sound::Machine),
    (Source::Fire, Sound::Fire),
    (Source::Water, Sound::Water),
];

/// 按方块名和是否在流动认声源。静止的水、灯和信号元件不出声。
pub fn classify(name: &str, flowing_water: bool) -> Option<Source> {
    let name = name.rsplit(':').next().unwrap_or(name);
    if flowing_water {
        Some(Source::Water)
    } else if name.starts_with("campfire") {
        Some(Source::Fire)
    } else if name.ends_with("_lit")
        && ["controller", "segment", "chamber", "kiln", "press", "core"]
            .iter()
            .any(|w| name.contains(w))
    {
        Some(Source::Machine)
    } else {
        None
    }
}

#[derive(Clone, Copy, Default)]
struct Tally {
    weight: f32,
    sum: [f32; 3],
}

#[derive(Default)]
pub struct Ambient {
    layer: i32,
    centre: [i32; 3],
    counting: [Tally; 3],
    heard: [Tally; 3],
    kinds: HashMap<BlockId, Option<Source>>,
    wait: f32,
}

impl Ambient {
    /// 每帧一次：扫一层方块，到点返回该续播的声音。
    pub fn listen(&mut self, game: &VoxelGame, dt: f32, ear: [f32; 3], outdoors: bool) -> Vec<Cue> {
        let source = |id| {
            let registry = game.registry();
            let flowing = registry.fluid(id).is_some_and(|f| !f.is_source());
            classify(&registry.def(id)?.name, flowing)
        };
        self.scan(ear, |p| game.block(p), source);
        self.update(dt, ear, outdoors)
    }

    /// 扫一层。`source` 只在第一次见到某种方块时调用。
    pub fn scan(
        &mut self,
        ear: [f32; 3],
        block: impl Fn(BlockPos) -> Option<BlockId>,
        source: impl Fn(BlockId) -> Option<Source>,
    ) {
        if self.layer == 0 {
            self.centre = ear.map(|v| v.floor() as i32);
        }
        let [cx, cy, cz] = self.centre;
        let y = cy - HEIGHT + self.layer;
        for x in cx - REACH..=cx + REACH {
            for z in cz - REACH..=cz + REACH {
                let Some(id) = block(BlockPos::new(x, y, z)) else {
                    continue;
                };
                let kind = *self.kinds.entry(id).or_insert_with(|| source(id));
                let Some(kind) = kind else { continue };
                let at = [x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5];
                let far = (0..3).map(|i| (at[i] - ear[i]).powi(2)).sum::<f32>().sqrt();
                // 近处的分量大得多。
                let weight = (1.0 - far / (REACH as f32 * 1.5)).max(0.0).powi(2);
                let tally = &mut self.counting[kind as usize];
                tally.weight += weight;
                for (sum, v) in tally.sum.iter_mut().zip(at) {
                    *sum += v * weight;
                }
            }
        }
        self.layer += 1;
        if self.layer > HEIGHT * 2 {
            self.layer = 0;
            self.heard = std::mem::take(&mut self.counting);
        }
    }

    /// 到点了就给每一路续上一段。`outdoors` 指头顶没有遮挡。
    pub fn update(&mut self, dt: f32, ear: [f32; 3], outdoors: bool) -> Vec<Cue> {
        self.wait -= dt;
        if self.wait > 0.0 {
            return Vec::new();
        }
        self.wait = EVERY;
        let mut cues = Vec::new();
        for (kind, sound) in SOURCES {
            let t = self.heard[kind as usize];
            if t.weight < 0.05 {
                continue;
            }
            let at = std::array::from_fn(|i| t.sum[i] / t.weight);
            let loud = (0.35 + 0.25 * t.weight.sqrt()).min(1.0);
            cues.push(Cue::new(sound).volume(loud).at(at));
        }
        let high = ((ear[1] - WIND_FROM) / WIND_SPAN).clamp(0.0, 1.0);
        if outdoors && high > 0.0 {
            cues.push(Cue::new(Sound::Wind).volume(0.3 + 0.7 * high));
        }
        cues
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EAR: [f32; 3] = [0.5, 10.5, 0.5];

    fn heard(count: i32) -> Vec<Cue> {
        let mut a = Ambient::default();
        for _ in 0..=HEIGHT * 2 {
            a.scan(
                EAR,
                |p| (p.y == 10 && p.z == 0 && p.x > 0 && p.x <= count).then_some(BlockId(1)),
                |_| Some(Source::Machine),
            );
        }
        a.update(0.1, EAR, false)
    }

    #[test]
    fn many_machines_make_one_louder_hum() {
        let (one, many) = (heard(1), heard(9));
        assert_eq!((one.len(), many.len()), (1, 1));
        assert!(many[0].volume > one[0].volume);
        assert!(heard(0).is_empty());
    }

    #[test]
    fn only_running_things_make_noise() {
        let machine = Some(Source::Machine);
        assert_eq!(classify("base:smelter_controller_t2_lit", false), machine);
        assert_eq!(classify("base:campfire_tin", false), Some(Source::Fire));
        assert_eq!(classify("base:water_flow3", true), Some(Source::Water));
        for quiet in ["base:water", "base:vault_lamp_lit", "base:signal_lamp_on"] {
            assert_eq!(classify(quiet, false), None, "{quiet}");
        }
    }

    #[test]
    fn wind_only_blows_high_up_outdoors() {
        let windy = |y, outdoors| {
            let mut a = Ambient::default();
            !a.update(0.1, [0.0, y, 0.0], outdoors).is_empty()
        };
        assert!(windy(120.0, true));
        assert!(!windy(120.0, false) && !windy(30.0, true));
    }
}
