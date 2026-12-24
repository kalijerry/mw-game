//! 订单行的显示：把订单状态摆成界面的文字和动作，联机下单窗口共用。

use mw_play::{OrderState, OrderView};
use mw_ui::OrderLine;

pub(crate) fn line(o: OrderView) -> OrderLine {
    let (state, stuck) = match o.state {
        OrderState::Running => ("running", false),
        OrderState::Queued => ("queued", false),
        OrderState::NoPower => ("no_power", true),
        OrderState::OutputFull => ("output_full", true),
        OrderState::NoMachine => ("no_machine", true),
        OrderState::MachineBusy => ("machine_busy", false),
        OrderState::Overdue => ("overdue", true),
        OrderState::Offline => ("offline", true),
        OrderState::StorageFull => ("storage_full", true),
        OrderState::Cancelling => ("cancelling", false),
        OrderState::Cancelled => ("cancelled", false),
        OrderState::Done => ("done", false),
        OrderState::Keeping => ("keeping", false),
        OrderState::KeepShort => ("keep_short", true),
    };
    let action = match o.state {
        OrderState::Cancelling => "abandon",
        OrderState::Cancelled | OrderState::Done => "clear",
        OrderState::Keeping | OrderState::KeepShort => "stop",
        _ => "cancel",
    };
    OrderLine {
        id: o.id,
        item: o.item,
        qty: o.qty,
        done: o.done,
        total: o.total,
        status: mw_ui::i18n::tr(&format!("ui.order.state.{state}")),
        stuck,
        action: mw_ui::i18n::tr(&format!("ui.order.action.{action}")),
    }
}
