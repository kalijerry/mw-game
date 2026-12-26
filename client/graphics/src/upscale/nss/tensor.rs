//! 在同一设备分配共享给两种编码器的张量。所有权移交后由图形库释放。
use super::native::Slice;
use ash::vk::{self, Handle};
use wgpu::{hal::api::Vulkan, *};

pub(super) struct Tensor {
    pub buffer: Buffer,
    pub slice: Slice,
}

impl Tensor {
    pub fn new(device: &Device, queue: &Queue, size: u64) -> Result<Self, String> {
        let mut clear = device.create_command_encoder(&Default::default());
        // SAFETY: 非零且四字节对齐的独立分配。创建、初始化和后续所有访问使用同一设备和队列。
        unsafe {
            let hal = device.as_hal::<Vulkan>().ok_or("神经采样设备不可用")?;
            let raw = hal.raw_device().clone();
            let info = vk::BufferCreateInfo::default().size(size).usage(
                vk::BufferUsageFlags::STORAGE_BUFFER
                    | vk::BufferUsageFlags::TRANSFER_SRC
                    | vk::BufferUsageFlags::TRANSFER_DST,
            );
            let buffer = raw.create_buffer(&info, None).map_err(|e| e.to_string())?;
            let allocate = || {
                let need = raw.get_buffer_memory_requirements(buffer);
                let memory = hal
                    .shared_instance()
                    .raw_instance()
                    .get_physical_device_memory_properties(hal.raw_physical_device());
                let index = (0..memory.memory_type_count)
                    .find(|&i| {
                        let flags = memory.memory_types[i as usize].property_flags;
                        need.memory_type_bits & (1 << i) != 0
                            && flags.contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
                            && !flags.intersects(
                                vk::MemoryPropertyFlags::PROTECTED
                                    | vk::MemoryPropertyFlags::LAZILY_ALLOCATED,
                            )
                    })
                    .ok_or("无法分配本地张量显存")?;
                let alloc = vk::MemoryAllocateInfo::default()
                    .allocation_size(need.size)
                    .memory_type_index(index);
                let memory = raw
                    .allocate_memory(&alloc, None)
                    .map_err(|e| e.to_string())?;
                if let Err(e) = raw.bind_buffer_memory(buffer, memory, 0) {
                    raw.free_memory(memory, None);
                    return Err(e.to_string());
                }
                Ok(memory)
            };
            let memory = allocate().inspect_err(|_| raw.destroy_buffer(buffer, None))?;
            let init = clear.as_hal_mut::<Vulkan, _, _>(|e| {
                let cmd = e.ok_or("无法初始化张量")?.raw_handle();
                raw.cmd_fill_buffer(cmd, buffer, 0, size, 0);
                let barrier = vk::MemoryBarrier::default()
                    .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                    .dst_access_mask(vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE);
                raw.cmd_pipeline_barrier(
                    cmd,
                    vk::PipelineStageFlags::TRANSFER,
                    vk::PipelineStageFlags::ALL_COMMANDS,
                    Default::default(),
                    &[barrier],
                    &[],
                    &[],
                );
                Ok::<(), String>(())
            });
            drop(hal);
            let wait = init.and_then(|_| {
                queue.submit([clear.finish()]);
                device
                    .poll(PollType::wait_indefinitely())
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            });
            if let Err(why) = wait {
                raw.destroy_buffer(buffer, None);
                raw.free_memory(memory, None);
                return Err(why);
            }
            let slice = Slice {
                handle: buffer.as_raw(),
                offset: 0,
                size,
            };
            let native = wgpu::hal::vulkan::Buffer::from_raw_managed(buffer, memory, 0, size);
            let desc = BufferDescriptor {
                label: Some("sampling tensor"),
                size,
                usage: BufferUsages::STORAGE | BufferUsages::COPY_SRC | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            };
            Ok(Self {
                buffer: device.create_buffer_from_hal::<Vulkan>(native, &desc),
                slice,
            })
        }
    }
}
