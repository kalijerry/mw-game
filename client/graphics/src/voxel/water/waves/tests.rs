use super::*;

#[test]
fn every_wave_tiles_and_the_total_steepness_is_as_asked() {
    for (layer, &want) in STEEPNESS.iter().enumerate() {
        let waves = spectrum(layer);
        assert_eq!(waves.len(), PER_LAYER);
        assert!(waves
            .iter()
            .all(|w| w.cycles.iter().all(|c| c.fract() == 0.) && w.cycles != [0.; 2]));
        let sum: f32 = waves.iter().map(|w| w.steep * w.steep / 2.).sum();
        assert!((sum - want).abs() < want * 1e-3);
    }
}

#[test]
fn coarser_levels_lose_more_until_nothing_is_left() {
    let t = table(&(0..LAYERS).map(spectrum).collect::<Vec<_>>());
    for (layer, want) in STEEPNESS.iter().enumerate() {
        let lost: Vec<f32> = t.lost.iter().map(|m| m[layer]).collect();
        assert!(lost.windows(2).all(|w| w[1] >= w[0]), "{lost:?}");
        assert!(lost[0] < want * 0.1, "最细一级几乎不丢");
        // 单个方向上是总方差的一半。
        assert!((lost[MIPS as usize - 1] - want / 2.).abs() < want * 1e-3);
    }
}
