//! Pixel operations for building tile layers: all CPU, RGBA8, no GPU.

#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub px: Vec<u8>,
}

impl Image {
    pub fn new(width: u32, height: u32, px: Vec<u8>) -> Option<Self> {
        (width > 0 && height > 0 && px.len() == (width * height * 4) as usize).then_some(Self {
            width,
            height,
            px,
        })
    }

    fn at(&self, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * self.width + x) * 4) as usize;
        [self.px[i], self.px[i + 1], self.px[i + 2], self.px[i + 3]]
    }

    /// Top square of a tall strip. Animation strips keep their first frame.
    pub fn first_frame(&self) -> Image {
        let side = self.width.min(self.height);
        Image {
            width: self.width,
            height: side,
            px: self.px[..(self.width * side * 4) as usize].to_vec(),
        }
    }

    /// Nearest-neighbour resample to a square of `size`, which keeps pixels crisp.
    pub fn resized(&self, size: u32) -> Image {
        if size == self.width && size == self.height {
            return self.clone();
        }
        if size < self.width && self.width.is_multiple_of(size) && self.height == self.width {
            return self.shrunk(self.width / size);
        }
        let mut px = Vec::with_capacity((size * size * 4) as usize);
        for y in 0..size {
            for x in 0..size {
                px.extend(self.at(x * self.width / size, y * self.height / size));
            }
        }
        Image {
            width: size,
            height: size,
            px,
        }
    }

    /// Averages `by`×`by` texels. Clear texels give no color. A cut-out keeps partly covered
    /// texels, so thin tips stay joined when a shader blends neighbours; 45 % covered lands on
    /// the usual one-half cut.
    fn shrunk(&self, by: u32) -> Image {
        let cutout = self.px.chunks(4).all(|p| p[3] == 0 || p[3] == 255);
        let size = self.width / by;
        let mut px = Vec::with_capacity((size * size * 4) as usize);
        for y in 0..size {
            for x in 0..size {
                let (mut sum, mut plain, mut alpha) = ([0u32; 3], [0u32; 3], 0u32);
                for dy in 0..by {
                    for dx in 0..by {
                        let p = self.at(x * by + dx, y * by + dy);
                        for c in 0..3 {
                            sum[c] += u32::from(p[c]) * u32::from(p[3]);
                            plain[c] += u32::from(p[c]);
                        }
                        alpha += u32::from(p[3]);
                    }
                }
                let count = by * by;
                for c in 0..3 {
                    let value = match alpha {
                        0 => plain[c] / count,
                        _ => (sum[c] + alpha / 2) / alpha,
                    };
                    px.push(value as u8);
                }
                let mean = (alpha / count) as u8;
                px.push(match cutout {
                    true if mean > 0 => mean.saturating_add(13),
                    true => 0,
                    false => mean,
                });
            }
        }
        Image {
            width: size,
            height: size,
            px,
        }
    }

    /// Multiplies colour channels by `rgb / 255`.
    pub fn tinted(mut self, rgb: [u8; 3]) -> Image {
        for p in self.px.chunks_mut(4) {
            for c in 0..3 {
                p[c] = (p[c] as u32 * rgb[c] as u32 / 255) as u8;
            }
        }
        self
    }

    /// Draws `top` over `self` with straight alpha. Both must be the same size.
    pub fn overlaid(mut self, top: &Image) -> Image {
        assert_eq!((self.width, self.height), (top.width, top.height));
        for (b, t) in self.px.chunks_mut(4).zip(top.px.chunks(4)) {
            let a = t[3] as u32;
            for c in 0..3 {
                b[c] = ((t[c] as u32 * a + b[c] as u32 * (255 - a)) / 255) as u8;
            }
            b[3] = (a + b[3] as u32 * (255 - a) / 255) as u8;
        }
        self
    }

    /// Colour at climate coordinates in 0..=1: x runs cold to hot, y dry to wet.
    pub fn sample_climate(&self, temperature: f32, humidity: f32) -> [u8; 3] {
        let x = (temperature.clamp(0., 1.) * (self.width - 1) as f32).round() as u32;
        let y = (humidity.clamp(0., 1.) * (self.height - 1) as f32).round() as u32;
        let p = self.at(x, y);
        [p[0], p[1], p[2]]
    }
}

/// High-contrast magenta and black checker that marks a missing texture.
pub fn missing(size: u32) -> Image {
    let cell = (size / 2).max(1);
    let px = (0..size * size)
        .flat_map(|i| {
            let (x, y) = (i % size, i / size);
            if (x / cell + y / cell).is_multiple_of(2) {
                [255, 0, 255, 255]
            } else {
                [0, 0, 0, 255]
            }
        })
        .collect();
    Image {
        width: size,
        height: size,
        px,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(size: u32, c: [u8; 4]) -> Image {
        Image::new(size, size, c.repeat((size * size) as usize)).unwrap()
    }

    #[test]
    fn constructor_checks_buffer_length() {
        assert!(Image::new(2, 2, vec![0; 15]).is_none());
        assert!(Image::new(0, 2, vec![]).is_none());
    }

    #[test]
    fn strips_keep_first_frame_and_resize_is_nearest() {
        let mut px = solid(2, [10, 0, 0, 255]).px;
        px.extend(solid(2, [200, 0, 0, 255]).px);
        let strip = Image::new(2, 4, px).unwrap();
        let first = strip.first_frame();
        assert_eq!((first.width, first.height, first.px[0]), (2, 2, 10));
        let big = first.resized(4);
        assert_eq!((big.width, big.px.len()), (4, 64));
        assert!(big.px.chunks(4).all(|p| p == [10, 0, 0, 255]));
    }

    #[test]
    fn tint_overlay_and_climate() {
        let t = solid(2, [200, 100, 50, 255]).tinted([128, 255, 0]);
        assert_eq!(&t.px[..4], &[100, 100, 0, 255]);
        let top = Image::new(
            2,
            2,
            [[255, 255, 255, 255], [0; 4], [0; 4], [0; 4]].concat(),
        )
        .unwrap();
        let o = solid(2, [0, 0, 0, 255]).overlaid(&top);
        assert_eq!(
            (&o.px[..4], &o.px[4..8]),
            (&[255, 255, 255, 255][..], &[0, 0, 0, 255][..])
        );
        let map = Image::new(2, 1, [[0, 0, 255, 255], [255, 0, 0, 255]].concat()).unwrap();
        assert_eq!(map.sample_climate(0., 0.5), [0, 0, 255]);
        assert_eq!(map.sample_climate(1., 0.5), [255, 0, 0]);
    }

    #[test]
    fn missing_is_a_checker() {
        let m = missing(4);
        assert_eq!(&m.px[..4], &[255, 0, 255, 255]);
        assert_eq!(&m.px[(2 * 4)..(2 * 4 + 4)], &[0, 0, 0, 255]);
    }

    #[test]
    fn shrinking_a_cut_out_keeps_thin_tips_and_the_same_cut() {
        // 每四格盖住一、二格：半遮的留着，过不过一半的界线和 45% 对上。
        let clear = [9, 9, 9, 0];
        let solid = [200, 0, 0, 255];
        let rows = [[solid, clear, solid, solid], [clear, clear, clear, clear]];
        let px = rows.iter().chain(&rows).flatten().flatten().copied();
        let big = Image {
            width: 4,
            height: 4,
            px: px.collect(),
        };
        let small = big.resized(2);
        assert_eq!(small.at(0, 0), [200, 0, 0, 63 + 13]);
        assert!(small.at(1, 0)[3] >= 128);
    }
}
