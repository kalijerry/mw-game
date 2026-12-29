//! 动态网格（掉落物与生物）方向光阴影深度绘制辅助。

use std::ptr::NonNull;

use bytemuck::{Pod, Zeroable};
use objc2::runtime::ProtocolObject;
use objc2_metal::{MTLBuffer, MTLIndexType, MTLPrimitiveType, MTLRenderCommandEncoder};

/// 供阴影深度通道消费的只读动态网格合并缓冲视图。
#[derive(Clone, Copy)]
pub(crate) struct DynamicShadowBatch<'a> {
    /// 已按当前 `RenderOrigin` 减原点合并的 `WorldVoxelVertex` 缓冲。
    pub(crate) vertex_buf: &'a ProtocolObject<dyn MTLBuffer>,
    /// 重基址后的 `u32` 索引缓冲。
    pub(crate) index_buf: &'a ProtocolObject<dyn MTLBuffer>,
    /// 索引总数（为 0 时跳过绘制）。
    pub(crate) index_count: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
struct DynamicShadowUniforms {
    light_vp: [f32; 16],
    offset: [f32; 4],
}

fn build_shadow_uniforms(light_vp: &[f32; 16]) -> DynamicShadowUniforms {
    DynamicShadowUniforms {
        light_vp: *light_vp,
        offset: [0.0; 4],
    }
}

/// 复用 `world_pso`（`vs_shadow_world`、`offset = [0; 4]`）编码动态网格阴影深度绘制。
pub(crate) fn encode_dynamic_shadow(
    encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>,
    light_vp: &[f32; 16],
    batch: Option<DynamicShadowBatch<'_>>,
) -> bool {
    let Some(batch) = batch.filter(|b| b.index_count > 0) else {
        return false;
    };
    let u = build_shadow_uniforms(light_vp);
    let bytes = bytemuck::bytes_of(&u);
    // SAFETY: 统一字节（80 字节）、顶点与索引缓冲均匹配 `shadow.wgsl` 的 `vs_shadow_world` 槽位。
    unsafe {
        encoder.setVertexBytes_length_atIndex(
            NonNull::new_unchecked(bytes.as_ptr() as *mut std::ffi::c_void),
            bytes.len(),
            0,
        );
        encoder.setVertexBuffer_offset_atIndex(Some(batch.vertex_buf), 0, 1);
        encoder.drawIndexedPrimitives_indexCount_indexType_indexBuffer_indexBufferOffset(
            MTLPrimitiveType::Triangle,
            batch.index_count,
            MTLIndexType::UInt32,
            batch.index_buf,
            0,
        );
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dynamic_shadow_uniforms_use_zero_offset_and_match_80_bytes() {
        let vp = [
            1.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, 3.0, 0.0, 4.0, 5.0, 6.0, 1.0,
        ];
        let u = build_shadow_uniforms(&vp);
        assert_eq!(std::mem::size_of::<DynamicShadowUniforms>(), 80);
        assert_eq!(u.light_vp, vp);
        assert_eq!(u.offset, [0.0; 4]);
    }
}
