//! 只为神经采样申请整数点积和可用的矩阵扩展。常规设备沿用原路径。
use super::Library;
use ash::vk;
use wgpu::{hal::api::Vulkan, *};

pub(crate) fn open(
    adapter: &Adapter,
    desc: &DeviceDescriptor<'_>,
) -> Result<(Device, Queue, Library), String> {
    let info = adapter.get_info();
    if info.backend != Backend::Vulkan {
        return Err("神经采样需要 Vulkan 后端".into());
    }
    if adapter.limits().max_storage_buffers_per_shader_stage < 8 {
        return Err("神经采样的推理步骤需要 8 个存储缓冲".into());
    }
    let mut library = Library::load()?;
    // SAFETY: 查询链和扩展名活到调用结束。只给底层设备增加特性，不向上层暴露额外接口。
    unsafe {
        let hal = adapter.as_hal::<Vulkan>().ok_or("没有可用的计算设备")?;
        let instance = hal.shared_instance().raw_instance();
        let physical = hal.raw_physical_device();
        let version = instance
            .get_physical_device_properties(physical)
            .api_version
            .min(hal.shared_instance().instance_api_version());
        if version < vk::API_VERSION_1_3 {
            return Err("神经采样实验需要 Vulkan 1.3".into());
        }
        let mut dot = vk::PhysicalDeviceShaderIntegerDotProductFeatures::default();
        let mut int8 = vk::PhysicalDeviceShaderFloat16Int8Features::default();
        let mut bytes = vk::PhysicalDevice8BitStorageFeatures::default();
        let mut features = vk::PhysicalDeviceFeatures2::default()
            .push_next(&mut dot)
            .push_next(&mut int8)
            .push_next(&mut bytes);
        instance.get_physical_device_features2(physical, &mut features);
        if features.features.shader_int64 == 0 || dot.shader_integer_dot_product == 0 {
            return Err("设备缺少整数点积或 64 位着色器运算".into());
        }
        // 矩阵核的共享内存由单个 32 线程子组写入。可变子组设备走整数点积。
        let matrix = info.subgroup_min_size == 32
            && info.subgroup_max_size == 32
            && adapter
                .features()
                .contains(Features::EXPERIMENTAL_COOPERATIVE_MATRIX)
            && int8.shader_int8 != 0
            && bytes.storage_buffer8_bit_access != 0;
        library.matrix = matrix;
        let mut flags = desc.required_features | Features::SHADER_INT64;
        if matrix {
            flags |= Features::EXPERIMENTAL_COOPERATIVE_MATRIX;
        }
        let extensions = hal.required_device_extensions(flags);
        let names: Vec<_> = extensions.iter().map(|s| s.as_ptr()).collect();
        let mut requested = hal.physical_device_features(&extensions, flags);
        let queue = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(0)
            .queue_priorities(&[1.])];
        let info = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queue)
            .enabled_extension_names(&names);
        let mut create = requested.add_to_device_create(info);
        let mut storage =
            vk::PhysicalDevice8BitStorageFeatures::default().storage_buffer8_bit_access(true);
        if matrix {
            create = create.push_next(&mut storage);
        }
        let raw = instance
            .create_device(physical, &create, None)
            .map_err(|e| format!("神经采样设备创建失败：{e}"))?;
        let native = hal
            .device_from_raw(
                raw,
                None,
                &extensions,
                desc.required_features,
                &desc.required_limits,
                &desc.memory_hints,
                0,
                0,
            )
            .map_err(|e| e.to_string())?;
        let (device, queue) = adapter
            .create_device_from_hal::<Vulkan>(native, desc)
            .map_err(|e| e.to_string())?;
        Ok((device, queue, library))
    }
}
