//! 液压状态的无损存取边界。存档和联机的字节格式由各自宿主决定。

use super::{BallastControl, BallastStatus, Cell3, HydraulicMemory};
use crate::{CraftId, World, LONGEST, ROOMIEST};

fn nonnegative(x: f32) -> bool {
    x.is_finite() && x >= 0.0
}

impl HydraulicMemory {
    /// 从持久化字段还原状态。保留上一步的质量与读数，水密度变化时不能用体积反推质量。
    /// 舱口按局部格排序，装船时再由 [`crate::World::recall`] 识别实际舱室。
    ///
    /// # Errors
    ///
    /// 控制值、功率或水量非法，读数非有限，舱口重复或超出单船尺寸限制时返回错误。
    pub fn try_new(
        control: BallastControl,
        available: f32,
        status: BallastStatus,
        displacement: f32,
        mut open: Vec<Cell3>,
    ) -> Result<Self, String> {
        let valid = match control {
            BallastControl::Off | BallastControl::Pilot => true,
            BallastControl::Flow(v) => (-1.0..=1.0).contains(&v),
            BallastControl::Depth(v) => nonnegative(v),
        };
        if !valid {
            return Err("压载泵控制值非法".into());
        }
        if !nonnegative(status.capacity)
            || status.capacity.fract() != 0.0
            || status.capacity > ROOMIEST as f32
            || !nonnegative(status.volume)
            || status.volume > status.capacity
            || !nonnegative(status.mass)
            || (status.mass == 0.0) != (status.volume == 0.0)
            || !nonnegative(displacement)
        {
            return Err("压载舱容量、水量或排水量非法".into());
        }
        // 上一拍结算后供电可能已经改变，不能要求最近的实耗不大于当前供电。
        if !nonnegative(available)
            || !nonnegative(status.requested_power)
            || !nonnegative(status.used_power)
            || status.used_power > status.requested_power
        {
            return Err("压载泵功率非法".into());
        }
        // 高重心船在松杆时可锁定静水面以上的位置，两个深度读数均为有符号值。
        if !status.flow.is_finite()
            || status.depth.is_some_and(|v| !v.is_finite())
            || status.target_depth.is_some_and(|v| !v.is_finite())
        {
            return Err("压载泵流量或深度非法".into());
        }
        if open.len() > ROOMIEST as usize - status.capacity as usize {
            return Err("开启舱口数量超限".into());
        }
        open.sort_unstable();
        if open.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err("开启舱口格重复".into());
        }
        if let Some(&first) = open.first() {
            let (mut lo, mut hi) = (first, first);
            for cell in &open {
                for axis in 0..3 {
                    if cell[axis].unsigned_abs() > (4 * LONGEST) as u32 {
                        return Err("开启舱口格超出载具局部坐标范围".into());
                    }
                    lo[axis] = lo[axis].min(cell[axis]);
                    hi[axis] = hi[axis].max(cell[axis]);
                }
            }
            if (0..3).any(|i| hi[i] - lo[i] >= LONGEST) {
                return Err("开启舱口跨度超出载具尺寸".into());
            }
        }
        Ok(Self {
            control,
            available,
            status,
            displacement,
            open,
        })
    }

    /// 当前泵控制方式与输入。
    #[must_use]
    pub fn control(&self) -> BallastControl {
        self.control
    }

    /// 当前可用泵功率，持续到宿主重新分配。
    #[must_use]
    pub fn available(&self) -> f32 {
        self.available
    }

    /// 最近结算的压载水量、锁定深度、流量及功率。
    #[must_use]
    pub fn status(&self) -> BallastStatus {
        self.status
    }

    /// 上一拍实测排水体积，恢复定深控制时用于首拍配平。
    #[must_use]
    pub fn displacement(&self) -> f32 {
        self.displacement
    }

    /// 已开启的外舱口，按载具局部格升序排列。
    #[must_use]
    pub fn open_hatches(&self) -> &[Cell3] {
        &self.open
    }

    /// 冻结或保存时，这个局部格的外舱口是否开启。
    #[must_use]
    pub fn is_hatch_open(&self, cell: Cell3) -> bool {
        self.open.binary_search(&cell).is_ok()
    }
}

impl World {
    /// 查询载具局部格的外舱口开关，载具或舱口不存在时返回假。
    #[must_use]
    pub fn is_hatch_open(&self, id: CraftId, cell: Cell3) -> bool {
        self.crafts
            .get(&id)
            .is_some_and(|craft| craft.ballast.hatches.iter().any(|h| h.cell == cell))
    }
}
