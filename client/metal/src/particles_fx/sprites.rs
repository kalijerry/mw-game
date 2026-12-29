//! 粒子通道内置小精灵纹理数组生成（8 层 16×16 RGBA；层 5 为纯黑径向高斯接触阴影）。

use std::ptr::NonNull;

use mw_scene::voxel::particles::ParticleSprite;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLDevice, MTLOrigin, MTLPixelFormat, MTLRegion, MTLSize, MTLStorageMode, MTLTexture,
    MTLTextureDescriptor, MTLTextureType, MTLTextureUsage,
};

const SIDE: usize = 16;
const LAYERS: usize = 8;

/// 计算径向高斯衰减接触阴影不透明度；圆外（`r >= 1.0`）严格归零。
fn shadow_alpha(dx: f32, dy: f32) -> f32 {
    let r2 = dx * dx + dy * dy;
    if r2 >= 1.0 {
        return 0.0;
    }
    let k = 4.0f32;
    let edge = (-k).exp();
    (((-k * r2).exp() - edge) / (1.0 - edge)).clamp(0.0, 1.0)
}

fn sprite_pixel(layer: usize, x: usize, y: usize) -> [u8; 4] {
    if layer == usize::from(ParticleSprite::Shadow.layer()) {
        let c = (SIDE as f32 - 1.0) * 0.5;
        let dx = (x as f32 - c) / c;
        let dy = (y as f32 - c) / c;
        return [0, 0, 0, (shadow_alpha(dx, dy) * 255.0).round() as u8];
    }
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
    [255, 255, 255, (alpha * 255.0) as u8]
}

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
                let idx = (y * SIDE + x) * 4;
                px[idx..idx + 4].copy_from_slice(&sprite_pixel(layer, x, y));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shadow_layer_is_black_gaussian_with_zero_edges() {
        let layer = usize::from(ParticleSprite::Shadow.layer());
        for y in 0..SIDE {
            for x in 0..SIDE {
                let px = sprite_pixel(layer, x, y);
                assert_eq!(&px[..3], &[0, 0, 0]);
                if x == 0 || x + 1 == SIDE || y == 0 || y + 1 == SIDE {
                    assert_eq!(px[3], 0, "edge pixel ({x},{y}) must have zero alpha");
                }
            }
        }
        let center = sprite_pixel(layer, SIDE / 2, SIDE / 2)[3];
        let mid = sprite_pixel(layer, SIDE / 2 + 3, SIDE / 2)[3];
        assert!(center > 200 && mid > 0 && mid < center);
    }
}
