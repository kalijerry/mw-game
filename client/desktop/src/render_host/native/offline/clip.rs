//! 离屏摄影只改变镜头与环境时刻。移动范围限于调用方已加载的场景。
use glam::DVec3;
use mw_play::bench::probe::DT;
use std::{env, path::PathBuf};

pub(super) struct Clip {
    pub warmup: u32,
    pub steps: u32,
    pub series: Option<PathBuf>,
    pub turn: f32,
    pub tilt: f32,
    pub travel: DVec3,
    pub until: f32,
    pub dt: f32,
}

fn angle(name: &str) -> f32 {
    env::var(name)
        .ok()
        .and_then(|v| v.parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(0.)
        .to_radians()
}

impl Clip {
    pub fn read(from: f32) -> Result<Self, String> {
        let travel = super::super::camera::vector("MW_NATIVE_TRAVEL", DVec3::ZERO)?;
        let warmup = env::var("MW_NATIVE_WARMUP")
            .ok()
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(0)
            .min(10_000);
        let steps = env::var("MW_NATIVE_STEPS")
            .ok()
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(1)
            .clamp(1, 10_000);
        let series = env::var_os("MW_NATIVE_SEQUENCE").map(PathBuf::from);
        if let Some(dir) = &series {
            std::fs::create_dir(dir).map_err(|e| format!("连续帧需要一个新目录 {dir:?}，{e}"))?;
        }
        let turn = angle("MW_NATIVE_TURN");
        let tilt = angle("MW_NATIVE_TILT");
        let until = env::var("MW_NATIVE_END_HOURS")
            .ok()
            .and_then(|s| s.parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .map_or(from, |v| v / 24.);
        let dt = env::var("MW_NATIVE_FPS")
            .ok()
            .and_then(|s| s.parse::<u16>().ok())
            .filter(|v| (5..=240).contains(v))
            .map_or(DT, |v| 1. / f32::from(v));
        Ok(Self {
            warmup,
            steps,
            series,
            turn,
            tilt,
            travel,
            until,
            dt,
        })
    }
}
