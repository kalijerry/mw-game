//! 在离线校验器里按实际管线展开常量，不依赖显卡或着色器源码的排版。
use super::*;
use crate::targets::WIDE;
use crate::voxel::pack::Caps;
use wgpu::naga::back::pipeline_constants::process_overrides;
use wgpu::naga::front::wgsl;
use wgpu::naga::valid::{Capabilities, ValidationFlags, Validator};
use wgpu::naga::{Expression, Literal, ShaderStage};

#[test]
fn only_fast_display_targets_receive_the_constant() {
    let fast = ShaderPack::fast_raster().caps();
    for format in [TextureFormat::Rgba8Unorm, TextureFormat::Bgra8Unorm] {
        assert_eq!(color_constants(fast, format), &[("direct_display", 1.)]);
        assert!(color_constants(fast, format.add_srgb_suffix()).is_empty());
        // 外部包的能力固定为默认值，即使着色器有同名常量也不应覆盖。
        for caps in [
            Caps::default(),
            ShaderPack::builtin().caps(),
            ShaderPack::builtin_low().caps(),
        ] {
            assert!(color_constants(caps, format).is_empty());
        }
    }
    for format in [WIDE, TextureFormat::Rgb10a2Unorm] {
        assert!(color_constants(fast, format).is_empty());
    }
}

#[test]
fn forward_fragments_resolve_the_display_override() {
    for pack in [ShaderPack::fast_raster(), ShaderPack::builtin()] {
        let module = wgsl::parse_str(&pack.source).unwrap();
        let info = Validator::new(ValidationFlags::all(), Capabilities::all())
            .validate(&module)
            .unwrap();
        for format in [TextureFormat::Rgba8Unorm, TextureFormat::Rgba8UnormSrgb] {
            let constants = color_constants(pack.caps(), format)
                .iter()
                .map(|&(name, value)| (name.to_owned(), value))
                .collect();
            let direct = pack.caps().fast_raster && !format.is_srgb();
            for entry in ["opaque", "rims", "translucent", "sky_fs"] {
                let ep = Some((ShaderStage::Fragment, entry));
                let (resolved, _) = process_overrides(&module, &info, ep, &constants).unwrap();
                let (_, switch) = resolved
                    .constants
                    .iter()
                    .find(|(_, c)| c.name.as_deref() == Some("direct_display"))
                    .expect("片元入口应使用直写开关");
                assert_eq!(
                    resolved.global_expressions[switch.init],
                    Expression::Literal(Literal::Bool(direct)),
                    "{} {format:?} {entry}",
                    pack.origin
                );
            }
        }
    }
}
