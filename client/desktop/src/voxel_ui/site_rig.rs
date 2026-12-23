//! 厂房控制柜的启停按钮和港口调度台的换航线按钮：单机直接设，联机发 `Configure` 命令，权限由服务端核对。

use super::machine::KIND_CONFIGURE;
use super::{MachineCmd, VoxelUi};
use mw_items::ItemRegistry;
use mw_play::{VoxelGame, SWITCH_OFF, SWITCH_ON};
use mw_ui::i18n::{item_def_name, tr, tr_args};
use mw_world::BlockPos;

/// 按钮要做的事。
#[derive(Clone, Debug, PartialEq, Eq)]
enum Order {
    /// 控制柜开还是关。
    Switch(bool),
    /// 调度台换成几号航线，0 是停航。
    Lane(u16),
    /// 仓库换发货单，值是整条设置文本。
    Ship(String),
}

/// 仓库发货按钮的键前缀，与工厂设置命令相同。
const SHIP: &str = "bay:";

/// 仓库发货按钮的文字，带上玩家看的物品名。
fn ship_label(key: &str, items: &ItemRegistry) -> Option<String> {
    let item = key.strip_prefix(SHIP)?;
    Some(match item {
        "" => tr("ui.site.act.ship_off"),
        item => {
            let found = items.id(item).map(|i| item_def_name(items.get(i)));
            let name = found.unwrap_or_else(|| item.to_owned());
            tr_args("ui.site.act.ship", &[("item", &name)])
        }
    })
}

/// 按钮对应的事；不是这里管的按钮为 `None`。
fn wanted(key: &str) -> Option<Order> {
    match key {
        SWITCH_ON => Some(Order::Switch(true)),
        SWITCH_OFF => Some(Order::Switch(false)),
        ship if ship.starts_with(SHIP) => Some(Order::Ship(ship.to_owned())),
        lane => mw_play::parse_lane(lane).map(Order::Lane),
    }
}

/// 换航线和仓库发货按钮的文字；不是这种按钮为 `None`。
pub(super) fn label(key: &str, items: &ItemRegistry) -> Option<String> {
    if let Some(text) = ship_label(key, items) {
        return Some(text);
    }
    match mw_play::parse_lane(key)? {
        0 => Some(tr("ui.site.act.lane_off")),
        n => Some(tr_args("ui.site.act.lane", &[("n", &n.to_string())])),
    }
}

impl VoxelUi {
    /// 启动、停机或换航线。不是这类按钮返回 `None`，交给别的处理；否则返回失败提示（没有失败为空）。
    pub(super) fn press_rig(
        &mut self,
        game: &mut VoxelGame,
        pos: BlockPos,
        key: &str,
        remote: bool,
    ) -> Option<Option<String>> {
        let order = wanted(key)?;
        if remote {
            let order = order.clone();
            self.local.machine_cmds.push(MachineCmd {
                pos: [pos.x, pos.y, pos.z],
                kind: KIND_CONFIGURE,
                item: match order {
                    Order::Switch(on) => mw_play::switch_item(on),
                    Order::Lane(n) => mw_play::lane_item(n),
                    Order::Ship(spec) => spec,
                },
                count: 1,
            });
            return Some(None);
        }
        let done = match order {
            Order::Switch(on) => game.set_plant_switch(pos, on),
            Order::Lane(n) => game.set_dock_route(pos, n),
            Order::Ship(spec) => game.set_bay_order(pos, &spec),
        };
        Some((!done).then(|| tr("desk.vui.station_gone")))
    }
}
