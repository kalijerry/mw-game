//! 地形绘制清单的三维位图。每帧清空，按相机所在区块重新定位。
use mw_graphics::effect::FrameInputs;
use wgpu::*;

const SIDE: usize = 64;
const WORDS: usize = SIDE * SIDE;

pub(crate) struct Coverage {
    pub buffer: Buffer,
    pub origin: [f32; 4],
    bits: Box<[u32]>,
}

fn fill(bits: &mut [u32], low: [i64; 3], chunks: impl Iterator<Item = [i64; 3]>) {
    bits.fill(0);
    for key in chunks {
        let [x, y, z] = std::array::from_fn(|i| key[i].wrapping_sub(low[i]) as u64);
        if x < SIDE as u64 && z < SIDE as u64 && y < 32 {
            bits[x as usize + SIDE * z as usize] |= 1 << y;
        }
    }
}

impl Coverage {
    pub fn new(device: &Device) -> Self {
        Self {
            buffer: device.create_buffer(&BufferDescriptor {
                label: Some("terrain coverage"),
                size: (WORDS * 4) as u64,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            origin: [0.; 4],
            bits: vec![0; WORDS].into(),
        }
    }

    pub fn reset(&mut self, frame: &FrameInputs, chunks: &mut dyn Iterator<Item = [i64; 3]>) {
        let base = [frame.origin[0], 0, frame.origin[1]];
        let eye = frame.eye.to_array();
        let low = std::array::from_fn(|i| {
            base[i].saturating_add(eye[i].floor() as i64).div_euclid(16) - [32, 16, 32][i]
        });
        for i in 0..3 {
            self.origin[i] = (low[i].wrapping_mul(16).wrapping_sub(base[i])) as f32;
        }
        fill(&mut self.bits, low, chunks);
    }

    pub fn upload(&self, queue: &Queue) {
        queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&self.bits));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_submitted_layers_survive_a_frame() {
        let mut bits = [0; WORDS];
        let far = 1_i64 << 40;
        let low = [-far, -16, far];
        fill(
            &mut bits,
            low,
            [
                [-far, -16, far],
                [-far, 15, far],
                [-far + 2, 0, far],
                [-far, 16, far],
                [-far - 1, 0, far],
            ]
            .into_iter(),
        );
        assert_eq!(&bits[..3], &[0x80000001, 0, 1 << 16]);
        fill(&mut bits, [0; 3], [low].into_iter());
        assert!(bits.iter().all(|v| *v == 0));
    }
}
