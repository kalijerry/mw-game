//! 显卡计时槽位的解析、映射与回读逻辑。

use super::slots::SlotState;
use super::{parts, GpuTimer, BYTES, COUNT_AT, SLOTS, SLOT_BYTES};
use std::sync::atomic::Ordering;
use wgpu::*;

impl GpuTimer {
    /// 写入帧首或帧尾时间戳。Metal 上改用 `RenderPassTimestampWrites` 挂在 1×1 空通道上，
    /// 避开 `wgpu-hal` Metal 4 路径里 `encoder.write_timestamp` 回读为 0 的缺陷。
    pub(super) fn write_boundary(
        &self,
        encoder: &mut CommandEncoder,
        slot: usize,
        begin: Option<u32>,
        end: Option<u32>,
    ) {
        if let Some(view) = &self.stamp_view {
            let _pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("gpu-timer-stamp"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::TRANSPARENT),
                        store: StoreOp::Store,
                    },
                })],
                timestamp_writes: Some(RenderPassTimestampWrites {
                    query_set: &self.stamps[slot],
                    beginning_of_pass_write_index: begin,
                    end_of_pass_write_index: end,
                }),
                ..Default::default()
            });
            return;
        }
        if let Some(index) = begin.or(end) {
            encoder.write_timestamp(&self.stamps[slot], index);
        }
    }

    /// 提交之后调用：登记 GPU 完成通知、为待解析槽位发起映射，并取走已完成的槽。
    pub fn collect(&mut self, device: &Device, queue: &Queue) {
        if let Some(slot) = self.pending_submit.take() {
            let flag = self.done[slot].clone();
            flag.store(false, Ordering::Release);
            queue.on_submitted_work_done(move || flag.store(true, Ordering::Release));
            self.ring.set(slot, SlotState::WaitGpu);
        }
        self.map_resolving();
        let _ = device.poll(PollType::Poll);
        self.drain_ready();
    }

    /// 基准在 `wait_idle` 后调用：立即提交已完成的延后解析并阻塞取回最新结果。
    pub fn flush_and_collect(&mut self, device: &Device, queue: &Queue) {
        if self.defer_resolve {
            let has_done = (0..SLOTS).any(|s| {
                self.ring.state(s) == SlotState::WaitGpu && self.done[s].load(Ordering::Acquire)
            });
            if has_done {
                let mut encoder = device.create_command_encoder(&Default::default());
                self.encode_done_resolves(&mut encoder);
                queue.submit([encoder.finish()]);
                self.map_resolving();
                let _ = device.poll(PollType::wait_indefinitely());
            }
        }
        self.collect(device, queue);
    }

    pub(super) fn encode_done_resolves(&mut self, encoder: &mut CommandEncoder) {
        for slot in 0..SLOTS {
            if self.ring.state(slot) == SlotState::WaitGpu
                && self.done[slot].swap(false, Ordering::Acquire)
            {
                self.encode_resolve(encoder, slot);
                self.ring.set(slot, SlotState::Resolving);
            }
        }
    }

    pub(super) fn encode_resolve(&self, encoder: &mut CommandEncoder, slot: usize) {
        let base = slot as u64 * SLOT_BYTES;
        let stamps = self.stamp_counts[slot];
        encoder.resolve_query_set(&self.stamps[slot], 0..stamps, &self.resolve, base);
        let counted = self.logs[slot].counted.len() as u32;
        if let Some(sets) = self.counters.as_ref().filter(|_| counted > 0) {
            encoder.resolve_query_set(&sets[slot], 0..counted, &self.resolve, base + COUNT_AT);
        }
        encoder.copy_buffer_to_buffer(&self.resolve, base, &self.read[slot], 0, BYTES);
    }

    fn map_resolving(&mut self) {
        for slot in 0..SLOTS {
            if self.ring.state(slot) != SlotState::Resolving {
                continue;
            }
            let flag = self.ready[slot].clone();
            self.read[slot]
                .slice(..)
                .map_async(MapMode::Read, move |r| {
                    flag.store(r.is_ok(), Ordering::Release);
                });
            self.ring.set(slot, SlotState::Mapping);
        }
    }

    fn drain_ready(&mut self) {
        for slot in self.ring.oldest_order() {
            if self.ring.state(slot) != SlotState::Mapping
                || !self.ready[slot].swap(false, Ordering::Acquire)
            {
                continue;
            }
            let view = self.read[slot].slice(..).get_mapped_range();
            let words: Vec<u64> = view
                .chunks_exact(8)
                .map(|b| u64::from_le_bytes(b.try_into().unwrap_or_default()))
                .collect();
            drop(view);
            self.read[slot].unmap();
            self.ring.set(slot, SlotState::Idle);
            let (stamps, counts) = words.split_at(COUNT_AT as usize / 8);
            let log = std::mem::take(&mut self.logs[slot]);
            if !parts::valid_span(stamps, log.names.len(), self.period_ns) {
                continue;
            }
            if self.parts {
                self.timeline
                    .gpu(&log.names, stamps, self.period_ns, log.sent);
            }
            self.last = Some(parts::read(
                &log.names,
                &log.counted,
                stamps,
                counts,
                self.period_ns,
                self.parts,
            ));
        }
    }
}
