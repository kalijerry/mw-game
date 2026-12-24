//! 三个驾驶场景（地面、水上、空中）的可改键动作：默认键、名称和按场景认键。
//!
//! 车、矿车、坐骑用地面场景；小船、方块船用水上场景；升降机、飞机用空中场景。

use super::{Action, KeyBinds};
use mw_keymap::{ActionDef, Keymap, Ride, Scene};

/// 驾驶动作在载具操控里的作用，跨三个场景对齐仪表盘和输入映射。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VehicleRole {
    /// 前进 / 油门加速。
    Forward,
    /// 后退 / 油门减速。
    Back,
    /// 左转。
    Left,
    /// 右转。
    Right,
    /// 刹车 / 跳跃 / 上升 / 抬头。
    Up,
    /// 下降 / 压头（仅空中场景）。
    Down,
    /// 下车 / 下船 / 下机。
    Leave,
}

/// 载具与坐骑里可以改键的动作。声明顺序与 [`VEHICLE_ACTIONS`] 一致。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VehicleAction {
    /// 地面：前进。
    GroundForward,
    /// 地面：后退。
    GroundBack,
    /// 地面：左转。
    GroundLeft,
    /// 地面：右转。
    GroundRight,
    /// 地面：刹车 / 坐骑跳跃。
    GroundBrake,
    /// 地面：下车。
    GroundLeave,
    /// 水上：前进。
    WaterForward,
    /// 水上：后退。
    WaterBack,
    /// 水上：左转。
    WaterLeft,
    /// 水上：右转。
    WaterRight,
    /// 水上：刹车。
    WaterBrake,
    /// 水上：下船。
    WaterLeave,
    /// 空中：油门加速。
    AirForward,
    /// 空中：油门减速。
    AirBack,
    /// 空中：左转。
    AirLeft,
    /// 空中：右转。
    AirRight,
    /// 空中：上升 / 抬头。
    AirUp,
    /// 空中：下降 / 压头。
    AirDown,
    /// 空中：下机。
    AirLeave,
}

/// 动作、界面名称的 i18n 键、默认键、所属驾驶场景与操控作用。
pub const VEHICLE_ACTIONS: [(VehicleAction, &str, &str, Ride, VehicleRole); 19] = {
    use Ride as R;
    use VehicleAction as A;
    use VehicleRole as Role;
    [
        (
            A::GroundForward,
            "key.action.ground_forward",
            "KeyW",
            R::Ground,
            Role::Forward,
        ),
        (
            A::GroundBack,
            "key.action.ground_back",
            "KeyS",
            R::Ground,
            Role::Back,
        ),
        (
            A::GroundLeft,
            "key.action.ground_left",
            "KeyA",
            R::Ground,
            Role::Left,
        ),
        (
            A::GroundRight,
            "key.action.ground_right",
            "KeyD",
            R::Ground,
            Role::Right,
        ),
        (
            A::GroundBrake,
            "key.action.ground_brake",
            "Space",
            R::Ground,
            Role::Up,
        ),
        (
            A::GroundLeave,
            "key.action.ground_leave",
            "ShiftLeft",
            R::Ground,
            Role::Leave,
        ),
        (
            A::WaterForward,
            "key.action.water_forward",
            "KeyW",
            R::Water,
            Role::Forward,
        ),
        (
            A::WaterBack,
            "key.action.water_back",
            "KeyS",
            R::Water,
            Role::Back,
        ),
        (
            A::WaterLeft,
            "key.action.water_left",
            "KeyA",
            R::Water,
            Role::Left,
        ),
        (
            A::WaterRight,
            "key.action.water_right",
            "KeyD",
            R::Water,
            Role::Right,
        ),
        (
            A::WaterBrake,
            "key.action.water_brake",
            "Space",
            R::Water,
            Role::Up,
        ),
        (
            A::WaterLeave,
            "key.action.water_leave",
            "ShiftLeft",
            R::Water,
            Role::Leave,
        ),
        (
            A::AirForward,
            "key.action.air_forward",
            "KeyW",
            R::Air,
            Role::Forward,
        ),
        (
            A::AirBack,
            "key.action.air_back",
            "KeyS",
            R::Air,
            Role::Back,
        ),
        (
            A::AirLeft,
            "key.action.air_left",
            "KeyA",
            R::Air,
            Role::Left,
        ),
        (
            A::AirRight,
            "key.action.air_right",
            "KeyD",
            R::Air,
            Role::Right,
        ),
        (A::AirUp, "key.action.air_up", "Space", R::Air, Role::Up),
        (
            A::AirDown,
            "key.action.air_down",
            "ControlLeft",
            R::Air,
            Role::Down,
        ),
        (
            A::AirLeave,
            "key.action.air_leave",
            "ShiftLeft",
            R::Air,
            Role::Leave,
        ),
    ]
};

impl VehicleAction {
    /// 登记表里的 id。
    pub fn id(self) -> String {
        let name = VEHICLE_ACTIONS[self as usize].1;
        format!("mw:{}", name.trim_start_matches("key.action."))
    }

    /// 由 id 找回驾驶动作。
    pub fn from_id(id: &str) -> Option<Self> {
        VEHICLE_ACTIONS.iter().map(|a| a.0).find(|a| a.id() == id)
    }

    /// 动作所属驾驶场景。
    pub fn ride(self) -> Ride {
        VEHICLE_ACTIONS[self as usize].3
    }

    /// 动作对应的完整场景。
    pub fn scene(self) -> Scene {
        Scene::Vehicle(self.ride())
    }

    /// 动作在操控里的作用。
    pub fn role(self) -> VehicleRole {
        VEHICLE_ACTIONS[self as usize].4
    }

    /// 动作对应的默认键名。
    pub fn default_key(self) -> &'static str {
        VEHICLE_ACTIONS[self as usize].2
    }

    /// 按驾驶场景与作用反查动作。
    pub fn for_ride(ride: Ride, role: VehicleRole) -> Option<Self> {
        VEHICLE_ACTIONS
            .iter()
            .find(|row| row.3 == ride && row.4 == role)
            .map(|row| row.0)
    }

    /// 手柄提示回退用的步行对应动作。
    pub fn fallback_action(self) -> Action {
        match self.role() {
            VehicleRole::Forward => Action::Forward,
            VehicleRole::Back => Action::Back,
            VehicleRole::Left => Action::Left,
            VehicleRole::Right => Action::Right,
            VehicleRole::Up => Action::Jump,
            VehicleRole::Down => Action::Sprint,
            VehicleRole::Leave => Action::Sneak,
        }
    }
}

impl KeyBinds {
    /// 驾驶动作当前的键名；解绑了返回空串。
    pub fn vehicle_key(&self, a: VehicleAction) -> &str {
        self.map.binding(&a.id())
    }

    /// 按场景和作用取当前键名；该场景没有这个动作或已解绑返回空串。
    pub fn vehicle_role_key(&self, ride: Ride, role: VehicleRole) -> &str {
        VehicleAction::for_ride(ride, role).map_or("", |a| self.vehicle_key(a))
    }

    /// 在指定驾驶场景下按组合键查找驾驶动作。
    pub fn vehicle_at(&self, chord: &str, ride: Ride) -> Option<VehicleAction> {
        let def = self.map.resolve(chord, &Scene::Vehicle(ride), false)?;
        VehicleAction::from_id(&def.id)
    }
}

/// 将全部驾驶场景动作登记进 [`Keymap`]。
pub(super) fn register(map: &mut Keymap) {
    for (action, name, key, ride, _) in VEHICLE_ACTIONS {
        let def = ActionDef {
            id: action.id(),
            name: name.to_string(),
            scene: Scene::Vehicle(ride),
            suggested: key.to_string(),
        };
        // 自带动作的 id 由本表生成，不会重复。
        let _ = map.add_builtin(def);
    }
}
