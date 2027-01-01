//! 天文天空默认只随影视档开启，独立开关在渲染器按实际安装档位判定。
use crate::voxel::pack::Tier;

impl Tier {
    pub(crate) fn astronomy_default(self) -> bool {
        super::CINEMA_ONLY[crate::caps::tier_index(self)].on()
    }
}
