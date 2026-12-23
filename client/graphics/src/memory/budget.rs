//! 系统现在肯给这个程序多少显存，和它实际占了多少。超出以后驱动会把贴图放进内存，画面慢几十倍。
use wgpu::Device;

/// 显卡自带的显存，字节。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budget {
    /// 系统肯给的上限，别的程序占得多时会变小。
    pub limit: u64,
    /// 本程序占着的，含窗口画面、管线这些不在明细里的。
    pub used: u64,
}

impl Budget {
    /// 只有 Vulkan 后端、驱动支持查询时才有。
    #[cfg(not(target_os = "macos"))]
    pub(super) fn of(device: &Device) -> Option<Self> {
        use ash::{ext, vk};
        // SAFETY: 只查询，不改设备状态；句柄在 `hal` 借用期间有效。
        let (properties, budget) = unsafe {
            let hal = device.as_hal::<wgpu::hal::api::Vulkan>()?;
            let enabled = hal.enabled_device_extensions();
            if !enabled.contains(&ext::memory_budget::NAME) {
                return None;
            }
            let mut budget = vk::PhysicalDeviceMemoryBudgetPropertiesEXT::default();
            let mut all = vk::PhysicalDeviceMemoryProperties2::default().push_next(&mut budget);
            let instance = hal.shared_instance().raw_instance();
            instance.get_physical_device_memory_properties2(hal.raw_physical_device(), &mut all);
            (all.memory_properties, budget)
        };
        let heaps = properties.memory_heaps_as_slice().iter().enumerate();
        // 有的显卡另有一小块处理器能直接写的，只看最大的那块。
        let (largest, _) = heaps
            .filter(|(_, heap)| heap.flags.contains(vk::MemoryHeapFlags::DEVICE_LOCAL))
            .max_by_key(|(_, heap)| heap.size)?;
        Some(Self {
            limit: budget.heap_budget[largest],
            used: budget.heap_usage[largest],
        })
    }

    #[cfg(target_os = "macos")]
    pub(super) fn of(_: &Device) -> Option<Self> {
        None
    }
}

#[cfg(test)]
mod tests {
    use crate::Renderer;

    #[test]
    fn asking_for_the_budget_is_safe_on_any_device() {
        let Ok(r) = Renderer::offscreen([64, 64], false) else {
            return;
        };
        let Some(memory) = r.gpu_memory() else { return };
        if let Some(budget) = memory.budget {
            assert!(budget.limit > 0);
        }
    }
}
