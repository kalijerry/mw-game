//! 将已就绪的普通区块网格按渲染提交预算分帧交出。

use super::*;
use std::mem::size_of_val;

const MESHES_PER_FRAME: usize = 16;
const BYTES_PER_FRAME: usize = 8 * 1024 * 1024;
const MAX_PENDING: usize = 128;
const PENDING_HIGH_WATER: usize = 4 * BYTES_PER_FRAME;
const OLDEST_EVERY: u8 = 8;

type RankedUpload = ((bool, bool, u64, u64), ChunkPos);

#[derive(Default)]
pub(super) struct UploadQueue {
    pending: HashMap<ChunkPos, ReadyMesh>,
    order: Vec<RankedUpload>,
    bytes: usize,
    frames: u8,
}

struct ReadyMesh {
    revision: u64,
    interactive: bool,
    source: Weak<Chunk>,
    mesh: Option<ChunkMesh>,
    bytes: usize,
}

impl UploadQueue {
    pub(super) fn len(&self) -> usize {
        self.pending.len()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    pub(super) fn contains(&self, pos: ChunkPos) -> bool {
        self.pending.contains_key(&pos)
    }

    /// 派发普通和交互网格前为尚在途的结果留出位置。
    /// 字节水位限制新任务；已经派发的任务可以在水位以上收完。
    pub(super) fn full(&self, meshing: usize) -> bool {
        self.len() + meshing >= MAX_PENDING || self.bytes >= PENDING_HIGH_WATER
    }

    pub(super) fn remove(&mut self, pos: ChunkPos) -> bool {
        self.take(pos).is_some()
    }

    fn take(&mut self, pos: ChunkPos) -> Option<ReadyMesh> {
        let entry = self.pending.remove(&pos)?;
        self.bytes -= entry.bytes;
        Some(entry)
    }

    fn push(
        &mut self,
        pos: ChunkPos,
        revision: u64,
        interactive: bool,
        source: Weak<Chunk>,
        mesh: Option<ChunkMesh>,
    ) {
        self.remove(pos);
        let bytes = mesh.as_ref().map_or(0, mesh_bytes);
        self.bytes += bytes;
        self.pending.insert(
            pos,
            ReadyMesh {
                revision,
                interactive,
                source,
                mesh,
                bytes,
            },
        );
    }

    pub(super) fn oldest_due(&self) -> bool {
        !self.is_empty() && self.frames == OLDEST_EVERY - 1
    }

    /// 只有一个候选时直接返回坐标，多项才计算排序键。
    fn prepare_order(
        &self,
        priority: motion::ViewPriority,
        order: &mut Vec<RankedUpload>,
    ) -> Option<ChunkPos> {
        if self.len() < 2 {
            return self.pending.keys().next().copied();
        }
        let oldest = self
            .oldest_due()
            .then(|| self.pending.values().map(|entry| entry.revision).min())
            .flatten();
        order.extend(self.pending.iter().map(|(&pos, entry)| {
            let key = (
                Some(entry.revision) != oldest,
                !entry.interactive,
                priority.distance(pos),
                entry.revision,
            );
            (key, pos)
        }));
        order.sort_unstable_by_key(|&(key, _)| key);
        None
    }

    fn finish_frame(&mut self) {
        self.frames = if self.is_empty() {
            0
        } else {
            (self.frames + 1) % OLDEST_EVERY
        };
    }
}

fn mesh_bytes(mesh: &ChunkMesh) -> usize {
    let part_bytes =
        |p: &MeshPart| size_of_val(p.vertices.as_slice()) + size_of_val(p.indices.as_slice());
    part_bytes(&mesh.opaque) + part_bytes(&mesh.translucent) + size_of_val(mesh.lamps.as_slice())
}

impl ChunkStreamer {
    pub(super) fn queue_upload(
        &mut self,
        pos: ChunkPos,
        revision: u64,
        interactive: bool,
        source: Weak<Chunk>,
        mesh: Option<ChunkMesh>,
    ) {
        self.uploads.push(pos, revision, interactive, source, mesh);
        self.diag.mark(pos, StreamChunkStage::WaitUpload);
    }

    pub(super) fn waiting_to_upload(&self, pos: ChunkPos) -> bool {
        self.uploads.contains(pos) || self.groups.waiting_to_show(pos)
    }

    pub(super) fn remove_empty_mesh(&mut self, pos: ChunkPos, out: &mut StreamUpdate) {
        self.serial += 1;
        self.latest.insert(pos, self.serial);
        self.uploads.remove(pos);
        if self.live.contains(&pos) {
            let key = [pos.x, pos.y, pos.z];
            // 移除先于上传生效，防止本帧刚交出的旧网格在清空后重新上屏。
            out.meshes.retain(|mesh| mesh.key != key);
        }
        self.show(pos, None, out);
    }

    pub(super) fn send_uploads(&mut self, out: &mut StreamUpdate, group_committed: bool) {
        if self.uploads.is_empty() {
            self.uploads.finish_frame();
            return;
        }
        let mut count = out.meshes.len();
        let mut bytes: usize = out.meshes.iter().map(mesh_bytes).sum();
        let mut sent = group_committed;
        let mut order = std::mem::take(&mut self.uploads.order);
        let single = self.uploads.prepare_order(self.view_priority(), &mut order);
        for pos in single
            .into_iter()
            .chain(order.drain(..).map(|(_, pos)| pos))
        {
            let entry = &self.uploads.pending[&pos];
            if self.latest.get(&pos) != Some(&entry.revision) {
                self.uploads.remove(pos);
                continue;
            }
            let chunk = self.world.chunk(pos);
            if !chunk.is_some_and(|c| std::ptr::eq(c, entry.source.as_ptr())) {
                self.uploads.remove(pos);
                if chunk.is_some() {
                    self.wanting_mesh.insert(pos);
                    self.diag.mark(pos, StreamChunkStage::WaitMesh);
                }
                continue;
            }
            let has_mesh = entry.mesh.is_some();
            if has_mesh
                && sent
                && (count >= MESHES_PER_FRAME || bytes + entry.bytes > BYTES_PER_FRAME)
            {
                continue;
            }
            let entry = self.uploads.take(pos).expect("ready upload");
            sent |= has_mesh;
            count += usize::from(has_mesh);
            bytes += entry.bytes;
            self.show(pos, entry.mesh, out);
        }
        self.uploads.order = order;
        self.uploads.finish_frame();
    }
}

#[cfg(test)]
mod tests;
