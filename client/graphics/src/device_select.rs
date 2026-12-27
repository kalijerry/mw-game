//! 图形设备选择、呈现模式、可选特性与多重间接绘制能力判定。
use wgpu::*;

/// Windows 的图形后端偏好。首选不可用时尝试另一种后端，其他平台沿用默认选择。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BackendPreference {
    /// 保持原来的顺序，在 Windows 上先尝试 Vulkan。
    #[default]
    Auto,
    Vulkan,
    /// 仅优先使用 DX12，不改变多重采样等画质设置。
    Dx12,
}

impl BackendPreference {
    pub(crate) fn resolve(self, compat: bool) -> (Backends, Self) {
        if cfg!(target_os = "macos") {
            (Backends::METAL, Self::Auto)
        } else if cfg!(windows) && compat {
            (Backends::DX12, Self::Dx12)
        } else {
            let preference = if cfg!(windows) { self } else { Self::Auto };
            (Backends::VULKAN | Backends::DX12, preference)
        }
    }

    /// 软件设备排在所有显卡之后。同一后端的显卡优先选独显。
    pub(crate) fn rank(self, backend: Backend, kind: DeviceType) -> (bool, bool, bool) {
        let fallback = match self {
            Self::Auto | Self::Vulkan => backend == Backend::Dx12,
            Self::Dx12 => backend != Backend::Dx12,
        };
        (
            kind == DeviceType::Cpu,
            fallback,
            kind != DeviceType::DiscreteGpu,
        )
    }
}

/// 渲染初始化时向适配器按需申请的可选特性集。
pub(crate) const OPTIONAL_FEATURES: Features = crate::gpu_timer::FEATURES
    .union(Features::TIMESTAMP_QUERY_INSIDE_PASSES)
    .union(Features::PIPELINE_STATISTICS_QUERY)
    .union(Features::INDIRECT_FIRST_INSTANCE)
    .union(Features::DUAL_SOURCE_BLENDING)
    .union(Features::SHADER_EARLY_DEPTH_TEST);

/// Chooses a present mode. With sync on that is the automatic synchronised
/// mode; with it off, Immediate (lowest latency), then Mailbox, then whatever
/// automatic unsynchronised mode exists.
pub(crate) fn pick_mode(vsync: bool, supported: &[PresentMode]) -> PresentMode {
    if vsync {
        return PresentMode::AutoVsync;
    }
    [PresentMode::Immediate, PresentMode::Mailbox]
        .into_iter()
        .find(|m| supported.contains(m))
        .unwrap_or(PresentMode::AutoNoVsync)
}

/// 固定条数的间接多绘需要间接执行能力。区块原点还依赖非零起始实例号。
/// DX12 由间接校验通道写入根常量，缺少校验通道的前置能力时走逐条绘制。
pub(crate) fn supports_mdi(
    features: Features,
    flags: DownlevelFlags,
    storage_slots: u32,
    disable: bool,
) -> bool {
    !disable
        && features.contains(Features::INDIRECT_FIRST_INSTANCE)
        && flags.contains(DownlevelFlags::INDIRECT_EXECUTION | DownlevelFlags::COMPUTE_SHADERS)
        && storage_slots >= 2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hardware_then_backend_then_discrete() {
        use BackendPreference::{Auto, Dx12, Vulkan};
        use DeviceType::{Cpu, DiscreteGpu, IntegratedGpu};
        for (preference, first, second) in [
            (Auto, Backend::Vulkan, Backend::Dx12),
            (Vulkan, Backend::Vulkan, Backend::Dx12),
            (Dx12, Backend::Dx12, Backend::Vulkan),
        ] {
            let rank = |api, kind| preference.rank(api, kind);
            assert!(rank(first, DiscreteGpu) < rank(first, IntegratedGpu));
            assert!(rank(first, IntegratedGpu) < rank(second, DiscreteGpu));
            assert!(rank(second, IntegratedGpu) < rank(first, Cpu));
        }
    }

    #[test]
    fn only_compat_restricts_windows_to_dx12() {
        use BackendPreference::{Auto, Dx12, Vulkan};
        for preference in [Auto, Vulkan, Dx12] {
            if cfg!(windows) {
                assert_eq!(preference.resolve(true), (Backends::DX12, Dx12));
                assert_eq!(
                    preference.resolve(false),
                    (Backends::VULKAN | Backends::DX12, preference)
                );
            } else {
                assert_eq!(preference.resolve(false), Auto.resolve(false));
                assert_eq!(preference.resolve(true), Auto.resolve(false));
            }
        }
    }

    /// 两种后端都有显卡时，模拟首选后端的基础管线创建失败。
    #[cfg(windows)]
    #[test]
    fn failed_pipeline_preparation_tries_the_other_hardware_backend() {
        use crate::{device::Screen, UpscaleMethod};
        let size = [32, 32];
        let method = UpscaleMethod::General;
        for (compat, api) in [(false, "vulkan"), (true, "dx12")] {
            let Ok(s) = Screen::open(None, size, compat, method) else {
                return;
            };
            if s.gpu.backend != api || s.gpu.device_type == "cpu" {
                return;
            }
        }
        for (preference, first, fallback) in [
            (BackendPreference::Dx12, "dx12", "vulkan"),
            (BackendPreference::Vulkan, "vulkan", "dx12"),
        ] {
            let mut tried = false;
            let (chosen, ()) =
                Screen::open_with_preference(None, size, false, method, preference, |s| {
                    if s.gpu.backend == first {
                        tried = true;
                        return Err("模拟基础管线创建失败".into());
                    }
                    Ok(())
                })
                .expect("另一后端可用");
            assert!(tried);
            assert_eq!(chosen.gpu.backend, fallback);
            assert_ne!(chosen.gpu.device_type, "cpu");
        }
    }

    #[test]
    fn unsynchronised_prefers_immediate_then_mailbox() {
        let all = [
            PresentMode::Fifo,
            PresentMode::Mailbox,
            PresentMode::Immediate,
        ];
        assert_eq!(pick_mode(false, &all), PresentMode::Immediate);
        assert_eq!(pick_mode(false, &all[..2]), PresentMode::Mailbox);
        assert_eq!(pick_mode(false, &all[..1]), PresentMode::AutoNoVsync);
        assert_eq!(pick_mode(true, &all), PresentMode::AutoVsync);
    }

    #[test]
    fn mdi_requires_first_instance_and_indirect_validation() {
        let first = Features::INDIRECT_FIRST_INSTANCE;
        let indirect = DownlevelFlags::INDIRECT_EXECUTION;
        let compute = DownlevelFlags::COMPUTE_SHADERS;
        let both = indirect | compute;
        assert!(supports_mdi(first, both, 2, false));
        assert!(!supports_mdi(Features::empty(), both, 2, false));
        assert!(!supports_mdi(first, indirect, 2, false));
        assert!(!supports_mdi(first, compute, 2, false));
        assert!(!supports_mdi(first, both, 1, false));
        assert!(!supports_mdi(first, both, 2, true));
    }
}
