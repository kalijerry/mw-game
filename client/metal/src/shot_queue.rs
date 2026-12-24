//! 统一与异步截图队列及完成回报，便于后续 `agent/shot.rs` 直接对接。
//!
//! - 显式传入 `draw(..., Some(path))` 时同步等待 GPU 落盘并写入完成队列；
//! - 调用 `request_screenshot(path)` 时在同一命令缓冲内追加拷贝到共享暂存缓冲，
//!   随后在后续帧或 `poll_shots()` 时通过 `MTLCommandBuffer::status()` 非阻塞轮询完成并写出 PNG。

#[cfg(any(target_os = "macos", test))]
use std::collections::VecDeque;
use std::path::PathBuf;

/// 单次截图任务的完成回报。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShotOutcome {
    /// 目标 PNG 路径。
    pub path: PathBuf,
    /// 截图宽度（像素）。
    pub width: u32,
    /// 截图高度（像素）。
    pub height: u32,
    /// 写入结果（成功为 `Ok(())`，失败为原因文本）。
    pub result: Result<(), String>,
}

/// 跨平台截图请求队列与回报缓冲。
#[cfg(any(target_os = "macos", test))]
#[derive(Default)]
pub(crate) struct ShotQueueState {
    requested: VecDeque<PathBuf>,
    outcomes: VecDeque<ShotOutcome>,
}

#[cfg(any(target_os = "macos", test))]
impl ShotQueueState {
    /// 登记一张待异步捕获的截图路径。
    pub(crate) fn request(&mut self, path: PathBuf) {
        self.requested.push_back(path);
    }

    /// 取出下一帧需要编码异步回读的目标路径。
    pub(crate) fn pop_request(&mut self) -> Option<PathBuf> {
        self.requested.pop_front()
    }

    /// 记录一次已完成或失败的截图回报。
    pub(crate) fn push_outcome(&mut self, outcome: ShotOutcome) {
        self.outcomes.push_back(outcome);
    }

    /// 一次性取走全部已完成或失败的截图回报。
    pub(crate) fn take_outcomes(&mut self) -> Vec<ShotOutcome> {
        self.outcomes.drain(..).collect()
    }
}

#[cfg(target_os = "macos")]
mod gpu {
    use std::path::PathBuf;

    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2_metal::{
        MTLBlitCommandEncoder, MTLBuffer, MTLCommandBuffer, MTLCommandBufferStatus,
        MTLCommandEncoder, MTLDevice, MTLOrigin, MTLPixelFormat, MTLResourceOptions, MTLSize,
        MTLTexture,
    };

    use super::{ShotOutcome, ShotQueueState};
    use crate::surface::{convert_row_to_rgba, write_png};

    struct PendingShot {
        path: PathBuf,
        width: usize,
        height: usize,
        row_bytes: usize,
        format: MTLPixelFormat,
        cmd: Retained<ProtocolObject<dyn MTLCommandBuffer>>,
        staging: Retained<ProtocolObject<dyn MTLBuffer>>,
    }

    /// macOS 原生非阻塞截图回读管理器。
    #[derive(Default)]
    pub(crate) struct ShotQueue {
        state: ShotQueueState,
        pending: Vec<PendingShot>,
    }

    impl ShotQueue {
        pub(crate) fn request(&mut self, path: PathBuf) {
            self.state.request(path);
        }

        pub(crate) fn pop_request(&mut self) -> Option<PathBuf> {
            self.state.pop_request()
        }

        pub(crate) fn record_outcome(&mut self, outcome: ShotOutcome) {
            self.state.push_outcome(outcome);
        }

        pub(crate) fn take_outcomes(&mut self) -> Vec<ShotOutcome> {
            self.poll();
            self.state.take_outcomes()
        }

        /// 在当前提交前的命令缓冲内编码异步纹理→共享缓冲拷贝。
        pub(crate) fn encode_copy(
            &mut self,
            device: &ProtocolObject<dyn MTLDevice>,
            cmd: &Retained<ProtocolObject<dyn MTLCommandBuffer>>,
            texture: &ProtocolObject<dyn MTLTexture>,
            path: PathBuf,
        ) -> Result<(), String> {
            let width = texture.width();
            let height = texture.height();
            let format = texture.pixelFormat();
            let bpp: usize = match format {
                MTLPixelFormat::BGRA8Unorm | MTLPixelFormat::RGBA8Unorm => 4,
                MTLPixelFormat::RGBA16Float => 8,
                other => return Err(format!("异步截图不支持像素格式: {other:?}")),
            };
            let row_bytes = (width * bpp).div_ceil(256) * 256;
            let total_bytes = row_bytes * height;
            let staging = device
                .newBufferWithLength_options(total_bytes, MTLResourceOptions::StorageModeShared)
                .ok_or_else(|| "分配异步截图暂存 MTLBuffer 失败".to_string())?;
            let blit = cmd
                .blitCommandEncoder()
                .ok_or_else(|| "创建异步截图 BlitCommandEncoder 失败".to_string())?;
            let origin = MTLOrigin { x: 0, y: 0, z: 0 };
            let size = MTLSize {
                width,
                height,
                depth: 1,
            };
            // SAFETY: 目标缓冲按 256 字节对齐分配，长度覆盖全部像素行。
            unsafe {
                blit.copyFromTexture_sourceSlice_sourceLevel_sourceOrigin_sourceSize_toBuffer_destinationOffset_destinationBytesPerRow_destinationBytesPerImage(
                    texture,
                    0,
                    0,
                    origin,
                    size,
                    &staging,
                    0,
                    row_bytes,
                    total_bytes,
                );
            }
            blit.endEncoding();
            self.pending.push(PendingShot {
                path,
                width,
                height,
                row_bytes,
                format,
                cmd: cmd.clone(),
                staging,
            });
            Ok(())
        }

        /// 非阻塞检查所有在途命令缓冲是否已完成并写出 PNG。
        pub(crate) fn poll(&mut self) {
            let mut still_pending = Vec::new();
            for shot in self.pending.drain(..) {
                let status = shot.cmd.status();
                if status == MTLCommandBufferStatus::Completed {
                    let bpp = match shot.format {
                        MTLPixelFormat::RGBA16Float => 8,
                        _ => 4,
                    };
                    let total_bytes = shot.row_bytes * shot.height;
                    // SAFETY: 命令缓冲状态为 Completed，共享缓冲写入已完成且 CPU 可读。
                    let raw = unsafe {
                        std::slice::from_raw_parts(
                            shot.staging.contents().as_ptr().cast::<u8>(),
                            total_bytes,
                        )
                    };
                    let mut rgba = vec![0u8; shot.width * shot.height * 4];
                    for y in 0..shot.height {
                        let src_row =
                            &raw[y * shot.row_bytes..y * shot.row_bytes + shot.width * bpp];
                        let dst_row = &mut rgba[y * shot.width * 4..(y + 1) * shot.width * 4];
                        convert_row_to_rgba(shot.format, src_row, dst_row);
                    }
                    let result =
                        write_png(&shot.path, shot.width as u32, shot.height as u32, &rgba);
                    self.state.push_outcome(ShotOutcome {
                        path: shot.path,
                        width: shot.width as u32,
                        height: shot.height as u32,
                        result,
                    });
                } else if status == MTLCommandBufferStatus::Error {
                    let msg = shot
                        .cmd
                        .error()
                        .map(|e| e.to_string())
                        .unwrap_or_else(|| "Metal 命令缓冲执行失败".into());
                    self.state.push_outcome(ShotOutcome {
                        path: shot.path,
                        width: shot.width as u32,
                        height: shot.height as u32,
                        result: Err(msg),
                    });
                } else {
                    still_pending.push(shot);
                }
            }
            self.pending = still_pending;
        }

        /// 阻塞等待所有在途异步截图命令缓冲执行完成（结果在 [`Self::take_outcomes`] 中落盘回报）。
        pub(crate) fn wait_pending(&self) {
            for shot in &self.pending {
                shot.cmd.waitUntilCompleted();
            }
        }
    }
}

#[cfg(target_os = "macos")]
pub(crate) use self::gpu::ShotQueue;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shot_queue_state_roundtrips_requests_and_outcomes() {
        let mut q = ShotQueueState::default();
        let p = PathBuf::from("/tmp/example-shot.png");
        q.request(p.clone());
        assert_eq!(q.pop_request(), Some(p.clone()));
        assert_eq!(q.pop_request(), None);

        q.push_outcome(ShotOutcome {
            path: p.clone(),
            width: 320,
            height: 240,
            result: Ok(()),
        });
        let got = q.take_outcomes();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].path, p);
        assert!(got[0].result.is_ok());
        assert!(q.take_outcomes().is_empty());
    }
}
