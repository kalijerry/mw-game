//! 潮汐港六步演练。场景只提供外部输入，逐口结果、到靶和账目由训练局计算。

use crate::{
    Aim, Device, Gate, Impact, Ledger, Outcome, Policy, Reject, Role, Select, Side, Supply,
    Training, COOLDOWN_TICKS, FLIGHT_TICKS, SIGHT_TICKS,
};
use mw_coord::Coord;

const BUOY: [Coord; 3] = [12, 1, -16];
const WALL: [Coord; 3] = [3, 1, -4];

/// 货列过境时，断线与发射提交的先后。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Disconnect {
    /// 先离席，延迟请求在撤权后才到。
    Before,
    /// 先提交，离席后再收到重复请求。
    After,
}

/// 一次练习可改变的输入。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Route {
    /// 左口有墙时，右口能否先打。
    pub wall: Policy,
    /// 断开发生在哪一侧。
    pub disconnect: Disconnect,
    /// 断电时是否使用本地席手摇射击。
    pub manual: bool,
}

impl Default for Route {
    fn default() -> Self {
        Self {
            wall: Policy::Ready,
            disconnect: Disconnect::After,
            manual: true,
        }
    }
}

/// 一步的权威回放记录。仅用于演练复核，不是观察员的可见信息。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Step {
    /// 当前指令的游戏时刻。
    pub at: u64,
    /// 炮手确认的结果；没有确认则为空。
    pub confirmation: Option<Result<[Outcome; 2], Reject>>,
    /// 额外的越权、重复或迟到请求结果。
    pub probe: Option<Result<[Outcome; 2], Reject>>,
    /// 本步推进游戏时间后到达的弹。
    pub impacts: Vec<Impact>,
    /// 本步结尾的账目。
    pub ledger: Ledger,
}

type Response = Result<[Outcome; 2], Reject>;

fn finish(
    training: &mut Training,
    confirmation: Option<Response>,
    probe: Option<Response>,
) -> Result<Step, Reject> {
    let at = training.now();
    let impacts = training.advance_to(at + FLIGHT_TICKS.max(COOLDOWN_TICKS))?;
    Ok(Step {
        at,
        confirmation,
        probe,
        impacts,
        ledger: training.ledger(),
    })
}

/// 从相同的八发库存开始，按选定分支重放。用游戏时刻而非画面帧数推进。
pub fn replay(route: Route) -> Result<[Step; 6], Reject> {
    let mut t = Training::new(Device::Twin, 3, 2);
    let observer = t.take_seat(Role::Observer);
    let gunner = t.take_seat(Role::Gunner);
    t.set_target(Some(BUOY));
    t.observe(Some(BUOY));
    t.aim_at(Some(BUOY));
    let denied = t.fire(observer, 1, Aim::Direct, Select::Both, Policy::Ready);
    let shot = t.fire(gunner, 1, Aim::Direct, Select::Right, Policy::Ready);
    let clear = finish(&mut t, Some(shot), Some(denied))?;

    t.load(gunner, 2, Side::Right, Supply::Rack)?;
    t.observe(Some(BUOY));
    let mark = t.designate(observer)?;
    t.set_gate(Side::Left, Gate::Blocked(WALL));
    let shot = t.fire(gunner, 3, Aim::Marked(mark), Select::Both, route.wall);
    // 船在弹抵达前离开原位。出膛与翻牌是两件事。
    t.set_target(None);
    let wall = finish(&mut t, Some(shot), None)?;

    t.set_gate(Side::Left, Gate::Open);
    t.observe(None);
    t.aim_at(None);
    t.advance_to(t.now() + SIGHT_TICKS + 1)?;
    let stale = t.fire(gunner, 4, Aim::Marked(mark), Select::Both, Policy::Ready);
    let island = finish(&mut t, Some(stale), None)?;

    if !t.loaded(Side::Right) {
        t.load(gunner, 5, Side::Right, Supply::Rack)?;
    }
    t.observe(Some(BUOY));
    t.set_target(Some(BUOY));
    let aim = Aim::Marked(t.designate(observer)?);
    t.set_gate(Side::Left, Gate::Forbidden);
    let fire = |t: &mut Training| t.fire(gunner, 6, aim, Select::Both, Policy::Ready);
    let committed = (route.disconnect == Disconnect::After).then(|| fire(&mut t));
    t.leave(gunner);
    let delayed = fire(&mut t);
    let rail = finish(&mut t, committed, Some(delayed))?;

    t.set_gate(Side::Left, Gate::Open);
    let local = t.take_seat(Role::Gunner);
    t.aim_at(Some(BUOY));
    let hand = route
        .manual
        .then(|| t.fire(local, 1, Aim::Direct, Select::Left, Policy::Ready));
    // 若上一发没有提交，右膛仍满，保留箱存。
    if !t.loaded(Side::Right) {
        t.load(local, 2, Side::Right, Supply::Box)?;
    }
    let outage = finish(&mut t, hand, None)?;

    t.leave(local);
    t.take_seat(Role::Gunner);
    t.observe(Some(BUOY));
    t.designate(observer)?;
    let reconnect = finish(&mut t, None, None)?;
    Ok([clear, wall, island, rail, outage, reconnect])
}
