//! 按需倍增的 GPU 缓冲封装，用于可增长的 `origins` 与间接绘制命令缓冲。
use wgpu::*;

/// 计算下一次扩容后的字节容量（至少满足 `needed` 且不低于原容量的两倍）。
pub fn next_capacity(current: u64, needed: u64) -> u64 {
    if needed <= current {
        return current;
    }
    let mut cap = current.max(256);
    while cap < needed {
        cap = cap.saturating_mul(2);
    }
    cap
}

/// 可增长的 GPU 缓冲；扩容时由调用方决定是否重建依赖它的 `BindGroup`。
pub(super) struct GrowBuffer {
    buffer: Buffer,
    capacity: u64,
    label: &'static str,
    usage: BufferUsages,
}

impl GrowBuffer {
    pub fn new(device: &Device, label: &'static str, capacity: u64, usage: BufferUsages) -> Self {
        let capacity = capacity.max(16);
        let buffer = device.create_buffer(&BufferDescriptor {
            label: Some(label),
            size: capacity,
            usage,
            mapped_at_creation: false,
        });
        Self {
            buffer,
            capacity,
            label,
            usage,
        }
    }

    /// 包装已有缓冲（例如管线构建阶段创建的初始 `origins` 缓冲）。
    pub fn from_existing(buffer: Buffer, capacity: u64, label: &'static str, usage: BufferUsages) -> Self {
        Self {
            buffer,
            capacity,
            label,
            usage,
        }
    }

    /// 确保缓冲容量至少为 `needed` 字节；若发生了重建则返回 `true`。
    pub fn ensure(&mut self, device: &Device, needed: u64) -> bool {
        if needed <= self.capacity {
            return false;
        }
        let capacity = next_capacity(self.capacity, needed);
        self.buffer = device.create_buffer(&BufferDescriptor {
            label: Some(self.label),
            size: capacity,
            usage: self.usage,
            mapped_at_creation: false,
        });
        self.capacity = capacity;
        true
    }

    /// 写入字节切片，必要时先扩容；返回是否发生了缓冲重建。
    pub fn write_bytes(&mut self, device: &Device, queue: &Queue, data: &[u8]) -> bool {
        if data.is_empty() {
            return false;
        }
        let grown = self.ensure(device, data.len() as u64);
        queue.write_buffer(&self.buffer, 0, data);
        grown
    }

    pub fn buffer(&self) -> &Buffer {
        &self.buffer
    }

    #[allow(dead_code)]
    pub fn capacity(&self) -> u64 {
        self.capacity
    }
}

/// 用给定布局为单个存储缓冲创建绑定组。
pub(super) fn origin_bind_group(
    device: &Device,
    layout: &BindGroupLayout,
    buffer: &Buffer,
) -> BindGroup {
    device.create_bind_group(&BindGroupDescriptor {
        label: None,
        layout,
        entries: &[BindGroupEntry {
            binding: 0,
            resource: buffer.as_entire_binding(),
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capacity_grows_by_powers_of_two() {
        assert_eq!(next_capacity(1024, 512), 1024);
        assert_eq!(next_capacity(1024, 1024), 1024);
        assert_eq!(next_capacity(1024, 1025), 2048);
        assert_eq!(next_capacity(1024, 5000), 8192);
        assert_eq!(next_capacity(0, 100), 256);
    }
}
