//! 窗口里的格子操作翻成动作请求，动作再换成联机命令。单机、联机和对照测试共用这一份：
//! 宿主各自决定把动作提交给本地 `mw-actions` 还是编码成命令发给服务端。
//!
//! 界面照常在本地预测，同时记下每个操作（见 `mw_ui::slot_ops`）。这里只翻有对应动作的
//! 那部分：玩家主背包格的点选、双击凑堆、连续拖放、快速移动，以及箱子窗口里箱格的
//! 点选、按格放下与快速取出，以及箱子和熔炉窗口里把整格背包物品快速移进去。只要有一个操作
//! 没有对应动作，整批返回 `None`，单机宿主按原来的
//! 直接写路径处理，不会只执行一半。

pub mod chain;
pub mod fill;

use mw_play::{Action, ContainerOp, InvOp, RemoteCmd, FROM_CURSOR};
use mw_ui::slot_ops::{
    SlotOp, KIND_CLICK, KIND_CRAFT, KIND_DRAG, KIND_GRID_CLEAR, KIND_HANDS, KIND_LOCK,
    KIND_PALETTE, KIND_PLACE, KIND_QUICK, KIND_SORT, KIND_THROW,
};
use mw_ui::slots::{Region, FILTER_MODE, FILTER_STRIDE, FILTER_SWITCH};
use mw_world::Coord;

/// 记录来自哪种窗口。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    /// 背包窗口。
    Inventory,
    /// 箱子或熔炉窗口，参数是容器方块坐标。
    Container([Coord; 3]),
    /// 联机机器窗口：机器一侧的变化由窗口自己翻成工厂命令，背包一侧照常；
    /// 整格移进机器也由那边按差额处理，所以这里不翻。
    Machine,
    /// 熔炉窗口：整格移进去时由动作按各格的角色挑格。
    Furnace([Coord; 3]),
}

/// `Inv` 操作种类：点选、拖放、快速移动。
const INV_CLICK: u8 = 0;
const INV_DRAG: u8 = 1;
const INV_QUICK: u8 = 2;

/// 副手、收纳包、升级槽、背部槽的点选，`slot2` 选区：0 副手、1 收纳包、2 升级槽、3 背部槽、6 饰品槽、7 护甲槽；按键 2 是整堆移进主背包。
const INV_SECTION: u8 = 4;
const SECTION_OFF: u16 = 0;
const SECTION_PACK: u16 = 1;
const SECTION_UPGRADE: u16 = 2;
const SECTION_BACK: u16 = 3;
const SECTION_GRID: u16 = 4;
const SECTION_QUICK: u8 = 2;
/// 整理主背包、切换锁定。
const INV_SORT: u8 = 5;
const INV_LOCK: u8 = 6;
/// 关窗：合成格与光标上的物品退回背包。
const INV_GRID_CLEAR: u8 = 7;
/// 从光标向一格放下若干件；`SECTION_MAIN` 是主背包。
const INV_PLACE: u8 = 8;
/// 主副手互换，`slot` 是主手快捷栏格。
const INV_HANDS: u8 = 9;
const SECTION_MAIN: u16 = 5;
const SECTION_TRINKET: u16 = 6;
const SECTION_ARMOR: u16 = 7;
const SECTION_PACK_UPGRADE: u16 = 8;
/// 改背包升级设置：`slot` 第几件，`slot2` 名单第几格，按键 0 名单、1 含义、2 启用。
const INV_PACK_CONFIG: u8 = 10;

/// 箱包互转种类：取出整份、左键点选、右键点选、从光标放下。
const BOX_TAKE: u8 = 0;
const BOX_LEFT: u8 = 2;
const BOX_RIGHT: u8 = 3;
const BOX_PLACE: u8 = 4;
/// 整格移进箱子，`slot` 是主背包格。
const BOX_QUICK_IN: u8 = 5;
/// 双击凑堆：从这一格收到光标上。
const BOX_COLLECT: u8 = 7;
/// 整理整只箱子。
const BOX_SORT: u8 = 8;

fn inv(kind: u8, op: &SlotOp, slot2: u16, button: u8) -> Action {
    Action::Inv(InvOp {
        kind,
        slot: op.slot,
        slot2,
        button,
    })
}

/// 从光标向一格放下 `count` 件；件数超过一个字节的整批走直接路径。
fn place(op: &SlotOp, section: u16) -> Option<Action> {
    let n = u8::try_from(op.count).ok().filter(|&n| n > 0)?;
    Some(inv(INV_PLACE, op, section, n))
}

fn translate_one(op: &SlotOp, window: Window) -> Option<Action> {
    match (op.region, window) {
        (Region::Player, _) => match op.kind {
            KIND_CLICK => Some(inv(INV_CLICK, op, 0, op.button)),
            KIND_SORT => Some(inv(INV_SORT, op, 0, 0)),
            KIND_HANDS => Some(inv(INV_HANDS, op, 0, 0)),
            KIND_PALETTE => Some(Action::Palette {
                item: u32::from(op.slot) | (u32::from(op.slot2) << 16),
                button: op.button,
            }),
            // 方向由提交时按当前视线补上。
            KIND_THROW if op.count > 0 => Some(Action::Throw {
                from: FROM_CURSOR,
                count: op.count,
                aim: [0, 0],
            }),
            KIND_LOCK => Some(inv(INV_LOCK, op, 0, 0)),
            // 带背包的站点、储罐和库网窗口关窗时，记在背包区：手上那叠要让服务端也收回。
            KIND_GRID_CLEAR => Some(inv(INV_GRID_CLEAR, op, 0, 0)),
            KIND_PLACE => place(op, SECTION_MAIN),
            KIND_DRAG => Some(inv(INV_DRAG, op, op.slot2, op.button)),
            KIND_QUICK => match window {
                Window::Inventory => Some(inv(INV_QUICK, op, 0, 0)),
                Window::Container(pos) | Window::Furnace(pos) if op.count > 0 => {
                    Some(Action::Container {
                        pos,
                        op: ContainerOp {
                            kind: BOX_QUICK_IN,
                            slot: op.slot,
                            count: op.count,
                        },
                    })
                }
                _ => None,
            },
            _ => None,
        },
        (Region::PackUpgrade, _) => {
            let button = match op.kind {
                KIND_CLICK if op.button <= 1 => op.button,
                KIND_QUICK => SECTION_QUICK,
                _ => return None,
            };
            Some(inv(INV_SECTION, op, SECTION_PACK_UPGRADE, button))
        }
        (Region::PackFilter, _) if matches!(op.kind, KIND_CLICK | KIND_QUICK) => {
            let (at, cell) = (usize::from(op.slot), FILTER_STRIDE);
            let (slot, cell) = (at / cell, at % cell);
            let (slot2, button) = match cell {
                FILTER_MODE => (0, 1),
                FILTER_SWITCH => (0, 2),
                _ => (cell as u16, 0),
            };
            Some(Action::Inv(InvOp {
                kind: INV_PACK_CONFIG,
                slot: slot as u16,
                slot2,
                button,
            }))
        }
        (Region::Grid, _) if op.kind == KIND_GRID_CLEAR => Some(inv(INV_GRID_CLEAR, op, 0, 0)),
        (Region::Result, _) if op.kind == KIND_CRAFT => Some(Action::Craft {
            dim: u8::try_from(op.slot2).ok()?,
            mode: op.button.min(1),
        }),
        (
            Region::Off
            | Region::Pack
            | Region::Upgrade
            | Region::Back
            | Region::Trinket
            | Region::Armor
            | Region::Grid,
            _,
        ) => {
            let section = match op.region {
                Region::Off => SECTION_OFF,
                Region::Pack => SECTION_PACK,
                Region::Upgrade => SECTION_UPGRADE,
                Region::Back => SECTION_BACK,
                Region::Trinket => SECTION_TRINKET,
                Region::Armor => SECTION_ARMOR,
                _ => SECTION_GRID,
            };
            match op.kind {
                KIND_CLICK if op.button <= 1 => Some(inv(INV_SECTION, op, section, op.button)),
                KIND_QUICK => Some(inv(INV_SECTION, op, section, SECTION_QUICK)),
                KIND_PLACE if !matches!(op.region, Region::Trinket | Region::Armor) => {
                    place(op, section)
                }
                _ => None,
            }
        }
        (Region::Machine, Window::Container(pos) | Window::Furnace(pos)) => {
            let boxed = |kind: u8, count: u32| Action::Container {
                pos,
                op: ContainerOp {
                    kind,
                    slot: op.slot,
                    count,
                },
            };
            match op.kind {
                KIND_CLICK if op.button == 0 => Some(boxed(BOX_LEFT, 0)),
                KIND_CLICK if op.button == 1 => Some(boxed(BOX_RIGHT, 0)),
                KIND_PLACE if op.count > 0 => Some(boxed(BOX_PLACE, op.count)),
                KIND_QUICK if op.count > 0 => Some(boxed(BOX_TAKE, op.count)),
                KIND_CLICK if op.button == 2 => Some(boxed(BOX_COLLECT, 0)),
                KIND_SORT => Some(boxed(BOX_SORT, 0)),
                _ => None,
            }
        }
        _ => None,
    }
}

/// 翻译一批记录。全部能翻才返回动作序列，否则 `None`。
pub fn translate(ops: &[SlotOp], window: Window) -> Option<Vec<Action>> {
    ops.iter().map(|op| translate_one(op, window)).collect()
}

/// 本来就不经这里发的记录：件数为零的挪动什么也没发生；联机机器窗口里机器一侧的变化
/// 和整格移入由窗口按件数差额发工厂命令。
fn sent_elsewhere(op: &SlotOp, window: Window) -> bool {
    let empty = op.count == 0 && matches!(op.kind, KIND_QUICK | KIND_PLACE | KIND_THROW);
    let machine =
        window == Window::Machine && (op.region == Region::Machine || op.kind == KIND_QUICK);
    empty || machine
}

/// 逐条翻译，联机用。翻不了又没有别的去处的记录是界面和服务端对不上，见 [`crate::lost`]。
pub fn translate_each(ops: &[SlotOp], window: Window) -> Vec<Action> {
    ops.iter()
        .filter_map(|op| {
            let action = translate_one(op, window);
            if action.is_none() && !sent_elsewhere(op, window) {
                crate::lost::lost(format_args!("{window:?} {op:?}"));
            }
            action
        })
        .collect()
}

/// 窗口动作换成联机命令；挖掘、使用方块和拾取不从窗口来，返回 `None`。
/// `aim` 是发出这一刻的视线，丢出时用。
pub fn window_cmd(action: Action, aim: [u16; 2]) -> Option<RemoteCmd> {
    match action {
        Action::Inv(op) => Some(RemoteCmd::Inv {
            kind: op.kind,
            slot: op.slot,
            slot2: op.slot2,
            button: op.button,
        }),
        Action::Craft { dim, mode } => Some(RemoteCmd::Craft { dim, mode }),
        Action::FillGrid { .. } => fill::fill_remote_cmd(action),
        Action::ChainCraft(_) => chain::chain_remote_cmd(action),
        Action::Throw { from, count, .. } => Some(RemoteCmd::Throw { from, count, aim }),
        Action::Palette { item, button } => Some(RemoteCmd::Palette { item, button }),
        Action::Container { pos, op } => Some(RemoteCmd::Container {
            pos,
            kind: op.kind,
            slot: op.slot,
            count: op.count,
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
