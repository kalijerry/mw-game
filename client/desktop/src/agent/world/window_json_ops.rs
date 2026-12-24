//! 从 `world` 拆出：`window_json`、`parse_action`。

use super::*;

/// 组装 `agent.window` 应答 JSON。
pub fn window_json(ui: &GameUi, overlay: &Overlay) -> Value {
    let screen = screen_name(ui, overlay);
    json!({
        "ok": true,
        "screen": screen,
        "open": ui.open() || overlay.captures(),
        "typing": ui.typing() || overlay.chat.is_open(),
        "note": "机器/箱子内部槽位细粒度只读导出暂未覆盖，可配合 agent.ui 与 agent.inventory 查看。",
    })
}

/// 把 `agent.action` JSON 转换为 `mw_play::Action`。
pub fn parse_action(req: &Value) -> Result<Action, String> {
    let kind = req
        .get("type")
        .and_then(Value::as_str)
        .ok_or("参数 type 缺失")?;
    let pos3 = || -> Result<[Coord; 3], String> {
        let arr = req
            .get("pos")
            .and_then(Value::as_array)
            .ok_or("参数 pos 缺失")?;
        if arr.len() != 3 {
            return Err("参数 pos 长度必须为 3".into());
        }
        Ok([
            arr[0].as_i64().ok_or("pos[0] 非整数")? as Coord,
            arr[1].as_i64().ok_or("pos[1] 非整数")? as Coord,
            arr[2].as_i64().ok_or("pos[2] 非整数")? as Coord,
        ])
    };
    let u = |k: &str, def: u64| req.get(k).and_then(Value::as_u64).unwrap_or(def);
    match kind {
        "break" => Ok(Action::Break {
            pos: pos3()?,
            face: u("face", 0) as u8,
        }),
        "use_block" => Ok(Action::UseBlock {
            pos: pos3()?,
            face: u("face", 0) as u8,
            hand: u("hand", 0) as u8,
            look: u("look", 0) as u8,
        }),
        "pickup" => Ok(Action::Pickup {
            drop_id: req
                .get("drop_id")
                .and_then(Value::as_u64)
                .ok_or("缺少 drop_id")?,
        }),
        "inv" => Ok(Action::Inv(InvOp {
            kind: u("kind", 0) as u8,
            slot: u("slot", 0) as u16,
            slot2: u("slot2", 0) as u16,
            button: u("button", 0) as u8,
        })),
        "container" => Ok(Action::Container {
            pos: pos3()?,
            op: ContainerOp {
                kind: u("kind", 0) as u8,
                slot: u("slot", 0) as u16,
                count: u("count", 1) as u32,
            },
        }),
        "palette" => Ok(Action::Palette {
            item: req.get("item").and_then(Value::as_u64).ok_or("缺少 item")? as u32,
            button: u("button", 0) as u8,
        }),
        "craft" => Ok(Action::Craft {
            dim: u("dim", 2) as u8,
            mode: u("mode", 0) as u8,
        }),
        "throw" => {
            let aim = req
                .get("aim")
                .and_then(Value::as_array)
                .filter(|a| a.len() == 2)
                .map(|a| {
                    [
                        a[0].as_u64().unwrap_or(0) as u16,
                        a[1].as_u64().unwrap_or(0) as u16,
                    ]
                })
                .unwrap_or([0, 0]);
            Ok(Action::Throw {
                from: u("from", 0) as u8,
                count: u("count", 1) as u32,
                aim,
            })
        }
        other => Err(format!("不支持的 action 类型：{other}")),
    }
}
