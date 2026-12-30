//! 上传时辨认沿贴图行拉丝的整块金属。只看光滑度的细纹，不把凹槽、铆钉当成拉丝。
use super::Surface;

pub(super) fn mark(detail: &mut [Vec<u8>], layer: &(Surface, Vec<u8>), side: usize) {
    let (surface, cover) = layer;
    let level = detail[0][2];
    if level > 6 || side < 16 || surface.map.is_empty() {
        return;
    }
    // 不透明、不渗水、没有介质的纯金属。普通贴图通常第一点就能排除。
    let metal = |p: &[u8]| p[1] == 255 && p[0] >= 160 && p[2] == 0;
    if !metal(&surface.map[..4]) || !streaks(&surface.map, side) {
        return;
    }
    if !surface.map.chunks_exact(4).all(metal) || !cover.iter().all(|&a| a == 255) {
        return;
    }
    // 低四位 7 空闲（玻璃是 15）。高四位原本全零，改存原级别，见 relief.wgsl。
    // 所有级别写同一值，跨级过滤不会造出透光或渗水位。
    for mip in detail {
        for flags in mip.iter_mut().skip(2).step_by(4) {
            *flags = level << 4 | 7;
        }
    }
}

fn streaks(map: &[u8], side: usize) -> bool {
    // 固定每格 16×16，放大的像素画和原图看同一组点。
    let read = |x: usize, y: usize| {
        let k = ((y * side / 16) * side + x * side / 16) * 4;
        (map[k], map[k + 3])
    };
    let mut along = 0;
    let mut across = 0;
    for y in 1..15 {
        for x in 1..15 {
            let (s, h) = read(x, y);
            if h != 255 {
                continue;
            }
            // 要有反复明暗交替，单道边线、缓坡和无方向的噪点都不算。
            let peak =
                |(a, ha), (b, hb)| ha == h && hb == h && ((s > a && s > b) || (s < a && s < b));
            along += usize::from(peak(read(x - 1, y), read(x + 1, y)));
            across += usize::from(peak(read(x, y - 1), read(x, y + 1)));
        }
    }
    across >= 64 && across > 4 * along
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flags(level: u8, paint: impl Fn(usize, usize) -> [u8; 4]) -> Vec<Vec<u8>> {
        let mut surface = Surface::default();
        for y in 0..16 {
            for x in 0..16 {
                surface.map.extend(paint(x, y));
            }
        }
        let mut detail = vec![
            [128, 127, level, 230].repeat(256),
            vec![127, 128, level, 220],
        ];
        mark(&mut detail, &(surface, vec![255; 256]), 16);
        detail
    }

    #[test]
    fn only_repeated_horizontal_polish_marks_opaque_metal() {
        let stripe = |y| [192 + (y % 2) as u8 * 8, 255, 0, 255];
        for level in 0..=6 {
            let marked = flags(level, |_, y| stripe(y));
            let packed = level << 4 | 7;
            assert_eq!(marked[0], [128, 127, packed, 230].repeat(256));
            assert_eq!(marked[1], [127, 128, packed, 220]);
        }
        for level in [8, 15, 16, 240] {
            assert_eq!(flags(level, |_, y| stripe(y))[0][2], level);
        }
        assert_eq!(flags(0, |_, _| stripe(0))[0][2], 0);
        assert_eq!(flags(0, |x, _| stripe(x))[0][2], 0);
        assert_eq!(flags(0, |x, y| stripe(x + y))[0][2], 0);
        let mixed = flags(0, |x, y| if x == 15 { [192, 0, 0, 255] } else { stripe(y) });
        assert_eq!(mixed[0][2], 0);
    }
}
