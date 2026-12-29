//! 带燃烧状态的容器（熔炉）的读写口。

use super::Chest;
use crate::{Burn, FurnaceKind};

impl Chest {
    /// 是否熔炉：有燃烧状态的容器。
    pub fn is_furnace(&self) -> bool {
        self.burn.is_some()
    }

    /// 熔炉的燃烧状态，箱子为 `None`。
    pub fn burn(&self) -> Option<&Burn> {
        self.burn.as_ref()
    }

    /// 熔炉类型（非熔炉恒为 [`FurnaceKind::Standard`]）。
    pub fn furnace_kind(&self) -> FurnaceKind {
        self.furnace_kind
    }

    /// 设置熔炉类型，供宿主按方块类型同步输入过滤与速率。
    pub fn set_furnace_kind(&mut self, kind: FurnaceKind) {
        self.furnace_kind = kind;
    }

    /// 以指定熔炉类型返回本容器。
    pub fn with_furnace_kind(mut self, kind: FurnaceKind) -> Self {
        self.furnace_kind = kind;
        self
    }
}
