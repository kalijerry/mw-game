//! `MetalReport` 到 `mw_telemetry::GpuInfo` 兼容结构的诊断映射辅助。
//!
//! 为避免在 `mw-metal` 中额外引入 `mw-telemetry` 依赖并修改跨工作区锁文件，
//! 本模块提供字段与 `mw_telemetry::GpuInfo` 一一对应的 [`GpuInfoSnapshot`]；
//! 桌面宿主（#4302）可直接逐字段转入 `mw_telemetry::GpuInfo`。

use crate::types::MetalReport;

/// Apple 硬件 PCI Vendor ID。
pub const APPLE_VENDOR_ID: u32 = 0x106b;

/// 与 `mw_telemetry::GpuInfo` 字段逐一对应的只读快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GpuInfoSnapshot {
    /// 图形设备名称。
    pub name: String,
    /// PCI 厂商标识（Apple GPU 为 `0x106b`）。
    pub vendor_id: u32,
    /// PCI 设备标识（Metal 未直接暴露时为 `0`）。
    pub device_id: u32,
    /// 设备类型：`integrated` / `discrete` / `virtual` / `cpu` / `other`。
    pub device_type: String,
    /// 渲染后端标识，固定为 `"metal"`。
    pub backend: String,
    /// 驱动或特性代次（例如 `"Metal4"` / `"Metal3"`）。
    pub driver: String,
    /// 补充说明（GPU 家族与 MetalFX 能力摘要）。
    pub driver_info: String,
    /// 额外能力与限制键值表。
    pub limits: Vec<(String, String)>,
}

impl MetalReport {
    /// 返回遥测兼容的设备类型标签（统一内存架构视为 `integrated`）。
    pub fn device_type(&self) -> &'static str {
        if self.has_unified_memory {
            "integrated"
        } else {
            "discrete"
        }
    }

    /// 估算厂商 ID：Apple GPU 家族返回 [`APPLE_VENDOR_ID`]，否则返回 `0`。
    pub fn vendor_id(&self) -> u32 {
        if self.apple_gpu_family.starts_with("Apple") {
            APPLE_VENDOR_ID
        } else {
            0
        }
    }

    /// 生成供遥测 `limits` 记录的键值明细。
    pub fn gpu_limits(&self) -> Vec<(String, String)> {
        vec![
            ("metal_family".into(), self.metal_family.clone()),
            ("apple_gpu_family".into(), self.apple_gpu_family.clone()),
            (
                "has_unified_memory".into(),
                self.has_unified_memory.to_string(),
            ),
            (
                "recommended_max_working_set_bytes".into(),
                self.recommended_max_working_set_bytes.to_string(),
            ),
            (
                "supports_raytracing".into(),
                self.supports_raytracing.to_string(),
            ),
            (
                "supports_barycentric_coordinates".into(),
                self.supports_barycentric_coordinates.to_string(),
            ),
            ("metalfx_temporal".into(), self.metalfx_temporal.to_string()),
            ("metalfx_spatial".into(), self.metalfx_spatial.to_string()),
            (
                "metalfx_frame_interpolation".into(),
                self.metalfx_frame_interpolation.to_string(),
            ),
            (
                "binary_archive_enabled".into(),
                self.binary_archive_enabled.to_string(),
            ),
            (
                "binary_archive_loaded".into(),
                self.binary_archive_loaded.to_string(),
            ),
        ]
    }

    /// 映射为与 `mw_telemetry::GpuInfo` 完全同构的 [`GpuInfoSnapshot`]。
    pub fn to_gpu_info(&self) -> GpuInfoSnapshot {
        let driver_info = format!(
            "{} | metalfx(temporal={} spatial={} interp={})",
            self.apple_gpu_family,
            self.metalfx_temporal,
            self.metalfx_spatial,
            self.metalfx_frame_interpolation
        );
        GpuInfoSnapshot {
            name: self.device_name.clone(),
            vendor_id: self.vendor_id(),
            device_id: 0,
            device_type: self.device_type().into(),
            backend: "metal".into(),
            driver: self.metal_family.clone(),
            driver_info,
            limits: self.gpu_limits(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_report(unified: bool, family: &str) -> MetalReport {
        MetalReport {
            device_name: "Apple M5 Max".into(),
            metal_family: "Metal4".into(),
            apple_gpu_family: family.into(),
            has_unified_memory: unified,
            recommended_max_working_set_bytes: 32 * 1024 * 1024 * 1024,
            supports_raytracing: true,
            supports_barycentric_coordinates: true,
            metalfx_temporal: true,
            metalfx_spatial: true,
            metalfx_frame_interpolation: false,
            binary_archive_enabled: true,
            binary_archive_loaded: true,
            binary_archive_path: Some("/tmp/cache.metallib".into()),
        }
    }

    #[test]
    fn maps_apple_metal_report_to_gpu_info_snapshot() {
        let report = sample_report(true, "Apple10");
        let info = report.to_gpu_info();
        assert_eq!(info.name, "Apple M5 Max");
        assert_eq!(info.vendor_id, APPLE_VENDOR_ID);
        assert_eq!(info.device_id, 0);
        assert_eq!(info.device_type, "integrated");
        assert_eq!(info.backend, "metal");
        assert_eq!(info.driver, "Metal4");
        assert!(info.driver_info.contains("Apple10"));
        assert!(info.driver_info.contains("temporal=true"));
        assert!(info
            .limits
            .iter()
            .any(|(k, v)| k == "supports_raytracing" && v == "true"));
    }

    #[test]
    fn maps_discrete_non_apple_report() {
        let info = sample_report(false, "Mac2").to_gpu_info();
        assert_eq!(info.vendor_id, 0);
        assert_eq!(info.device_type, "discrete");
    }
}
