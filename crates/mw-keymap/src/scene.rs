//! 动作的适用场景和落层关系。
//!
//! 当前场景没认下的键按 [`Scene::layers`] 往下找；打字时不查键位表，所以没有“打字”场景。

/// 动作在什么时候生效。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scene {
    /// 任何时候。
    Global,
    /// 在世界里步行，没开窗口。
    Play,
    /// 人在飞行或失重漂浮。
    Flight,
    /// 坐在载具或坐骑上。
    Vehicle(Ride),
    /// 坐进指挥台俯视施工。
    Console,
    /// 按着 F3 敲调试组合键。
    Debug,
    /// 全屏地图开着。
    Map,
    /// 开着背包、机器等窗口。
    Window,
    /// 手里拿着某个工具；字符串是工具的 `命名空间:名称`。
    Tool(String),
}

/// 驾驶场景按载具活动的地方分。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ride {
    /// 车、矿车、坐骑。
    Ground,
    /// 船。
    Water,
    /// 升降机、飞机。
    Air,
}

impl Scene {
    /// 两层里的动作绑同一个键时是否互相打架。全局层与调试层以外的所有层重叠
    /// （F3 组合本来就盖住全局键），其余只与自己重叠：上层盖住下层是设计内的覆盖，不算冲突。
    pub fn clashes(&self, other: &Scene) -> bool {
        let global = |a: &Scene, b: &Scene| *a == Scene::Global && *b != Scene::Debug;
        self == other || global(self, other) || global(other, self)
    }

    /// 处在本场景时查键的顺序，靠前的先认。`flying` 只影响手持工具落到步行还是飞行。
    pub fn layers(&self, flying: bool) -> Vec<Scene> {
        let below: &[Scene] = match self {
            Scene::Flight => &[Scene::Play],
            Scene::Debug if flying => &[Scene::Flight, Scene::Play],
            Scene::Debug => &[Scene::Play],
            Scene::Tool(_) if flying => &[Scene::Flight, Scene::Play],
            Scene::Tool(_) => &[Scene::Play],
            _ => &[],
        };
        let mut out = vec![self.clone()];
        out.extend_from_slice(below);
        if *self != Scene::Global {
            out.push(Scene::Global);
        }
        out
    }
}
