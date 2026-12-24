//! 粒子通道内置小精灵纹理数组生成（烟雾、气泡、火花、水花等 8 层 16×16 RGBA）。

use std::ptr::NonNull;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLDevice, MTLOrigin, MTLPixelFormat, MTLRegion, MTLSize, MTLStorageMode, MTLTexture,
    MTLTextureDescriptor, MTLTextureType, MTLTextureUsage,
};

const SIDE: usize = 16;
const LAYERS: usize = 8;

/// 创建包含柔和圆形/菱形小精灵的 2D 纹理数组（供 `ParticleSource::Sprite` 采样）。
pub(super) fn make_sprite_array(
    device: &ProtocolObject<dyn MTLDevice>,
) -> Result<Retained<ProtocolObject<dyn MTLTexture>>, String> {
    let desc = MTLTextureDescriptor::new();
    desc.setTextureType(MTLTextureType::Type2DArray);
    desc.setPixelFormat(MTLPixelFormat::RGBA8Unorm);
    // SAFETY: 宽高 >= 1、层数 = 8。
    unsafe {
        desc.setWidth(SIDE);
        desc.setHeight(SIDE);
        desc.setArrayLength(LAYERS);
        desc.setMipmapLevelCount(1);
    }
    desc.setStorageMode(MTLStorageMode::Shared);
    desc.setUsage(MTLTextureUsage::ShaderRead);
    let tex = device
        .newTextureWithDescriptor(&desc)
        .ok_or_else(|| "创建粒子精灵纹理数组失败".to_string())?;
    let region = MTLRegion {
        origin: MTLOrigin { x: 0, y: 0, z: 0 },
        size: MTLSize {
            width: SIDE,
            height: SIDE,
            depth: 1,
        },
    };
    for layer in 0..LAYERS {
        let mut px = vec![0u8; SIDE * SIDE * 4];
        for y in 0..SIDE {
            for x in 0..SIDE {
                let u = (x as f32 + 0.5) / SIDE as f32 * 2.0 - 1.0;
                let v = (y as f32 + 0.5) / SIDE as f32 * 2.0 - 1.0;
                let d = (u * u + v * v).sqrt();
                let alpha = if layer == 1 {
                    // 空心气泡环
                    let ring = (1.0 - (d - 0.65).abs() * 4.2).clamp(0.0, 1.0);
                    ring.max(if (u + 0.35).hypot(v + 0.35) < 0.22 {
                        0.9
                    } else {
                        0.0
                    })
                } else {
                    (1.0 - d).clamp(0.0, 1.0).powf(1.4)
                };
                let idx = (y * SIDE + x) * 4;
                px[idx] = 255;
                px[idx + 1] = 255;
                px[idx + 2] = 255;
                px[idx + 3] = (alpha * 255.0) as u8;
            }
        }
        // SAFETY: `px` 长度等于 `SIDE * SIDE * 4`。
        unsafe {
            tex.replaceRegion_mipmapLevel_slice_withBytes_bytesPerRow_bytesPerImage(
                region,
                0,
                layer,
                NonNull::new_unchecked(px.as_ptr() as *mut std::ffi::c_void),
                SIDE * 4,
                0,
            );
        }
    }
    Ok(tex)
}
