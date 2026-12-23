//! 生物与人物部件表 JSON 的共用解析工具：坐标、盒子、面贴图、UV 与骨骼拓扑序。

use serde_json::{Map, Value};

/// 解析有限的三维浮点向量。
pub(in crate::voxel) fn parse_vec3(v: &Value, label: &str) -> Result<[f32; 3], String> {
    let arr = v
        .as_array()
        .filter(|a| a.len() == 3)
        .ok_or_else(|| format!("{label} 须为长度为 3 的数组"))?;
    let mut out = [0.0_f32; 3];
    for (dst, item) in out.iter_mut().zip(arr) {
        let num = item
            .as_f64()
            .filter(|n| n.is_finite())
            .ok_or_else(|| format!("{label} 分量须为有限数字"))?;
        *dst = num as f32;
    }
    Ok(out)
}

/// 解析长方体的 `from` 与 `to`（单位 1/40 格），要求各轴 `from < to`。
pub(in crate::voxel) fn parse_box(
    obj: &Map<String, Value>,
    label: &str,
) -> Result<([f32; 3], [f32; 3]), String> {
    let from = parse_vec3(
        obj.get("from")
            .ok_or_else(|| format!("{label} 缺少 from"))?,
        &format!("{label}.from"),
    )?;
    let to = parse_vec3(
        obj.get("to").ok_or_else(|| format!("{label} 缺少 to"))?,
        &format!("{label}.to"),
    )?;
    for i in 0..3 {
        if !(from[i] < to[i]) {
            return Err(format!("{label} 盒子无效：from[{i}] 须小于 to[{i}]"));
        }
    }
    Ok((from, to))
}

/// 解析可选的 `uv: [u0, v0, u1, v1]`（范围 `0..=1`，`u0 < u1` 且 `v0 < v1`）。
pub(in crate::voxel) fn parse_uv(
    v: Option<&Value>,
    label: &str,
) -> Result<Option<[f32; 4]>, String> {
    let Some(v) = v else {
        return Ok(None);
    };
    let arr = v
        .as_array()
        .filter(|a| a.len() == 4)
        .ok_or_else(|| format!("{label}.uv 须为长度为 4 的数组"))?;
    let mut out = [0.0_f32; 4];
    for (dst, item) in out.iter_mut().zip(arr) {
        let num = item
            .as_f64()
            .filter(|n| n.is_finite() && (0.0..=1.0).contains(n))
            .ok_or_else(|| format!("{label}.uv 分量须在 0..=1 内"))?;
        *dst = num as f32;
    }
    if !(out[0] < out[2] && out[1] < out[3]) {
        return Err(format!("{label}.uv 须满足 u0 < u1 且 v0 < v1"));
    }
    Ok(Some(out))
}

/// 面名映射到 [`crate::voxel::drops::FACES`] 的下标：`+X,-X,+Y,-Y,+Z(背),-Z(前)`。
fn face_index(name: &str) -> Option<usize> {
    match name {
        "right" | "east" | "pos_x" => Some(0),
        "left" | "west" | "neg_x" => Some(1),
        "top" | "up" | "pos_y" => Some(2),
        "bottom" | "down" | "neg_y" => Some(3),
        "back" | "south" | "pos_z" => Some(4),
        "front" | "north" | "neg_z" => Some(5),
        _ => None,
    }
}

/// 解析部件六面贴图槽索引：可写 `texture` 设默认全六面，或用 `faces` 按面覆盖。
pub(in crate::voxel) fn parse_faces(
    obj: &Map<String, Value>,
    lookup: &dyn Fn(&str) -> Option<u8>,
    label: &str,
) -> Result<[u8; 6], String> {
    let mut out: [Option<u8>; 6] = [None; 6];
    let resolve = |raw: &Value, where_: &str| -> Result<u8, String> {
        let key = raw
            .as_str()
            .ok_or_else(|| format!("{where_} 贴图名须为字符串"))?;
        lookup(key).ok_or_else(|| format!("{where_} 未知贴图槽 {key}"))
    };
    if let Some(tex) = obj.get("texture") {
        let slot = resolve(tex, label)?;
        out = [Some(slot); 6];
    }
    if let Some(faces) = obj.get("faces") {
        let map = faces
            .as_object()
            .ok_or_else(|| format!("{label}.faces 须为对象"))?;
        if let Some(all) = map.get("all") {
            let slot = resolve(all, &format!("{label}.faces.all"))?;
            out = [Some(slot); 6];
        }
        for (face_name, val) in map {
            if face_name == "all" {
                continue;
            }
            let idx = face_index(face_name)
                .ok_or_else(|| format!("{label}.faces 未知面名 {face_name}"))?;
            out[idx] = Some(resolve(val, &format!("{label}.faces.{face_name}"))?);
        }
    }
    let mut final_faces = [0_u8; 6];
    for (i, slot) in out.into_iter().enumerate() {
        final_faces[i] = slot.ok_or_else(|| format!("{label} 缺少第 {i} 面的贴图槽"))?;
    }
    Ok(final_faces)
}

/// 解析模型表头部的 `format` 与 `unit`（均可选校验，缺省兼容默认 1 与 40）。
pub(in crate::voxel) fn parse_header<'a>(
    root: &'a Value,
    file: &str,
) -> Result<&'a Map<String, Value>, String> {
    let obj = root
        .as_object()
        .ok_or_else(|| format!("{file} 根节点须为对象"))?;
    if let Some(fmt) = obj.get("format") {
        if fmt.as_u64() != Some(1) {
            return Err(format!("{file} 不支持的 format：{fmt}（需要 1）"));
        }
    }
    if let Some(unit) = obj.get("unit") {
        let ok = unit.as_f64().is_some_and(|u| (u - 40.0).abs() < 1e-4);
        if !ok {
            return Err(format!("{file} unit 须为 40，实际为 {unit}"));
        }
    }
    obj.get("models")
        .and_then(Value::as_object)
        .ok_or_else(|| format!("{file} 缺少 models 对象"))
}

/// 按父子关系计算拓扑序（根在前、子在后）；存在环时返回错误。
pub(in crate::voxel) fn topo_order<const N: usize>(
    parents: &[Option<usize>; N],
    names: &[&str; N],
) -> Result<[usize; N], String> {
    let mut state = [0_u8; N]; // 0 未访，1 栈中，2 已完成
    let mut order = Vec::with_capacity(N);

    fn visit<const N: usize>(
        i: usize,
        parents: &[Option<usize>; N],
        names: &[&str; N],
        state: &mut [u8; N],
        order: &mut Vec<usize>,
    ) -> Result<(), String> {
        match state[i] {
            2 => return Ok(()),
            1 => return Err(format!("骨骼 {} 存在循环父子关系", names[i])),
            _ => {}
        }
        state[i] = 1;
        if let Some(p) = parents[i] {
            if p >= N {
                return Err(format!("骨骼 {} 父骨骼下标越界", names[i]));
            }
            visit(p, parents, names, state, order)?;
        }
        state[i] = 2;
        order.push(i);
        Ok(())
    }

    for i in 0..N {
        visit(i, parents, names, &mut state, &mut order)?;
    }
    let mut out = [0_usize; N];
    out.copy_from_slice(&order);
    Ok(out)
}
