use super::*;

#[test]
fn a_moved_origin_keeps_the_last_camera_in_place() {
    let last = Camera {
        eye_proj: [0.; 16],
        eye: [6200., 70., -10., 0.],
        origin: [0, 4096],
    };
    assert_eq!(last.seen_from([0, 4096]).eye, last.eye);
    assert_eq!(last.seen_from([4096, 0]).eye, [2104., 70., 4086., 0.]);
}

#[test]
fn history_checks_world_displacement_before_using_periodic_keys() {
    let last = Camera {
        eye_proj: [0.; 16],
        eye: [4095., 64., 0., 0.],
        origin: [0, 0],
    };
    let mut now = Camera {
        eye: [0., 64., 0., 0.],
        origin: [4096, 0],
        ..last
    };
    assert_eq!(now.history(last).unwrap().eye[0], -1.);
    now.eye[0] = 1023.;
    assert!(now.history(last).is_none());
    now.eye[0] = -1.;
    now.eye[1] += 1024.;
    assert!(now.history(last).is_none());
}

#[test]
fn sky_reuse_requires_all_bands_to_match() {
    let mut last = None;
    let mut sky = [[0.; 4]; 9];
    assert!(refresh_sky(&mut last, &sky));
    assert!(!refresh_sky(&mut last, &sky));
    for band in 0..9 {
        for channel in 0..3 {
            sky[band][channel] = f32::EPSILON;
            assert!(refresh_sky(&mut last, &sky));
            assert!(!refresh_sky(&mut last, &sky));
        }
    }
    assert!(refresh_sky(&mut last, &[[0.; 4]; 9]));
}

#[test]
fn rays_stay_within_budget_at_any_size() {
    for size in [[640, 360], [1715, 965], [1920, 1080], [3840, 2160]] {
        let s = stride(size, MOST_RAYS);
        assert!(size[0].div_ceil(s) * size[1].div_ceil(s) <= MOST_RAYS);
    }
    assert_eq!(stride([640, 360], MOST_RAYS), 2);
    assert_eq!(stride([3840, 2160], MOST_RAYS), 12);
}

#[test]
fn samples_fit_the_packed_counters_at_the_lowest_budget() {
    for size in [[256, 160], [1920, 1080], [3840, 2160], [16384, 16384]] {
        for budget in [1024, MOST_RAYS / 12, MOST_RAYS] {
            for samples in 1..=8 {
                let step = stride(size, budget / samples);
                let points = size[0].div_ceil(step) * size[1].div_ceil(step);
                assert!(points * samples <= budget);
            }
        }
    }
}
