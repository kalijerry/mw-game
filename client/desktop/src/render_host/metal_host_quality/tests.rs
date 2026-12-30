use super::*;

fn report(temporal: bool, spatial: bool, interp: bool) -> MetalReport {
    MetalReport {
        device_name: "Test Apple GPU".into(),
        metal_family: "Metal4".into(),
        apple_gpu_family: "Apple10".into(),
        has_unified_memory: true,
        recommended_max_working_set_bytes: 16 * 1024 * 1024 * 1024,
        supports_raytracing: true,
        supports_barycentric_coordinates: true,
        metalfx_temporal: temporal,
        metalfx_spatial: spatial,
        metalfx_frame_interpolation: interp,
        binary_archive_enabled: false,
        binary_archive_loaded: false,
        binary_archive_path: None,
    }
}

fn quality(temporal: bool, scale: f32) -> HostQuality {
    HostQuality {
        occlusion: false,
        scale,
        temporal,
        sharpness: 0.3,
        glow: false,
        depth_blur: false,
        improved_fog: false,
    }
}

#[test]
fn capabilities_reflect_metalfx_report() {
    let full = capabilities(&report(true, true, true));
    assert!(full.shader_tiers);
    assert!(full.upscale);
    assert!(full.framegen);
    assert!(!full.shadows);

    let none = capabilities(&report(false, false, false));
    assert!(none.shader_tiers);
    assert!(!none.upscale);
    assert!(!none.framegen);
}

#[test]
fn upscale_request_and_refusal_fallback_behave_consistently() {
    let r_all = report(true, true, true);
    let r_spatial = report(false, true, false);
    let r_none = report(false, false, false);

    assert_eq!(
        resolve_upscale_request(&quality(false, 0.67), &r_all),
        (1.0, UpscaleMode::Off, None)
    );
    for (report, expected) in [
        (&r_all, UpscaleMode::MetalFxTemporal),
        (&r_spatial, UpscaleMode::MetalFxSpatial),
    ] {
        let (scale, mode, refusal) = resolve_upscale_request(&quality(true, 0.67), report);
        assert_eq!((scale, mode), (0.67, expected));
        assert!(refusal.is_none());
        assert_eq!(
            effective_upscale_method(mode),
            Some(HostUpscaleMethod::General)
        );
    }
    let (scale, mode, refusal) = resolve_upscale_request(&quality(true, 0.67), &r_none);
    assert_eq!((scale, mode), (1.0, UpscaleMode::Off));
    assert!(refusal.is_some());
    assert_eq!(effective_upscale_method(mode), None);
}

#[test]
fn tier_and_generation_mappings_round_trip() {
    for (h, m) in [
        (HostShaderTier::Baseline, Tier::Baseline),
        (HostShaderTier::Low, Tier::Low),
        (HostShaderTier::Medium, Tier::Medium),
        (HostShaderTier::High, Tier::High),
        (HostShaderTier::Top, Tier::Top),
    ] {
        assert_eq!(map_tier_to_metal(h), m);
        assert_eq!(map_tier_from_metal(m), h);
    }
    assert_eq!(
        map_gen_mode_to_metal(HostGenerationMode::Paused),
        GenerationMode::Paused
    );
    assert_eq!(
        map_gen_state_from_metal(GenerationState::Full),
        HostGenerationState::Full
    );
    assert_eq!(
        map_presented_from_metal(PresentedCounts {
            real: 9,
            generated: 4
        }),
        HostPresented {
            real: 9,
            generated: 4
        }
    );
}
