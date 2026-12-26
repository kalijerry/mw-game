//! 开局打开体素渲染器。读贴图、上传和编译管线要几秒，放在另一条线程上，
//! 窗口线程照常收消息、画加载页；建完再回窗口线程装上。

use super::{held, named, report, settle, steps, tier, Shaders};
use crate::block_colors::BlockColors;
use crate::render_host::RenderHost;
use crate::voxel_view as view;
use mw_graphics::{voxel::pack::Tier, Renderer};
use mw_play::VoxelGame;
use mw_ui::settings::ShaderTier;
use std::thread::JoinHandle;

struct TilesPrepared {
    source: u64,
    size: u32,
    layers: Vec<Vec<u8>>,
    colors: BlockColors,
    log: Vec<String>,
}

enum BuildTask {
    Wgpu(JoinHandle<Result<view::Prepared, String>>),
    Tiles(JoinHandle<Result<TilesPrepared, String>>),
}

impl BuildTask {
    fn is_finished(&self) -> bool {
        match self {
            Self::Wgpu(h) => h.is_finished(),
            Self::Tiles(h) => h.is_finished(),
        }
    }
}

/// 正在另一条线程上建的渲染器。丢掉它就是不要结果了，线程自己跑完。
pub(in crate::voxel_app) struct Starting {
    /// `None` 是沿用上一个世界的渲染器或贴图，没有要建的。
    task: Option<BuildTask>,
    setting: ShaderTier,
    forced: bool,
    want: Tier,
    asked: Tier,
}

pub(in crate::voxel_app) fn startup_tier(forced: Tier, setting: ShaderTier, fast: bool) -> Tier {
    if fast {
        Tier::Baseline
    } else if forced == Tier::Baseline {
        tier(setting)
    } else {
        forced
    }
}

impl Shaders {
    /// 开始打开体素渲染器。想用的档位不可用时渲染器自己会用最低档。
    pub(in crate::voxel_app) fn begin(
        gpu: &mut dyn RenderHost,
        game: &VoxelGame,
        forced: Tier,
        setting: ShaderTier,
    ) -> Result<Starting, String> {
        let fast = crate::fast_raster::enabled();
        let asked = startup_tier(forced, setting, fast);
        let forced = fast || forced != Tier::Baseline;
        let caps = gpu.capabilities();
        let Some(wgpu) = caps.shader_tiers.then(|| gpu.as_wgpu_mut()).flatten() else {
            let (blocks, names) = (game.tile_blocks(), game.tile_names());
            let source = view::source(&blocks, &names);
            let task = if gpu.wants_world_tiles(source) {
                let thread = std::thread::Builder::new()
                    .name("load-tiles".into())
                    .spawn(move || -> Result<TilesPrepared, String> {
                        let size = crate::voxel_pack::chosen_size();
                        let (set, log) = crate::voxel_pack::tiles_at(size, &blocks, &names);
                        let colors = BlockColors::from_tiles(&blocks, &set);
                        Ok(TilesPrepared {
                            source,
                            size: set.size,
                            layers: set.layers,
                            colors,
                            log,
                        })
                    })
                    .map_err(|e| e.to_string())?;
                Some(BuildTask::Tiles(thread))
            } else {
                None
            };
            return Ok(Starting {
                task,
                setting,
                forced,
                want: Tier::Baseline,
                asked,
            });
        };
        let mut want = asked;
        // 先看显存再建，建到一半才发现不够就来不及退了。
        let room = match want {
            tier if tier.layered() => wgpu.room_for_layered(tier),
            _ => Ok(()),
        };
        if let Err(e) = room {
            report(&e);
            want = Tier::Baseline;
        }
        let (blocks, names) = (game.tile_blocks(), game.tile_names());
        let task = if wgpu.reuse_voxels(view::source(&blocks, &names)) {
            None
        } else {
            let builder = wgpu.voxel_builder();
            let thread = std::thread::Builder::new()
                .name("load-voxels".into())
                .spawn(move || view::prepare(&builder, &blocks, &names, want))
                .map_err(|e| e.to_string())?;
            Some(BuildTask::Wgpu(thread))
        };
        Ok(Starting {
            task,
            setting,
            forced,
            want,
            asked,
        })
    }

    /// 打开体素渲染器，当场等它建完。
    pub(in crate::voxel_app) fn start(
        gpu: &mut dyn RenderHost,
        game: &VoxelGame,
        forced: Tier,
        setting: ShaderTier,
    ) -> Result<Self, String> {
        Self::begin(gpu, game, forced, setting)?.finish(gpu, game)
    }
}

impl Starting {
    /// 建完了没有。建完后 [`finish`](Self::finish) 不会再等。
    pub(in crate::voxel_app) fn ready(&self) -> bool {
        self.task.as_ref().is_none_or(BuildTask::is_finished)
    }

    /// 在窗口线程上装好建出来的渲染器。
    pub(in crate::voxel_app) fn finish(
        self,
        gpu: &mut dyn RenderHost,
        game: &VoxelGame,
    ) -> Result<Shaders, String> {
        let Some(wgpu) = gpu.as_wgpu_mut() else {
            if let Some(BuildTask::Tiles(thread)) = self.task {
                let made = thread
                    .join()
                    .unwrap_or_else(|e| std::panic::resume_unwind(e))?;
                for line in made.log {
                    eprintln!("{line}");
                }
                crate::block_colors::publish(made.colors);
                gpu.set_world_tiles(made.source, made.size, made.layers)?;
            }
            let settled = if gpu.capabilities().shader_tiers {
                let got = super::settle_host(gpu, named(self.asked));
                (got != named(self.asked)).then_some(got)
            } else {
                (self.asked != Tier::Baseline).then_some(ShaderTier::Basic)
            };
            return Ok(Shaders {
                setting: self.setting,
                forced: self.forced,
                settled,
                roomy: 0,
                auto: Default::default(),
                warned: false,
                neural_warned: false,
                installed_neural: None,
                refusal_shown: None,
                unavailable: false,
            });
        };
        match self.task {
            Some(BuildTask::Wgpu(thread)) => {
                let made = thread
                    .join()
                    .unwrap_or_else(|e| std::panic::resume_unwind(e))?;
                for line in view::install(wgpu, made)? {
                    eprintln!("{line}");
                }
            }
            // 沿用的渲染器停在上次那一档。
            None | Some(BuildTask::Tiles(_)) => {
                if wgpu.voxels().is_some_and(|(v, _)| v.tier() != self.want) {
                    if let Err(e) = view::set_shaders(wgpu, self.want) {
                        report(&e);
                    }
                }
            }
        }
        if let Some(e) = wgpu.voxels().and_then(|(v, _)| v.fallback()) {
            report(e);
        }
        crate::top_effects::reset(wgpu);
        #[cfg(feature = "lab")]
        crate::lab::apply(wgpu, game);
        #[cfg(feature = "lab")]
        let installed_neural = crate::lab::upscale::neural_model();
        #[cfg(not(feature = "lab"))]
        let installed_neural = None;
        #[cfg(not(feature = "lab"))]
        let _ = game;
        let mut got = wgpu.voxels().map_or(Tier::Baseline, |(v, _)| v.tier());
        // 渲染器自己只会退到最低档，这里从想用的下一档开始再试。
        if got != self.want {
            let next = steps(named(self.want)).get(1).copied();
            if let Some(next) = next {
                got = tier(settle(wgpu, next, Renderer::room_for_layered));
            }
        }
        let settled = (got != self.asked).then(|| named(got));
        Ok(Shaders {
            setting: self.setting,
            forced: self.forced,
            settled,
            roomy: held(wgpu),
            auto: Default::default(),
            warned: false,
            neural_warned: false,
            installed_neural,
            refusal_shown: None,
            unavailable: false,
        })
    }
}
