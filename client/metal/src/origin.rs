//! 64 位世界坐标（`Coord`）与相机相对渲染原点管理。
//!
//! 遵循 `docs/guides/world-coords.md` 约定：所有区块键与世界坐标统一使用 64 位
//! `Coord`，在 CPU 侧用双精度减去对齐到 [`ORIGIN_UNIT`] 的水平原点后才转成 `f32`
//! 送入 Metal 着色器，避免 `i32` 溢出与远距离精度丢失。

use glam::{DVec3, Vec3};

/// 世界格子与区块坐标类型（与 `mw_coord::Coord` / `mw_world::Coord` 及
/// `mw_scene::voxel::ChunkMesh::key` 一致，固定为 64 位有符号整数）。
pub type Coord = i64;

/// 渲染原点的对齐步长（格），为区块边长 [`CHUNK_EDGE`] 的整数倍。
pub const ORIGIN_UNIT: Coord = 4096;

/// 相机相对原点任一水平轴超过此距离（格）时才触发重定位，避免边界抖动。
pub const ORIGIN_KEEP: f64 = 6144.0;

/// 单个体素区块的边长（格），与 `mw_scene::voxel::CHUNK` 一致。
pub const CHUNK_EDGE: Coord = 16;

/// 水平对齐到 [`ORIGIN_UNIT`] 的当前渲染原点。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RenderOrigin {
    /// `(x, z)`，单位为 [`ORIGIN_UNIT`]。
    units: [Coord; 2],
}

impl RenderOrigin {
    /// 直接由单位坐标构造渲染原点。
    pub const fn from_units(units: [Coord; 2]) -> Self {
        Self { units }
    }

    /// 相机在世界坐标 `eye` 处时检查是否需要平移原点；无需平移时返回 `None`。
    pub fn follow(self, eye: DVec3) -> Option<Self> {
        let [ox, oz] = self.blocks();
        let near = |v: f64, at: Coord| (v - at as f64).abs() <= ORIGIN_KEEP;
        if near(eye.x, ox) && near(eye.z, oz) {
            return None;
        }
        let pick = |v: f64| (v / ORIGIN_UNIT as f64).round() as Coord;
        let units = [pick(eye.x), pick(eye.z)];
        (units != self.units).then_some(Self { units })
    }

    /// 返回以 [`ORIGIN_UNIT`] 为单位的 `(x, z)`。
    pub const fn units(self) -> [Coord; 2] {
        self.units
    }

    /// 返回以方块为单位的水平原点 `(x, z)`。
    pub const fn blocks(self) -> [Coord; 2] {
        [
            self.units[0].saturating_mul(ORIGIN_UNIT),
            self.units[1].saturating_mul(ORIGIN_UNIT),
        ]
    }

    /// 计算 `self` 相对 `old` 的位移（格）。旧原点下的局部位置减去该向量即得新原点局部位置。
    pub fn since(self, old: Self) -> DVec3 {
        let [nx, nz] = self.blocks();
        let [ox, oz] = old.blocks();
        let dx = i128::from(nx) - i128::from(ox);
        let dz = i128::from(nz) - i128::from(oz);
        DVec3::new(dx as f64, 0.0, dz as f64)
    }

    /// 把双精度世界坐标转换到当前原点局部空间，保持 `f64` 精度。
    pub fn local_dvec3(self, world: DVec3) -> DVec3 {
        let [ox, oz] = self.blocks();
        DVec3::new(world.x - ox as f64, world.y, world.z - oz as f64)
    }

    /// 把双精度世界坐标减原点后再转为 `f32`，避免远坐标精度塌缩。
    pub fn local_vec3(self, world: DVec3) -> Vec3 {
        self.local_dvec3(world).as_vec3()
    }

    /// 计算区块 `key` 原点相对于当前渲染原点的单精度偏移。
    /// 若差值超过可安全转换为 `f32` 的范围（远在视距外），返回 `None`。
    pub fn chunk_local_offset(self, key: [Coord; 3]) -> Option<[f32; 3]> {
        let [ox, oz] = self.blocks();
        let wx = i128::from(key[0]).checked_mul(i128::from(CHUNK_EDGE))?;
        let wy = i128::from(key[1]).checked_mul(i128::from(CHUNK_EDGE))?;
        let wz = i128::from(key[2]).checked_mul(i128::from(CHUNK_EDGE))?;
        let dx = wx - i128::from(ox);
        let dz = wz - i128::from(oz);
        const SAFE_RANGE: i128 = 1 << 23; // f32 整数精确范围（±8,388,608 格）。
        if dx.abs() > SAFE_RANGE || wy.abs() > SAFE_RANGE || dz.abs() > SAFE_RANGE {
            return None;
        }
        Some([dx as f32, wy as f32, dz as f32])
    }

    /// 计算区块中心（世界坐标）相对 `eye_world` 的双精度距离平方，用于半透明区块排序。
    pub fn chunk_distance_sq(self, key: [Coord; 3], eye_world: DVec3) -> f64 {
        let half = CHUNK_EDGE as f64 * 0.5;
        let wx = i128::from(key[0]) * i128::from(CHUNK_EDGE);
        let wy = i128::from(key[1]) * i128::from(CHUNK_EDGE);
        let wz = i128::from(key[2]) * i128::from(CHUNK_EDGE);
        let cx = wx as f64 + half;
        let cy = wy as f64 + half;
        let cz = wz as f64 + half;
        let dx = cx - eye_world.x;
        let dy = cy - eye_world.y;
        let dz = cz - eye_world.z;
        dx * dx + dy * dy + dz * dz
    }

    /// 将 `[f64; 3]` 立方体中心减原点后转为 `[f32; 3]`。
    pub fn cube_local_center(self, center: [f64; 3]) -> [f32; 3] {
        self.local_vec3(DVec3::from(center)).to_array()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origin_stays_zero_near_spawn_and_follows_with_hysteresis() {
        let zero = RenderOrigin::default();
        assert_eq!(zero.follow(DVec3::new(6000.0, 64.0, -6000.0)), None);
        let far = zero
            .follow(DVec3::new(500_000.0, 64.0, -500_000.0))
            .expect("should rebase past keep threshold");
        assert_eq!(far.blocks(), [499_712, -499_712]);
        assert_eq!(
            far.follow(DVec3::new(499_712.0 + 6000.0, 64.0, -499_712.0)),
            None
        );
    }

    #[test]
    fn handles_beyond_i32_and_hundred_billion_coords_precisely() {
        let targets = [
            (i32::MAX as Coord) + 4096,
            (i32::MIN as Coord) - 4096,
            99_900_000_000,
            -99_900_000_000,
        ];
        for target in targets {
            let eye = DVec3::new(target as f64 + 0.375, 72.5, -target as f64 - 0.625);
            let origin = RenderOrigin::default().follow(eye).expect("rebase");
            let [ox, oz] = origin.blocks();
            assert_eq!(ox % ORIGIN_UNIT, 0);
            assert_eq!(oz % ORIGIN_UNIT, 0);

            let local = origin.local_vec3(eye);
            assert_eq!(local.x, (target - ox) as f32 + 0.375);
            assert_eq!(local.z, (-target - oz) as f32 - 0.625);

            let chunk_key = [
                target.div_euclid(CHUNK_EDGE) + 2,
                4,
                (-target).div_euclid(CHUNK_EDGE) - 1,
            ];
            let off = origin
                .chunk_local_offset(chunk_key)
                .expect("nearby chunk offset must fit f32");
            let expected_x = (i128::from(chunk_key[0]) * 16 - i128::from(ox)) as f32;
            let expected_z = (i128::from(chunk_key[2]) * 16 - i128::from(oz)) as f32;
            assert_eq!(off, [expected_x, 64.0, expected_z]);

            // 远在原点外的区块返回 None，不发生溢出或 panic。
            assert!(origin.chunk_local_offset([0, 0, 0]).is_none());
        }
    }

    #[test]
    fn since_delta_preserves_continuity_across_rebase() {
        let a = RenderOrigin::from_units([10, -5]);
        let b = RenderOrigin::from_units([12, -4]);
        let world = DVec3::new(
            12.0 * ORIGIN_UNIT as f64 + 3.25,
            10.0,
            -4.0 * ORIGIN_UNIT as f64 - 1.5,
        );
        let moved = b.since(a);
        let shifted = a.local_dvec3(world) - moved;
        assert_eq!(shifted, b.local_dvec3(world));
    }

    #[test]
    fn chunk_distance_sq_sorts_far_chunks_without_overflow() {
        let base = 90_000_000_000_i64.div_euclid(CHUNK_EDGE);
        let eye = DVec3::new((base * CHUNK_EDGE) as f64 + 8.0, 8.0, 8.0);
        let origin = RenderOrigin::default().follow(eye).expect("rebase");
        let near = origin.chunk_distance_sq([base + 1, 0, 0], eye);
        let far = origin.chunk_distance_sq([base + 5, 0, 0], eye);
        assert!(near < far && near.is_finite() && far.is_finite());
    }
}
