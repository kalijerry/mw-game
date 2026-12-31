//! 离屏基准专用的主视图打光管线变体。常规绘制、以及平面倒影的管线都照常编译。

use super::{clear, deferred, pack::Tier};
use crate::Renderer;
use wgpu::{RenderPipeline, ShaderModuleDescriptor, ShaderSource, TextureFormat};

/// 一次只替换主视图打光的一个算法。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightDiagnostic {
    /// 保留单次硬阴影查询，跳过遮挡者搜索和软影取样。
    NearSoftShadows,
    /// 跳过没有阴影图的额外灯，保留方块光和有阴影图的灯。
    ExtraLamps,
    /// 跳过屏幕空间接触遮蔽，保留顶点和间接光的遮蔽。
    ContactAo,
    /// 跳过屏幕空间反射搜索，保留体素回退和环境。
    ScreenReflections,
    /// 跳过体素反射，保留屏幕空间搜索和环境。
    VoxelReflections,
}

impl LightDiagnostic {
    fn source(self, original: &str) -> Result<String, String> {
        match self {
            Self::NearSoftShadows => replace_body(
                original,
                "lamp_seen",
                "
    let a = abs(v);
    let ahead = max(a.x, max(a.y, a.z));
    let face = lamp_face(v);
    let s = lamp_place(v * (1. - 0.03 / max(ahead, 1e-4)), face);
    return textureSampleCompareLevel(lamp_maps, shadow_cmp, s.xy, k * 6 + i32(face), s.z);",
            ),
            Self::ExtraLamps => replace_body(
                original,
                "more_lamps",
                "\n    return MoreLamps(vec3(0.), 0., bounced);",
            ),
            Self::ContactAo => replace_body(original, "contact", "\n    return 1.;"),
            Self::ScreenReflections => {
                patch_body(original, "mirrored", "if SEEK_STEPS > 0 {", "if false {")
            }
            Self::VoxelReflections => patch_body(
                original,
                "mirrored",
                "let check_trace = mirrors()",
                "let check_trace = false && mirrors()",
            ),
        }
    }
}

fn body(source: &str, name: &str) -> Result<std::ops::Range<usize>, String> {
    let error = || format!("打光诊断找不到唯一的着色器函数 {name}");
    let signature = format!("\nfn {name}(");
    let mut matches = source.match_indices(&signature);
    let (start, _) = matches.next().ok_or_else(error)?;
    if matches.next().is_some() {
        return Err(error());
    }
    let start = start + source[start..].find('{').ok_or_else(error)? + 1;
    // 项目的 WGSL 把函数的右花括号独占一行，嵌套块都有缩进。
    let end = start + source[start..].find("\n}").ok_or_else(error)?;
    Ok(start..end)
}

fn replace_body(source: &str, name: &str, replacement: &str) -> Result<String, String> {
    let mut out = source.to_owned();
    out.replace_range(body(source, name)?, replacement);
    Ok(out)
}

fn patch_body(source: &str, name: &str, before: &str, after: &str) -> Result<String, String> {
    let original = &source[body(source, name)?];
    if original.matches(before).count() != 1 {
        return Err(format!("打光诊断在 {name} 找不到唯一的替换位置"));
    }
    replace_body(source, name, &original.replace(before, after))
}

pub(super) struct DiagnosticPipeline {
    pub format: TextureFormat,
    pub pipeline: RenderPipeline,
}

impl Renderer {
    /// 为离屏基准选择主视图打光变体。请先按指定画质完成首次绘制，随后保持渲染格式。
    /// 传 `None` 恢复正常管线。每次切换从同一超分抖动序号和空历史开始。
    pub fn set_light_diagnostic(&mut self, variant: Option<LightDiagnostic>) -> Result<(), String> {
        if self.screen.present_mode().is_some() {
            return Err("打光诊断仅支持离屏绘制".into());
        }
        let v = self.voxel.as_mut().ok_or("尚未安装区块渲染器")?;
        if !matches!(v.tier(), Tier::Top | Tier::Cinema) || !v.pack.is_builtin() {
            return Err("打光诊断需要内置最高档".into());
        }
        let output = self.stage.output();
        let device = &self.screen.device;
        v.diagnostic_light = match variant {
            None => None,
            Some(variant) => {
                let source = variant.source(&v.pack.source)?;
                let source = clear::pipelines::source(device, &source, false);
                let pipeline = crate::guarded(device, || {
                    let module = device.create_shader_module(ShaderModuleDescriptor {
                        label: Some("diagnostic light"),
                        source: ShaderSource::Wgsl(source.into()),
                    });
                    deferred::light_pipeline(device, &module, &v.layouts.lit, output)
                })?;
                Some(DiagnosticPipeline {
                    format: output.format,
                    pipeline,
                })
            }
        };
        self.stage.reset_diagnostic_history();
        Ok(())
    }

    /// 校验指定的变体仍能按刚画出的场景颜色格式生效。
    pub fn light_diagnostic_ready(&self) -> bool {
        let format = self.stage.output().format;
        self.voxel
            .as_ref()
            .and_then(|v| v.diagnostic_light.as_ref())
            .is_some_and(|test| test.format == format)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::pack::ShaderPack;

    #[test]
    fn variants_change_only_one_named_function_in_the_top_pack() {
        use LightDiagnostic::*;
        let baseline = ShaderPack::builtin_top().source;
        for (variant, name) in [
            (NearSoftShadows, "lamp_seen"),
            (ExtraLamps, "more_lamps"),
            (ContactAo, "contact"),
            (ScreenReflections, "mirrored"),
            (VoxelReflections, "mirrored"),
        ] {
            let altered = variant.source(&baseline).unwrap();
            let old = body(&baseline, name).unwrap();
            let new = body(&altered, name).unwrap();
            assert_eq!(&baseline[..old.start], &altered[..new.start]);
            assert_eq!(&baseline[old.end..], &altered[new.end..]);
            assert_ne!(&baseline[old], &altered[new]);
            let mut pack = ShaderPack::builtin_top();
            pack.source = altered;
            for dual in [false, true] {
                crate::shader_check::validate(&pack.compiled(dual)).unwrap();
            }
        }
    }

    #[test]
    fn unsupported_shader_shape_is_an_error() {
        assert!(LightDiagnostic::ExtraLamps.source("malformed").is_err());
        assert!(LightDiagnostic::ScreenReflections
            .source("\nfn mirrored() {\n}")
            .is_err());
    }
}
