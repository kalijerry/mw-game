//! 内置着色器包的源码：各档由哪些文件拼成。
macro_rules! forward_with {
    ($sampling:literal) => {
        concat!(
            include_str!("../voxel.wgsl"),
            include_str!("../shaders/atlas.wgsl"),
            include_str!("../shaders/creature_pose.wgsl"),
            include_str!("../shaders/creature.wgsl"),
            include_str!("../shaders/dry_hull.wgsl"),
            include_str!($sampling),
            include_str!("../shaders/flame_shape.wgsl"),
            include_str!("../shaders/flame.wgsl")
        )
    };
}
pub const BUILTIN: &str = forward_with!("../shaders/tile_smooth.wgsl");
pub(super) const FAST_RASTER: &str = forward_with!("../shaders/tile_fast.wgsl");
/// 分层画法和轻量画法共用的顶点、贴图、生物和火苗；后面的文件给出这一套自己的天空、受光、阴影、云和水面。
macro_rules! shared_with {
    ($($own:literal),+) => {
        concat!(
            include_str!("../shaders/frame.wgsl"),
            include_str!("../shaders/surface.wgsl"),
            include_str!("../shaders/atlas.wgsl"),
            include_str!("../shaders/creature_pose.wgsl"),
            include_str!("../shaders/creature.wgsl"),
            include_str!("../shaders/dry_hull.wgsl"),
            include_str!("../shaders/tile_smooth.wgsl"),
            include_str!("../shaders/flame_shape.wgsl"),
            include_str!("../shaders/flame.wgsl"),
            $(include_str!($own)),+
        )
    };
}
/// 低档和标准档的轻量画法：一遍画完，自己的受光、阴影和天空在 `shaders/lite/`。两档只差取样次数表。
macro_rules! lite_with {
    ($steps:literal) => {
        shared_with!(
            $steps,
            "../shaders/sun_far.wgsl",
            "../shaders/clouds.wgsl",
            "../shaders/lite/clouds.wgsl",
            "../shaders/lite/light.wgsl",
            "../shaders/lite/shadow.wgsl",
            "../shaders/lite/sky.wgsl",
            "../shaders/lite/water.wgsl"
        )
    };
}
/// 高档和最高档共用画法，远处的阴影用 `sun_far.wgsl`，其余在 `shaders/top/` 里。两档只差取样次数表和 [`Detail`](crate::voxel::detail::Detail)。
macro_rules! layered_with {
    ($steps:literal) => {
        shared_with!(
            "../shaders/water.wgsl",
            "../shaders/sky.wgsl",
            "../shaders/vertex_light.wgsl",
            "../shaders/light.wgsl",
            $steps,
            "../shaders/sun_far.wgsl",
            "../shaders/top/sun_shadow.wgsl",
            "../shaders/clouds.wgsl",
            "../shaders/clouds_march.wgsl",
            "../shaders/top/material.wgsl",
            "../shaders/top/pbr_channels.wgsl",
            "../shaders/top/rain_surface.wgsl",
            "../shaders/top/sss.wgsl",
            "../shaders/top/relief.wgsl",
            "../shaders/top/relief_smooth.wgsl",
            "../shaders/top/daylight.wgsl",
            "../shaders/top/astro_night.wgsl",
            "../shaders/top/sky.wgsl",
            "../shaders/top/clouds.wgsl",
            "../shaders/top/clouds_high.wgsl",
            "../shaders/top/clouds_styles.wgsl",
            "../shaders/top/clouds_weather.wgsl",
            "../shaders/top/clouds_mid.wgsl",
            "../shaders/top/shade.wgsl",
            "../shaders/top/mirror.wgsl",
            "../shaders/top/received.wgsl",
            "../shaders/top/voxel_lod.wgsl",
            "../shaders/top/voxel_trace.wgsl",
            "../shaders/top/voxel_grid.wgsl",
            "../shaders/top/movers.wgsl",
            "../shaders/top/reflection_hiz.wgsl",
            "../shaders/top/reflection_projection.wgsl",
            "../shaders/top/path_reuse.wgsl",
            "../shaders/top/hit_types.wgsl",
            "../shaders/top/hit_history.wgsl",
            "../shaders/top/reflection.wgsl",
            "../shaders/top/reflection_lobe.wgsl",
            "../shaders/top/reflection_history.wgsl",
            "../shaders/top/indirect.wgsl",
            "../shaders/top/contact.wgsl",
            "../shaders/top/gi_contact.wgsl",
            "../shaders/top/clear.wgsl",
            "../shaders/top/solid.wgsl",
            "../shaders/top/cast.wgsl",
            "../shaders/top/creature.wgsl",
            "../shaders/top/leafage.wgsl",
            "../shaders/top/puddle_bounce.wgsl",
            "../shaders/top/puddles.wgsl",
            "../shaders/top/flame.wgsl",
            "../shaders/top/panel_light.wgsl",
            "../shaders/top/lamps.wgsl",
            "../shaders/top/lamps_more.wgsl",
            "../shaders/top/lamps_budget.wgsl",
            "../shaders/top/lamp_movers.wgsl",
            "../shaders/top/lamp_visibility.wgsl",
            "../shaders/top/local_lights.wgsl",
            "../shaders/top/gi_depth.wgsl",
            "../shaders/top/light.wgsl",
            "../shaders/top/water_body.wgsl",
            "../shaders/top/water.wgsl",
            "../shaders/top/water_below.wgsl",
            "../shaders/top/water_echo.wgsl",
            "../shaders/top/water_run.wgsl",
            "../shaders/top/water_far.wgsl",
            "../shaders/top/water_glint.wgsl",
            "../shaders/top/water_mirror.wgsl",
            "../shaders/top/water_parallax.wgsl",
            "../shaders/top/water_planar.wgsl",
            "../shaders/top/water_rain.wgsl",
            "../shaders/top/water_refract.wgsl",
            "../shaders/top/water_types.wgsl",
            "../shaders/top/clear_marks.wgsl",
            "../shaders/top/clear_cracks.wgsl",
            "../shaders/top/clear_echo.wgsl",
            "../shaders/top/clear_refract.wgsl",
            "../shaders/top/clear_body.wgsl",
            "../shaders/top/glass_frame.wgsl",
            "../shaders/top/clear_glass.wgsl",
            "../shaders/top/clear_thick.wgsl",
            "../shaders/top/clear_caustic.wgsl",
            "../shaders/top/stained.wgsl",
            "../shaders/top/air.wgsl",
            "../shaders/top/air_physical.wgsl",
            "../shaders/top/air_beams.wgsl",
            "../shaders/top/air_clouds.wgsl",
            "../shaders/top/air_stained_beams.wgsl",
            "../shaders/top/water_caustic.wgsl",
            "../shaders/top/water_caustic_rt.wgsl",
            "../shaders/top/water_sunk.wgsl"
        )
    };
}
pub const BUILTIN_LOW: &str = lite_with!("../shaders/lite/steps_low.wgsl");
pub const BUILTIN_MEDIUM: &str = lite_with!("../shaders/lite/steps_medium.wgsl");
pub const BUILTIN_HIGH: &str = layered_with!("../shaders/top/steps_high.wgsl");
pub const BUILTIN_TOP: &str = layered_with!("../shaders/top/steps_top.wgsl");
pub const BUILTIN_CINEMA: &str = layered_with!("../shaders/top/steps_cinema.wgsl");
