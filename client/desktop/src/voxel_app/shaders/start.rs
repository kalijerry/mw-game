//! 开局打开体素渲染器。读贴图、上传和编译管线要几秒，放在另一条线程上，
//! 窗口线程照常收消息、画加载页；建完再回窗口线程装上。

use super::{held, named, report, settle, steps, tier, Shaders};
use crate::render_host::RenderHost;
use crate::voxel_view as view;
use mw_graphics::{voxel::pack::Tier, Renderer};
use mw_play::VoxelGame;
use mw_ui::settings::ShaderTier;
use std::thread::JoinHandle;

/// 正在另一条线程上建的渲染器。丢掉它就是不要结果了，线程自己跑完。
pub(in crate::voxel_app) struct Starting {
    /// `None` 是沿用上一个世界的渲染器，没有要建的。
    thread: Option<JoinHandle<Result<view::Prepared, String>>>,
    setting: ShaderTier,
    forced: bool,
    want: Tier,
    asked: Tier,
}

impl Shaders {
    /// 开始打开体素渲染器。想用的档位不可用时渲染器自己会用最低档。
    pub(in crate::voxel_app) fn begin(
        gpu: &mut dyn RenderHost,
        game: &VoxelGame,
        forced: Tier,
        setting: ShaderTier,
    ) -> Result<Starting, String> {
        let caps = gpu.capabilities();
        let Some(gpu) = caps.shader_tiers.then(|| gpu.as_wgpu_mut()).flatten() else {
            return Ok(Starting {
                thread: None,
                setting,
                forced: forced != Tier::Baseline,
                want: Tier::Baseline,
                asked: if forced == Tier::Baseline {
                    tier(setting)
                } else {
                    forced
                },
            });
        };
        let mut want = if forced == Tier::Baseline {
            tier(setting)
        } else {
            forced
        };
        let asked = want;
        // 先看显存再建，建到一半才发现不够就来不及退了。
        let room = match want {
            tier if tier.layered() => gpu.room_for_layered(tier),
            _ => Ok(()),
        };
        if let Err(e) = room {
            report(&e);
            want = Tier::Baseline;
        }
        let (blocks, names) = (game.tile_blocks(), game.tile_names());
        let thread = if gpu.reuse_voxels(view::source(&blocks, &names)) {
            None
        } else {
            let builder = gpu.voxel_builder();
            let thread = std::thread::Builder::new()
                .name("load-voxels".into())
                .spawn(move || view::prepare(&builder, &blocks, &names, want))
                .map_err(|e| e.to_string())?;
            Some(thread)
        };
        Ok(Starting {
            thread,
            setting,
            forced: forced != Tier::Baseline,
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
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// 在窗口线程上装好建出来的渲染器。
    pub(in crate::voxel_app) fn finish(
        self,
        gpu: &mut dyn RenderHost,
        game: &VoxelGame,
    ) -> Result<Shaders, String> {
        let Some(gpu) = gpu.as_wgpu_mut() else {
            let settled = (self.asked != Tier::Baseline).then_some(ShaderTier::Basic);
            return Ok(Shaders {
                setting: self.setting,
                forced: self.forced,
                settled,
                roomy: 0,
                auto: Default::default(),
                warned: false,
                refusal_shown: None,
                unavailable: false,
            });
        };
        match self.thread {
            Some(thread) => {
                let made = thread
                    .join()
                    .unwrap_or_else(|e| std::panic::resume_unwind(e))?;
                for line in view::install(gpu, made)? {
                    eprintln!("{line}");
                }
            }
            // 沿用的渲染器停在上次那一档。
            None => {
                if gpu.voxels().is_some_and(|(v, _)| v.tier() != self.want) {
                    if let Err(e) = view::set_shaders(gpu, self.want) {
                        report(&e);
                    }
                }
            }
        }
        if let Some(e) = gpu.voxels().and_then(|(v, _)| v.fallback()) {
            report(e);
        }
        crate::top_effects::reset(gpu);
        #[cfg(feature = "lab")]
        crate::lab::apply(gpu, game);
        #[cfg(not(feature = "lab"))]
        let _ = game;
        let mut got = gpu.voxels().map_or(Tier::Baseline, |(v, _)| v.tier());
        // 渲染器自己只会退到最低档，这里从想用的下一档开始再试。
        if got != self.want {
            let next = steps(named(self.want)).get(1).copied();
            if let Some(next) = next {
                got = tier(settle(gpu, next, Renderer::room_for_layered));
            }
        }
        let settled = (got != self.asked).then(|| named(got));
        Ok(Shaders {
            setting: self.setting,
            forced: self.forced,
            settled,
            roomy: held(gpu),
            auto: Default::default(),
            warned: false,
            refusal_shown: None,
            unavailable: false,
        })
    }
}
