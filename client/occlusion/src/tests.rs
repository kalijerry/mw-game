//! 不需要显卡的部分。画面是否与不剔除时一致，用 `--gpu-bench` 逐像素核对。
use crate::buffers::layout;

#[test]
fn pyramid_starts_at_quarter_size_then_halves_without_overlap() {
    let levels = layout([1921, 1081]);
    assert_eq!(levels[0].size, [481, 271]);
    assert_eq!(levels[levels.len() - 1].size, [1, 1]);
    for pair in levels.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        assert_eq!(b.offset, a.offset + a.size[0] * a.size[1]);
        assert_eq!(b.source, a.offset);
        assert_eq!(b.source_size, a.size);
        assert_eq!(b.size, a.size.map(|v| v.div_ceil(2)));
    }
    assert_eq!(layout([1, 1]).len(), 1);
}

#[test]
fn mapped_texels_cover_inclusive_edges_and_match_the_first_suitable_level() {
    for screen in [
        [1, 1],
        [3, 5],
        [35, 73],
        [1921, 1081],
        [2560, 1440],
        [1, 65536],
    ] {
        let levels = layout(screen);
        for (axis, length) in screen.into_iter().enumerate() {
            for b in 0..length {
                for a in [0, b / 3, b.saturating_sub(7), b.saturating_sub(1), b] {
                    let mut shift = (b - a).max(1).ilog2().max(2);
                    shift += u32::from((b >> shift) - (a >> shift) > 1);
                    let expect = (2..).find(|&s| (b >> s) - (a >> s) <= 1).unwrap();
                    assert_eq!(shift, expect);
                    assert!((b >> shift) < levels[(shift - 2) as usize].size[axis]);
                }
            }
        }
    }
}

#[test]
fn grouped_tests_preserve_the_two_pass_union_across_workgroups() {
    const SEGMENT: usize = 8;
    const SAME_SLOT: Option<bool> = None;
    let group = crate::GROUP as usize;
    let mut slots = vec![0; group - 1];
    // 槽位 1 跨工作组，槽位 0 在尾组再出现，末尾还有未启用的线程。
    slots.extend([1, 1, 1, 2, 2, 0, 0, 3]);
    let previous = [true, false, true, false];
    let current = [false, true, true, false];
    let first: Vec<_> = slots.iter().map(|&slot| previous[slot]).collect();
    let expected: Vec<_> = slots
        .iter()
        .zip(&first)
        .map(|(&slot, &drawn)| current[slot] && !drawn)
        .collect();

    let mut checks = Vec::new();
    let mut second = Vec::new();
    let mut history = previous;
    for (slots, first) in slots.chunks(group).zip(first.chunks(group)) {
        let mut tested = vec![SAME_SLOT; slots.len()];
        for (lane, &slot) in slots.iter().enumerate() {
            if lane % SEGMENT == 0 || slots[lane - 1] != slot {
                tested[lane] = Some(current[slot]);
                history[slot] = current[slot];
                checks.push(slot);
            }
        }
        for (lane, &drawn) in first.iter().enumerate() {
            let now = tested[..=lane].iter().rev().find_map(|&seen| seen).unwrap();
            second.push(now && !drawn);
        }
    }
    assert_eq!(second, expected);
    assert_eq!(history, current);
    assert_eq!(checks, [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 2, 0, 3]);
}
