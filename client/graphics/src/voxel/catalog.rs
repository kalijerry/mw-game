//! 体素渲染器用到的全部着色器源码，给校验测试用。加新的着色器时在这里登记。
use super::pack::{ShaderPack, Tier};

pub(crate) fn shader_sources() -> Vec<(String, String)> {
    let mut all = Vec::new();
    for pack in [
        Tier::Baseline,
        Tier::Low,
        Tier::Medium,
        Tier::High,
        Tier::Top,
        Tier::Cinema,
    ]
    .into_iter()
    .map(ShaderPack::builtin_for)
    .chain([ShaderPack::fast_raster()])
    {
        let varying = if pack.caps().deferred { "Solid" } else { "Out" };
        // 支不支持双源混合的显卡各用一种写法。
        for dual in [true, false] {
            let counted = super::overdraw::source(&pack, varying, dual);
            all.push((format!("{} 计数，双源 {dual}", pack.origin), counted));
            let compiled = pack.compiled(dual);
            if pack.caps().deferred {
                for cache in [false, true] {
                    let source = super::ray_lamps::install(
                        &compiled,
                        include_str!("shaders/top/lamp_visibility.wgsl"),
                        cache,
                    )
                    .expect("应能安装硬件灯影变体");
                    all.push((
                        format!("{} 硬件灯影，缓存 {cache}，双源 {dual}", pack.origin),
                        source,
                    ));
                }
                let sparse = super::clear::pipelines::sparse_source(compiled.clone(), false);
                assert!(sparse.contains("fn walk_grid_sparse_visibility("));
                assert!(sparse.contains("return walk_grid_sparse_visibility("));
                all.push((format!("{} 灯光细砖，双源 {dual}", pack.origin), sparse));
                let reflected = super::clear::pipelines::sparse_source(compiled.clone(), true);
                assert!(reflected.contains("met = walk_grid_reflection_bricks("));
                assert!(!reflected.contains("// REFLECTION_BRICK_HIT"));
                all.push((
                    format!("{} 灯光及倒影细砖，双源 {dual}", pack.origin),
                    reflected,
                ));
            }
            all.push((format!("{}，双源 {dual}", pack.origin), compiled));
        }
    }
    let frame = include_str!("shaders/frame.wgsl");
    all.extend(
        [
            ("frame", frame),
            ("lamp directions", crate::ray_lamps::cube_cache::SOURCE),
            // 这两张只在高、最高档单项调低时换进去。
            ("steps_low", include_str!("shaders/top/steps_low.wgsl")),
            (
                "steps_medium",
                include_str!("shaders/top/steps_medium.wgsl"),
            ),
            (
                "steps_cinema",
                include_str!("shaders/top/steps_cinema.wgsl"),
            ),
            ("heavens", super::heavens::SHADER),
            ("heavens physical", super::heavens::PHYSICAL_SHADER),
            ("rain", super::rain::SOURCE),
            ("energy", super::energy::SOURCE),
            ("plume", super::plume::SOURCE),
            ("particles", super::particles::SOURCE),
            ("nearest", include_str!("shaders/top/nearest.wgsl")),
            (
                "reflection_depth",
                include_str!("shaders/reflection_depth.wgsl"),
            ),
            ("soften", include_str!("shaders/top/soften.wgsl")),
            ("crack", super::crack::SOURCE),
            ("breach", super::breach::SOURCE),
            ("armor_overlay", super::armor_overlay::SOURCE),
            ("waves", include_str!("shaders/top/waves.wgsl")),
            ("mirror_blur", include_str!("shaders/top/mirror_blur.wgsl")),
        ]
        .map(|(name, source)| (name.to_owned(), source.to_owned())),
    );
    all
}
