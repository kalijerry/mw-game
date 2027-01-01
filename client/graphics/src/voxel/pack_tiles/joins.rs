//! 带边框的贴图按相邻方块开口：接缝处的边框擦掉，剩下的收细。
use crate::voxel::surface::Surface;
use mw_scene::voxel::finishes::JOINED_PREFIX;

/// `joined:<开口>:<方块>` 里的开口和方块名。开口的第 0 至 3 位是左、右、上、下边。
pub(super) fn parse(name: &str) -> Option<(u8, &str)> {
    let (open, block) = name.strip_prefix(JOINED_PREFIX)?.split_once(':')?;
    Some((open.parse().ok()?, block))
}

/// 颜色图和材质图一起改。
pub(super) fn open_frame(color: &mut Vec<u8>, surface: &mut Surface, size: u32, open: u8) {
    *color = reframed(color, size, open);
    if !surface.map.is_empty() {
        surface.map = reframed(&surface.map, size, open);
    }
    if !surface.normals.is_empty() {
        surface.normals = reframed(&surface.normals, size, open);
    }
}

/// 仅当内角存在介于边中点与不透明边框之间的斜边像素时才加深采样，避免 32/64 原生贴图切到斜向高光。
fn has_inner_bevel(px: &[u8], size: u32, frame: u32) -> bool {
    if size < 4 || frame * 2 >= size {
        return false;
    }
    let (hi, mid) = (size - 1 - frame, size / 2);
    let alpha = |x: u32, y: u32| px[((y * size + x) * 4 + 3) as usize];
    let step = |corner: u8, edge: u8| corner > edge && corner < 255;
    step(alpha(frame, frame), alpha(mid, frame))
        || step(alpha(hi, frame), alpha(mid, frame))
        || step(alpha(frame, hi), alpha(mid, hi))
        || step(alpha(hi, hi), alpha(mid, hi))
}

/// 最外圈一格的十六分之一是边框，画出来只留一半宽；让出来的像素取里面一圈的，有内角斜边时开口边再避开一圈。
fn reframed(px: &[u8], size: u32, open: u8) -> Vec<u8> {
    let (frame, line) = ((size / 16).max(1), (size / 32).max(1));
    let deep = if has_inner_bevel(px, size, frame) {
        (frame * 2).min((size / 4).max(frame))
    } else {
        frame
    };
    let last = size - 1;
    let opened = |bit: u8| open >> bit & 1 == 1;
    let shut = |bit: u8, away: u32| !opened(bit) && away < line;
    let lo_x = if opened(0) { deep } else { frame };
    let hi_x = last - if opened(1) { deep } else { frame };
    let lo_y = if opened(2) { deep } else { frame };
    let hi_y = last - if opened(3) { deep } else { frame };
    (0..size * size)
        .flat_map(|i| {
            let (x, y) = (i % size, i / size);
            let drawn = shut(0, x) || shut(1, last - x) || shut(2, y) || shut(3, last - y);
            let (x, y) = if drawn {
                (x, y)
            } else {
                (x.clamp(lo_x, hi_x), y.clamp(lo_y, hi_y))
            };
            let at = ((y * size + x) * 4) as usize;
            [px[at], px[at + 1], px[at + 2], px[at + 3]]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 边框是 200，里面是 10；看改过以后哪些像素还是边框。
    fn frame(open: u8) -> Vec<bool> {
        let ring = |v: u32| !(2..30).contains(&v);
        let px: Vec<u8> = (0..32 * 32)
            .flat_map(|i| {
                [if ring(i % 32) || ring(i / 32) {
                    200
                } else {
                    10
                }; 4]
            })
            .collect();
        let out = reframed(&px, 32, open);
        out.chunks(4).map(|p| p[0] == 200).collect()
    }

    #[test]
    fn a_shut_frame_is_one_pixel_wide_all_round() {
        let f = frame(0);
        assert_eq!(f.iter().filter(|&&on| on).count(), 4 * 31);
        assert!(f[0] && f[31] && f[32 * 31] && !f[33]);
    }

    #[test]
    fn open_edges_lose_their_frame_and_the_others_run_to_the_corner() {
        assert!(!frame(15).contains(&true));
        let left_open = frame(1);
        assert!(!left_open[32 * 10], "左边开口");
        assert!(left_open[0] && left_open[32 * 10 + 31] && left_open[10]);
    }

    #[test]
    fn names_carry_the_open_edges_and_the_block() {
        assert_eq!(parse("joined:5:base:glass"), Some((5, "base:glass")));
        assert_eq!(parse("cover:base:grass"), None);
    }

    #[test]
    fn vertical_open_seam_clears_inner_corner_bevel() {
        let mut px = vec![0u8; 32 * 32 * 4];
        for y in 0..32u32 {
            for x in 0..32u32 {
                let border = !(2..30).contains(&x) || !(2..30).contains(&y);
                let bevel = (x == 2 || x == 3 || x == 28 || x == 29)
                    && (y == 2 || y == 3 || y == 28 || y == 29);
                let a = if border {
                    255
                } else if bevel {
                    146
                } else {
                    88
                };
                let at = ((y * 32 + x) * 4) as usize;
                px[at..at + 4].copy_from_slice(&[42, 42, 56, a]);
            }
        }
        let out = reframed(&px, 32, 0b1100);
        for y in [0u32, 1, 30, 31] {
            let row = |x: u32| out[((y * 32 + x) * 4 + 3) as usize];
            assert_eq!(row(0), 255, "左侧竖框应保持连续");
            assert_eq!(row(31), 255, "右侧竖框应保持连续");
            for x in 1..31 {
                assert_eq!(row(x), 88, "上下开口处 ({x}, {y}) 不应残留内角斜边");
            }
        }
    }

    #[test]
    fn native_32px_open_seam_keeps_diagonal_glint_untouched() {
        let mut px = vec![0u8; 32 * 32 * 4];
        for y in 0..32u32 {
            for x in 0..32u32 {
                let border = !(2..30).contains(&x) || !(2..30).contains(&y);
                let glint = (x == 6 && y == 4) || (x == 7 && y == 5);
                let a = if border || glint { 255 } else { 88 };
                let at = ((y * 32 + x) * 4) as usize;
                px[at..at + 4].copy_from_slice(&[42, 42, 56, a]);
            }
        }
        let out = reframed(&px, 32, 0b1100);
        for y in [0u32, 1, 30, 31] {
            let row = |x: u32| out[((y * 32 + x) * 4 + 3) as usize];
            assert_eq!(row(0), 255);
            assert_eq!(row(31), 255);
            for x in 1..31 {
                assert_eq!(row(x), 88, "原生 32px 开口处 ({x}, {y}) 不应拉长斜向高光");
            }
        }
    }
}
