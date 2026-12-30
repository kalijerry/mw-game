//! #6012 反射追踪等价早退与去重取样的离线确定性验证（不依赖 GPU）。
mod cases;
mod hiz;
mod mirrored;
mod model;
mod seek;

use mirrored::run_mirrored;
use model::{Buffer, Config, PixelData, RayIn};
use mw_graphics::voxel::pack::{ShaderPack, Tier};
use wgpu::naga::front::wgsl;
use wgpu::naga::valid::{Capabilities, ValidationFlags, Validator};

fn px(
    depth: f32,
    lit: [f32; 4],
    shape_z: f32,
    albedo: [f32; 3],
    mat: [f32; 4],
    mover: bool,
) -> PixelData {
    PixelData {
        depth,
        lit,
        shape: [0.5, 0.5, shape_z, 1.0],
        albedo,
        mat,
        is_mover: mover,
    }
}

fn solid_buffer(w: i32, h: i32, fill: impl Fn(i32, i32) -> PixelData) -> Buffer {
    let mut pixels = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            pixels.push(fill(x, y));
        }
    }
    Buffer { w, h, pixels }
}

fn assert_same(
    label: &str,
    buf: &Buffer,
    cfg: &Config,
    ray: &RayIn,
) -> (model::Outcome, model::Outcome) {
    let old = run_mirrored(buf, cfg, ray, false);
    let new = run_mirrored(buf, cfg, ray, true);
    for i in 0..3 {
        assert_eq!(
            old.color[i].to_bits(),
            new.color[i].to_bits(),
            "{label}: 通道 {i} 不一致 old={:?} new={:?}",
            old.color,
            new.color
        );
    }
    assert_eq!(
        old.mirror_wary.to_bits(),
        new.mirror_wary.to_bits(),
        "{label}: mirror_wary 不一致 old={} new={}",
        old.mirror_wary,
        new.mirror_wary
    );
    assert!(
        new.counts.total_tex() <= old.counts.total_tex(),
        "{label}: 总读取变多 old={} new={}",
        old.counts.total_tex(),
        new.counts.total_tex()
    );
    assert!(
        new.counts.depth <= old.counts.depth,
        "{label}: 深度读取变多 old={} new={}",
        old.counts.depth,
        new.counts.depth
    );
    (old, new)
}

fn base_cfg() -> Config {
    Config {
        hiz: false,
        seek_steps: 36,
        soaked_rays: 2,
        soaked_ground: 0.0,
        tracing_steps: 64.0,
        tracing_rough: 0.85,
        planar_z: 0.0,
        has_movers: false,
        mover_hit_t: None,
        mover_brushed: false,
        trace_found: 0.0,
        trace_open: 0.0,
        trace_light: [0.0; 3],
    }
}

fn base_ray() -> RayIn {
    RayIn {
        rough: 0.12,
        metal: 0.0,
        thin: 0.0,
        sky: 0.8,
        ao: 1.0,
        ray_y: 0.3,
        from_z: 2.0,
        dir_z: 1.0,
        screen_u: 0.5,
        screen_du: 0.002,
    }
}

#[test]
fn layered_shaders_validate_and_preserve_reflection_guards() {
    for tier in [Tier::Low, Tier::Medium, Tier::High, Tier::Top] {
        let pack = ShaderPack::builtin_for(tier);
        for dual in [true, false] {
            let src = pack.compiled(dual);
            let module = wgsl::parse_str(&src)
                .unwrap_or_else(|e| panic!("{}: {}", pack.origin, e.emit_to_string(&src)));
            Validator::new(ValidationFlags::all(), Capabilities::all())
                .validate(&module)
                .unwrap_or_else(|e| panic!("{}: {}", pack.origin, e.emit_to_string(&src)));
        }
    }
    let src = include_str!("../../src/voxel/shaders/top/reflection.wgsl");
    for needle in [
        "struct DepthTap",
        "grazed_cached",
        "let overwritten =",
        "if all(raw == vec3(0.)) { return vec3(0.); }",
        "if SEEK_STEPS > 0 {",
        "if hit_mix >= 1.",
        "MIRROR_FRESH",
        "SOAKED_RAYS",
    ] {
        assert!(src.contains(needle), "reflection.wgsl 缺少 {needle}");
    }
    let trace_pos = src.find("traced = trace_lobe(").expect("trace_lobe 调用");
    let far_pos = src
        .find("far = outside(r, s.rough);")
        .expect("outside 调用");
    assert!(
        far_pos > trace_pos,
        "far = outside(...) 应推迟到 seek 与 trace_lobe 之后"
    );
}

#[test]
fn depth_reuse_black_albedo_and_indoor_metal_save_reads_exactly() {
    let wall = solid_buffer(64, 64, |_, _| {
        px(
            5.0,
            [0.0, 0.5, 0.8, 0.0],
            0.1,
            [0.0; 3],
            [0.2, 1.0, 0.0, 0.0],
            false,
        )
    });
    let mut cfg = base_cfg();
    let ray = RayIn {
        screen_du: 0.0,
        sky: 0.9,
        ..base_ray()
    };
    let (old, new) = assert_same("pure_black_hit", &wall, &cfg, &ray);
    assert!(
        new.counts.depth < old.counts.depth,
        "同像素二分应复用深度读取"
    );
    assert_eq!(new.counts.material, 0, "纯黑反照率应跳过材质读取");
    assert_eq!(new.counts.mirror_map, 0, "完整屏幕命中应跳过环境贴图读取");
    assert_eq!(new.counts.cloud_steps, 0, "完整屏幕命中应跳过云步进");

    // 室内金属被镜面命中：跳过 metal_seen 内的环境贴图读取。
    let indoor_metal = solid_buffer(64, 64, |_, _| {
        px(
            5.0,
            [0.0, 0.7, 0.0, 0.0],
            0.1,
            [0.6, 0.6, 0.6],
            [0.2, 1.0, 0.0, 0.0],
            false,
        )
    });
    let (_, new_m) = assert_same("indoor_metal_hit", &indoor_metal, &cfg, &ray);
    assert_eq!(new_m.counts.mirror_map, 0, "室内金属命中不应采样环境贴图");

    // 室内无露天、无开阔体素命中：跳过环境贴图与云步进。
    let miss_buf = solid_buffer(64, 64, |_, _| {
        px(
            90.0,
            [0.0, 0.0, 0.0, 0.0],
            0.1,
            [0.5; 3],
            [0.2, 0.0, 0.0, 0.0],
            false,
        )
    });
    cfg.trace_found = 1.0;
    cfg.trace_open = 0.0;
    let (old_i, new_i) = assert_same(
        "indoor_miss",
        &miss_buf,
        &cfg,
        &RayIn {
            sky: 0.0,
            ..base_ray()
        },
    );
    assert_eq!(new_i.counts.mirror_map, 0);
    assert_eq!(new_i.counts.cloud_steps, 0);
    assert_eq!(old_i.counts.mirror_map, 1);
    assert_eq!(old_i.counts.cloud_steps, 10);

    // 室外但体素追踪完全命中（known == 1.0, open == 0.0）：也跳过 far。
    let (_, new_occ) = assert_same("outdoor_occluded", &miss_buf, &cfg, &base_ray());
    assert_eq!(new_occ.counts.mirror_map, 0);
    assert_eq!(new_occ.counts.cloud_steps, 0);

    // 室内但体素追踪看到门外天空（open > 0.0）：必须保留环境贴图与云步进。
    cfg.trace_found = 0.5;
    cfg.trace_open = 0.5;
    let (_, new_open) = assert_same(
        "indoor_open_door",
        &miss_buf,
        &cfg,
        &RayIn {
            sky: 0.0,
            ..base_ray()
        },
    );
    assert_eq!(new_open.counts.mirror_map, 1);
    assert_eq!(new_open.counts.cloud_steps, 10);
}
