//! 仅本次桌面启动生效。程序入口只配置一次，窗口和后台建管线线程共用。
use mw_graphics::voxel::pack::{ShaderPack, Tier};
use std::{ffi::OsString, sync::OnceLock};

static FAST: OnceLock<()> = OnceLock::new();
pub(crate) const DETAIL_LIMIT: u32 = 6;

fn requested(args: &[OsString], alternate_backend: bool) -> Result<bool, String> {
    let has = |key: &str| args.iter().any(|v| v == key);
    if !has("--fast-raster") {
        return Ok(false);
    }
    if alternate_backend {
        return Err("--fast-raster 只支持默认图形后端".into());
    }
    if has("--lab") {
        #[cfg(feature = "lab")]
        let allowed = {
            let mut switches = args.iter().enumerate().filter(|(_, v)| *v == "--lab");
            let id = switches.next().and_then(|(i, _)| args.get(i + 1));
            id.is_some_and(|s| s == mw_lab_occlusion::ID) && switches.next().is_none()
        };
        #[cfg(not(feature = "lab"))]
        let allowed = false;
        if !allowed || has("--frame-bench") {
            return Err(
                "--fast-raster 仅在实验版游戏或 --gpu-bench 支持 --lab occlusion-culling".into(),
            );
        }
    }
    let conflicts = [
        "--low",
        "--medium",
        "--high",
        "--top",
        "--glow",
        "--matrix",
        "--toggles",
        "--dual-bench",
        "--smoke",
        "--audit",
        "--bench",
        "--snapshot",
        "--gpu-compare",
        "--lab-bench",
        "--lab-list",
        "--lab-import",
    ];
    if let Some(key) = conflicts.into_iter().find(|k| has(k)) {
        return Err(format!("--fast-raster 不能与 {key} 同时使用"));
    }
    Ok(true)
}

pub(crate) fn configure(args: &[OsString], alternate_backend: bool) -> Result<(), String> {
    if requested(args, alternate_backend)? {
        FAST.get_or_init(|| ());
    }
    Ok(())
}

pub(crate) fn enabled() -> bool {
    FAST.get().is_some()
}

pub(crate) fn detail(desired: u32) -> u32 {
    limit_detail(desired, enabled())
}

fn limit_detail(desired: u32, fast: bool) -> u32 {
    if fast {
        desired.min(DETAIL_LIMIT)
    } else {
        desired
    }
}

pub(crate) fn pack(tier: Tier) -> ShaderPack {
    if enabled() && tier == Tier::Baseline {
        ShaderPack::fast_raster()
    } else {
        ShaderPack::builtin_for(tier)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_cap_full_detail_for_fast_raster() {
        assert_eq!(limit_detail(10, false), 10);
        assert_eq!(limit_detail(10, true), 6);
        assert_eq!(limit_detail(4, true), 4);
        let cfg = mw_stream::StreamConfig::for_view(32, limit_detail(10, true) as i32, true);
        let steps: Vec<_> = cfg.lod.iter().map(|r| (r.from, r.step)).collect();
        assert_eq!(steps, [(6, 2), (13, 4)]);
    }

    #[test]
    fn fast_accepts_only_the_occlusion_experiment_in_lab_builds() {
        let args = |id: &str| ["--fast-raster".into(), "--lab".into(), OsString::from(id)];
        assert_eq!(
            requested(&args("occlusion-culling"), false).is_ok(),
            cfg!(feature = "lab")
        );
        assert!(requested(&args("far-horizon"), false).is_err());
        let mut mixed = args("occlusion-culling").to_vec();
        mixed.extend(["--lab", "far-horizon"].map(OsString::from));
        assert!(requested(&mixed, false).is_err());
    }

    #[test]
    fn fast_is_opt_in_and_rejects_mixed_profiles() {
        let fast = OsString::from("--fast-raster");
        assert_eq!(requested(&["--high".into()], true), Ok(false));
        assert_eq!(requested(std::slice::from_ref(&fast), false), Ok(true));
        assert!(requested(std::slice::from_ref(&fast), true).is_err());
        for key in ["--high", "--glow", "--matrix", "--toggles", "--dual-bench"] {
            assert!(requested(&[fast.clone(), key.into()], false).is_err());
        }
        assert_eq!(
            requested(&[fast, "--gpu-bench".into(), "--world-view".into()], false),
            Ok(true)
        );
    }
}
