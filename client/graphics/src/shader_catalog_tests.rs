//! 渲染器实际交给显卡的每一份着色器都要能通过校验：漏登记或拼错，这里就红。
use crate::shader_check::{unlisted, validate};
use std::path::Path;

#[test]
fn every_shader_the_renderer_builds_is_valid() {
    let mut all: Vec<(String, String)> = [
        ("scene", include_str!("scene.wgsl")),
        ("blit", include_str!("blit.wgsl")),
        ("post", crate::post::SOURCE),
        ("post/analog", crate::post::analog::SOURCE),
        ("post/blur", include_str!("post/blur.wgsl")),
        ("post/look", crate::post::look::SOURCE),
        ("post/shutter", crate::post::shutter::SOURCE),
        ("post/warp", crate::post::warp::SOURCE),
        (
            "glass_backdrop/blur",
            include_str!("glass_backdrop/blur.wgsl"),
        ),
        ("motion", crate::motion::SOURCE),
        ("photo", include_str!("photo.wgsl")),
        ("upscale/dilate", include_str!("upscale/dilate.wgsl")),
        (
            "upscale/nss/pre",
            concat!(
                include_str!("upscale/nss/common.wgsl"),
                include_str!("upscale/nss/pre.wgsl")
            ),
        ),
        (
            "upscale/nss/post",
            concat!(
                include_str!("upscale/nss/common.wgsl"),
                include_str!("upscale/nss/post.wgsl")
            ),
        ),
        (
            "framegen/extrapolate",
            include_str!("framegen/extrapolate.wgsl"),
        ),
        ("monitor/screen", include_str!("monitor/screen.wgsl")),
        ("viewmodel/shader", crate::viewmodel::SOURCE),
        (
            "viewmodel/composite",
            include_str!("viewmodel/composite.wgsl"),
        ),
    ]
    .map(|(name, source)| (name.to_owned(), source.to_owned()))
    .into();
    all.extend(crate::optics::shader_sources());
    all.extend(crate::peek::shader_sources());
    all.extend(crate::upscale::shader_sources());
    all.extend(crate::voxel::shader_sources());

    let failed: Vec<String> = all
        .iter()
        .filter_map(|(name, source)| validate(source).err().map(|e| format!("{name}:\n{e}")))
        .collect();
    assert!(failed.is_empty(), "{}", failed.join("\n"));
    let mut sources: Vec<String> = all.into_iter().map(|(_, source)| source).collect();
    // 这一份要先换掉里面的占位词，上面校验的是换过的版本。
    sources.push(include_str!("voxel/shaders/count.wgsl").to_owned());
    // 倒影细砖与普通走格共用命中处理。清单登记模板，校验使用已展开的版本。
    sources.push(include_str!("voxel/shaders/top/voxel_reflection_bricks.wgsl").to_owned());
    // 最高档按显卡去掉一部分行，两种写法上面都校验过，这里拿没去掉之前的来找文件。
    sources.push(crate::voxel::pack::BUILTIN_TOP.to_owned());
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let missing = unlisted(&src, &sources).expect("读源码目录");
    assert!(
        missing.is_empty(),
        "这些着色器没有登记到清单里：{missing:?}"
    );
}
