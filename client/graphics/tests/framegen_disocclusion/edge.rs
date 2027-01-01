//! 新露出的屏幕边缘不应把同一行或列铺满整条空白。用渐变识别取色位置。
use super::{generate, Device, Extrapolator, Queue, SIZE};

fn ramp(x: u32, y: u32) -> [u8; 4] {
    [(4 * x) as u8, (32 * y) as u8, 0, 255]
}

pub(super) fn pan(device: &Device, queue: &Queue, generator: &mut Extrapolator) {
    let mut worst = [0; 2];
    let mut valid = 0;
    let mut exposed = 0;
    // 每帧横移 32 像素、纵移 8 像素，运动纹理记的是回到上一帧的偏移。
    for (mx, my) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, -1), (-1, 1)] {
        for phase in 1..=3 {
            let motion = |d, bits| match d {
                0 => 0,
                1 => bits | 0x8000,
                _ => bits,
            };
            let data = generate(device, queue, generator, phase as f32 / 4., |x, y| {
                (ramp(x, y), 65535, [motion(mx, 0x3800), motion(my, 0x3c00)])
            });
            let w = SIZE.width as i32;
            let h = SIZE.height as i32;
            let dx = mx * phase * 8;
            let dy = my * phase * 2;
            let mut cols = [0; SIZE.width as usize];
            let edge_x = if mx > 0 { 0 } else { 252 };
            let edge_y = if my > 0 { 0 } else { 224 };
            for y in 0..h {
                let mut row = 0;
                for x in 0..w {
                    let i = ((y * w + x) * 4) as usize;
                    let pixel = &data[i..i + 4];
                    let (sx, sy) = (x - dx, y - dy);
                    if (0..w).contains(&sx) && (0..h).contains(&sy) {
                        assert_eq!(pixel, ramp(sx as u32, sy as u32));
                        valid += 1;
                    } else {
                        exposed += 1;
                        assert_eq!(pixel[3], 255);
                        if !(0..w).contains(&sx) && pixel[0] == edge_x {
                            row += 1;
                        }
                        if !(0..h).contains(&sy) && pixel[1] == edge_y {
                            cols[x as usize] += 1;
                        }
                    }
                }
                worst[0] = worst[0].max(row);
            }
            worst[1] = worst[1].max(cols.into_iter().max().unwrap());
        }
    }
    println!("边缘重复列/行 {worst:?}，可见 {valid}，新露出 {exposed}");
    assert!(worst[0] <= 1 && worst[1] <= 1);
}
