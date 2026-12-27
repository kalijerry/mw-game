//! 按行展开后等分像素，每段固定取一点，同尺寸各帧使用相同位置。

const MAX_SAMPLES: usize = 4096;

pub(super) fn indices(count: usize) -> impl ExactSizeIterator<Item = usize> {
    let n = count.min(MAX_SAMPLES);
    // 分开商和余数，避免直接计算 i * count 溢出。余数乘积最多为 4096²。
    let edge = move |i: usize| i * (count / MAX_SAMPLES) + i * (count % MAX_SAMPLES) / MAX_SAMPLES;
    (0..n).map(move |i| {
        if count <= MAX_SAMPLES || i == 0 {
            return i;
        }
        if i == n - 1 {
            return count - 1;
        }
        let start = edge(i);
        let width = edge(i + 1) - start;
        // 混合段号以打散周期纹样的相位。只依赖段号，不随时间抖动。
        let mut bits = (i as u32).wrapping_mul(0x9e37_79b9);
        bits ^= bits >> 16;
        start + bits as usize % width
    })
}

#[cfg(test)]
mod tests {
    use super::super::{sample_frame, AnomalyKind, PixelFrame, VisualDetector};
    use super::indices;

    #[test]
    fn samples_span_every_segment_with_a_fixed_budget() {
        for count in [0, 1, 4095, 4096, 4097, 8191, 8192, 921600, 2073600, 8294400] {
            let expected = count.min(4096);
            let points: Vec<_> = indices(count).collect();
            assert_eq!(points.len(), expected);
            assert!(indices(count).eq(points.iter().copied()));
            assert_eq!(points.last().copied(), count.checked_sub(1));
            assert!(points.windows(2).all(|pair| pair[0] < pair[1]));
            for (i, &point) in points.iter().enumerate() {
                let edge = |j: usize| (j as u64 * count as u64 / expected as u64) as usize;
                assert!((edge(i)..edge(i + 1)).contains(&point));
            }
            let rgba = vec![0; count * 4];
            assert_eq!(sample_frame(&rgba, count).0.len(), expected * 3);
        }
    }

    #[test]
    fn alternating_pixels_are_visible_and_stationary_samples_repeat() {
        let mut pixels = vec![0; 8192 * 4];
        let mut detector = VisualDetector::default();
        let mut inspect = |tick, rgba: &[u8]| {
            let frame = PixelFrame {
                sim_tick: tick,
                frame_index: tick,
                width: 128,
                height: 64,
                rgba,
            };
            detector.inspect(&frame, &mut || 1)
        };
        inspect(0, &pixels);
        let (_, events) = inspect(1, &pixels);
        assert_eq!(events[0].kind, AnomalyKind::BlackScreen);
        for pair in pixels.chunks_exact_mut(8) {
            pair[4..7].fill(255);
        }
        let (changed, _) = inspect(2, &pixels);
        assert!(changed.diff_from_prev > 100.0);
        assert!(changed.color_spread > 100.0);
        for tick in 3..=17 {
            let (still, events) = inspect(tick, &pixels);
            assert_eq!(still.diff_from_prev, 0.0);
            assert_eq!(still.digest, changed.digest);
            if tick == 17 {
                assert_eq!(events[0].kind, AnomalyKind::FrozenFrame);
            }
        }
    }

    #[test]
    fn truncated_and_full_frames_do_not_share_a_freeze_run() {
        let rgba = vec![0; 8192 * 4];
        let mut detector = VisualDetector::default();
        for tick in 0..36 {
            // 最后一像素只有一到三个字节时，也只能使用前 8191 个完整像素。
            let missing = [4, 0, 3, 0, 2, 0, 1, 0][tick as usize % 8];
            let frame = PixelFrame {
                sim_tick: tick,
                frame_index: tick,
                width: 128,
                height: 64,
                rgba: &rgba[..rgba.len() - missing],
            };
            let (metrics, events) = detector.inspect(&frame, &mut || 1);
            assert_eq!(metrics.diff_from_prev, 255.0);
            assert!(events.iter().all(|e| e.kind != AnomalyKind::FrozenFrame));
        }
    }
}
