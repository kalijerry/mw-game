//! 第一人称手部纹理数组上传与顶点描述符辅助。

use std::ptr::NonNull;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLDevice, MTLOrigin, MTLPixelFormat, MTLRegion, MTLSize, MTLStorageMode, MTLTexture,
    MTLTextureDescriptor, MTLTextureType, MTLTextureUsage, MTLVertexDescriptor, MTLVertexFormat,
    MTLVertexStepFunction,
};

use super::{resize_nearest_rgba, HandImage, HandVertex};

const TILE_SIDE: u32 = 64;

pub(super) fn upload_images(
    device: &ProtocolObject<dyn MTLDevice>,
    images: &[HandImage],
) -> Result<Retained<ProtocolObject<dyn MTLTexture>>, String> {
    let count = images.len().clamp(1, 2048);
    let desc = MTLTextureDescriptor::new();
    desc.setTextureType(MTLTextureType::Type2DArray);
    desc.setPixelFormat(MTLPixelFormat::RGBA8Unorm);
    // SAFETY: 宽高 >= 1、数组层数 >= 1 且不超过苹果 GPU 限制。
    unsafe {
        desc.setWidth(TILE_SIDE as usize);
        desc.setHeight(TILE_SIDE as usize);
        desc.setArrayLength(count);
        desc.setMipmapLevelCount(1);
    }
    desc.setStorageMode(MTLStorageMode::Shared);
    desc.setUsage(MTLTextureUsage::ShaderRead);
    let tex = device
        .newTextureWithDescriptor(&desc)
        .ok_or_else(|| "创建手部纹理数组失败".to_string())?;
    let region = MTLRegion {
        origin: MTLOrigin { x: 0, y: 0, z: 0 },
        size: MTLSize {
            width: TILE_SIDE as usize,
            height: TILE_SIDE as usize,
            depth: 1,
        },
    };
    let bpr = (TILE_SIDE * 4) as usize;
    for (idx, img) in images.iter().take(2048).enumerate() {
        let scaled = resize_nearest_rgba(img, TILE_SIDE);
        // SAFETY: `scaled` 长度为 `TILE_SIDE * TILE_SIDE * 4`，匹配区域与步长。
        unsafe {
            tex.replaceRegion_mipmapLevel_slice_withBytes_bytesPerRow_bytesPerImage(
                region,
                0,
                idx,
                NonNull::new_unchecked(scaled.as_ptr() as *mut std::ffi::c_void),
                bpr,
                0,
            );
        }
    }
    Ok(tex)
}

pub(super) fn hand_vertex_descriptor() -> Retained<MTLVertexDescriptor> {
    let vd = MTLVertexDescriptor::new();
    // SAFETY: 属性索引 0..4 对齐 36 字节 `HandVertex`。
    unsafe {
        for (idx, fmt, offset) in [
            (0, MTLVertexFormat::Float3, 0),
            (1, MTLVertexFormat::Float3, 12),
            (2, MTLVertexFormat::Float2, 24),
            (3, MTLVertexFormat::UInt, 32),
        ] {
            let a = vd.attributes().objectAtIndexedSubscript(idx);
            a.setFormat(fmt);
            a.setOffset(offset);
            a.setBufferIndex(1);
        }
        let l = vd.layouts().objectAtIndexedSubscript(1);
        l.setStride(std::mem::size_of::<HandVertex>());
        l.setStepFunction(MTLVertexStepFunction::PerVertex);
    }
    vd
}
