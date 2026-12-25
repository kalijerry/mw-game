//! 玩家意图的分派：联机只收意图，数值由这里所属的玩法包从权威状态推出。单机走同一份。

/// 意图里单个字段的长度上限（字节）。
pub const MAX_INTENT_FIELD: usize = 128;

/// 把意图翻译成 `(系统标识, 系统命令)`。`held` 按格号给出发起者背包里的物品键，
/// 失败时返回给玩家看的原因。没启用相应玩法包时一律拒绝。
pub fn translate_intent(
    system: &str,
    verb: &str,
    arg: &str,
    held: impl Fn(u16) -> Option<String>,
) -> Result<(&'static str, String), String> {
    #[cfg(feature = "magic")]
    {
        if system == mw_mod_magic::MAGIC_VICTORY_ID {
            return match verb {
                "stabilize" => {
                    let words: Vec<&str> = arg.split_ascii_whitespace().collect();
                    let [slot_s, x_s, y_s, z_s] = words.as_slice() else {
                        return Err("参数应为 格号 x y z".into());
                    };
                    let slot: u16 = slot_s.parse().map_err(|_| "格号无效")?;
                    let x: mw_runtime::Coord = x_s.parse().map_err(|_| "x 无效")?;
                    let y: mw_runtime::Coord = y_s.parse().map_err(|_| "y 无效")?;
                    let z: mw_runtime::Coord = z_s.parse().map_err(|_| "z 无效")?;
                    let item = held(slot).ok_or("手里需要拿着稳谐砖")?;
                    if item.strip_prefix("base:").unwrap_or(&item) != "stabilizer_brick" {
                        return Err("手里需要拿着稳谐砖".into());
                    }
                    Ok((
                        mw_mod_magic::MAGIC_VICTORY_ID,
                        format!("stabilize {x} {y} {z}"),
                    ))
                }
                "sync" if arg.is_empty() => Ok((mw_mod_magic::MAGIC_VICTORY_ID, "sync".to_owned())),
                _ => Err("不认识的操作".into()),
            };
        }
        mw_mod_magic::translate_intent(system, verb, arg, held)
    }
    #[cfg(not(feature = "magic"))]
    {
        let _ = (system, verb, arg, held);
        Err("不认识的操作".into())
    }
}

/// 有手工谐谱的基础材料键；没启用魔法包时为空。
pub fn base_material_items() -> Vec<&'static str> {
    #[cfg(feature = "magic")]
    {
        mw_mod_magic::base_material_items().collect()
    }
    #[cfg(not(feature = "magic"))]
    {
        Vec::new()
    }
}
