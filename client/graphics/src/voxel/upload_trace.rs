//! 慢批次的上传工作量与主线程墙钟分段。

use mw_scene::voxel::ChunkMesh;
use std::time::Instant;

#[cfg(feature = "trace")]
use std::{mem::size_of_val, time::Duration};

#[derive(Clone, Copy)]
pub(super) enum Phase {
    Release,
    Water,
    Prepare,
    CreatePage,
    GrowSubmit,
    StagingAlloc,
    Pack,
    StagingWrite,
}

#[cfg(feature = "trace")]
struct Batch {
    start: Instant,
    phases: [Duration; 8],
    meshes: usize,
    source_bytes: usize,
    max_mesh: Duration,
}

#[derive(Default)]
pub(super) struct UploadTrace {
    #[cfg(feature = "trace")]
    batch: Option<Batch>,
}

impl UploadTrace {
    pub(super) fn new(_has_meshes: bool) -> Self {
        Self {
            #[cfg(feature = "trace")]
            batch: (_has_meshes && mw_trace::recording()).then(|| Batch {
                start: Instant::now(),
                phases: [Duration::ZERO; 8],
                meshes: 0,
                source_bytes: 0,
                max_mesh: Duration::ZERO,
            }),
        }
    }

    #[inline]
    pub(super) fn mesh_start(&self) -> Option<Instant> {
        #[cfg(feature = "trace")]
        return self.batch.as_ref().map(|_| Instant::now());
        #[cfg(not(feature = "trace"))]
        None
    }

    #[inline]
    pub(super) fn mesh_finished(&mut self, _start: Option<Instant>, _mesh: &ChunkMesh) {
        #[cfg(feature = "trace")]
        if let (Some(batch), Some(start)) = (&mut self.batch, _start) {
            batch.max_mesh = batch.max_mesh.max(start.elapsed());
            let bytes = |part: &mw_scene::voxel::MeshPart| {
                size_of_val(part.vertices.as_slice()) + size_of_val(part.indices.as_slice())
            };
            batch.meshes += 1;
            batch.source_bytes += bytes(&_mesh.opaque)
                + bytes(&_mesh.translucent)
                + size_of_val(_mesh.lamps.as_slice());
        }
    }

    #[inline]
    pub(super) fn measure<T>(&mut self, _phase: Phase, work: impl FnOnce() -> T) -> T {
        #[cfg(feature = "trace")]
        if let Some(batch) = &mut self.batch {
            let start = Instant::now();
            let result = work();
            batch.phases[_phase as usize] += start.elapsed();
            return result;
        }
        work()
    }

    pub(super) fn finish(self) {
        #[cfg(feature = "trace")]
        if let Some(batch) = self.batch {
            let elapsed = batch.start.elapsed();
            if elapsed >= Duration::from_millis(8) {
                batch.plot(elapsed);
            }
        }
    }
}

#[cfg(feature = "trace")]
impl Batch {
    // 只在慢批次收尾写一次各项总量。阶段墙钟不重叠，剩余含区块表和阴影失效。
    fn plot(&self, elapsed: Duration) {
        macro_rules! plot {
            ($name:literal, $value:expr) => {{
                static SITE: mw_trace::Site =
                    mw_trace::Site::new(concat!("upload.chunks.batch.", $name), file!(), line!());
                mw_trace::plot(&SITE, $value);
            }};
        }
        let ms = |duration: Duration| duration.as_secs_f64() * 1000.;
        let phase = |phase: Phase| ms(self.phases[phase as usize]);
        plot!("meshes", self.meshes as f64);
        plot!("source_bytes", self.source_bytes as f64);
        plot!("max_mesh_ms", ms(self.max_mesh));
        plot!("release_ms", phase(Phase::Release));
        plot!("water_ms", phase(Phase::Water));
        plot!("prepare_ms", phase(Phase::Prepare));
        plot!("create_page_ms", phase(Phase::CreatePage));
        plot!("grow_submit_ms", phase(Phase::GrowSubmit));
        plot!("staging_alloc_ms", phase(Phase::StagingAlloc));
        plot!("pack_ms", phase(Phase::Pack));
        plot!("staging_write_ms", phase(Phase::StagingWrite));
        plot!(
            "other_ms",
            ms(elapsed.saturating_sub(self.phases.iter().sum()))
        );
    }
}
