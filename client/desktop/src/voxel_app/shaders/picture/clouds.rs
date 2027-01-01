//! 画面设置中的预设和自定义形态共用数值，渲染器无需了解预设名称。
use mw_graphics::Renderer;
use mw_ui::settings::picture::CloudPrefs;

pub(super) fn sync(gpu: &mut Renderer, c: CloudPrefs) {
    if let Some((v, _)) = gpu.voxels() {
        v.set_weather_clouds(mw_graphics::voxel::WeatherClouds {
            shape: c.shape(),
            orders: c.orders,
            km: c.km,
            checkerboard: c.checkerboard,
            guard: c.guard,
            stained: c.stained,
        });
    }
}
