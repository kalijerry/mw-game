//! 将单套造型校验并编译为按父子顺序排列的关节表，运行时不再按名字查找。

use super::super::pack::{bone_from_key, parse_part_on, style_from_key};
use super::{valid_id, Anchor, Bone, Joint, Outfit, Spring};
use glam::{EulerRot, Quat, Vec3};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    name: String,
    style: String,
    #[serde(default)]
    replace: bool,
    parts: Vec<Value>,
    #[serde(default)]
    joints: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JointSpec {
    name: String,
    parent: String,
    pivot: [f32; 3],
    #[serde(default)]
    keys: Vec<[f32; 4]>,
    spring: Option<SpringSpec>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct SpringSpec {
    tip: [f32; 3],
    frequency: f32,
    damping: f32,
    limit: f32,
}

fn check_point(xyz: [f32; 3]) -> Result<Vec3, String> {
    if xyz.iter().all(|v| (-160.0..=160.0).contains(v)) {
        Ok(xyz.into())
    } else {
        Err("坐标各分量须在 -160 到 160 内".into())
    }
}

fn spring(spec: SpringSpec, pivot: Vec3) -> Result<Spring, String> {
    let tip = check_point(spec.tip).map_err(|e| format!("spring.tip {e}"))?;
    if pivot.distance(tip) < 0.1 {
        return Err("spring.tip 弹簧末端和转轴至少相距 0.1 个模型单位".into());
    }
    if !(0.5..=10.).contains(&spec.frequency) {
        return Err("spring.frequency 频率须在 0.5 到 10 赫兹".into());
    }
    if !(0.05..=1.).contains(&spec.damping) {
        return Err("spring.damping 阻尼比须在 0.05 到 1".into());
    }
    if !(1.0..=85.).contains(&spec.limit) {
        return Err("spring.limit 限角须在 1 到 85 度".into());
    }
    Ok(Spring {
        tip,
        frequency: spec.frequency,
        damping: spec.damping,
        limit: spec.limit.to_radians(),
    })
}

fn keyframes(input: &[[f32; 4]]) -> Result<Vec<(f32, Quat)>, String> {
    if input.len() > 64 {
        return Err("keys 每个关节最多 64 个关键帧".into());
    }
    let mut keys = Vec::with_capacity(input.len());
    let mut last = -1.;
    for (idx, &[t, x, y, z]) in input.iter().enumerate() {
        if !(0.0..=60.).contains(&t) || (keys.is_empty() && t != 0.) || t <= last {
            return Err(format!(
                "keys[{idx}][0] 须从 0 秒开始、严格递增且不超过 60 秒"
            ));
        }
        if ![x, y, z].iter().all(|v| (-360.0..=360.).contains(v)) {
            return Err(format!("keys[{idx}] 角度须在 -360 到 360 度内"));
        }
        let q = Quat::from_euler(
            EulerRot::XYZ,
            x.to_radians(),
            y.to_radians(),
            z.to_radians(),
        );
        keys.push((t, q));
        last = t;
    }
    if let [(_, start), .., (_, end)] = keys.as_slice() {
        // 同一姿态可能由符号相反的单位四元数表示。
        if !start.abs_diff_eq(*end, 1e-5) && !start.abs_diff_eq(-*end, 1e-5) {
            return Err("keys 循环关键帧的首尾旋转须相同".into());
        }
    }
    Ok(keys)
}

fn anchor(name: &str, names: &BTreeMap<String, usize>) -> Result<Anchor, String> {
    bone_from_key(name)
        .map(Anchor::Body)
        .or_else(|| names.get(name).copied().map(Anchor::Joint))
        .ok_or_else(|| format!("parent 找不到父骨骼 {name}，请先定义父关节"))
}

// 关节只指向更早的关节或人体骨骼，最多沿链回溯 32 次。
fn body_bone(mut target: Anchor, joints: &[Joint]) -> Bone {
    loop {
        match target {
            Anchor::Body(bone) => return bone,
            Anchor::Joint(i) => target = joints[i].parent,
        }
    }
}

fn joint(spec: &JointSpec, names: &BTreeMap<String, usize>) -> Result<Joint, String> {
    let parent = anchor(&spec.parent, names)?;
    let pivot = check_point(spec.pivot).map_err(|e| format!("pivot {e}"))?;
    Ok(Joint {
        parent,
        pivot,
        keys: keyframes(&spec.keys)?,
        spring: spec.spring.map(|s| spring(s, pivot)).transpose()?,
    })
}

pub(super) fn outfit(value: &Value) -> Result<Outfit, String> {
    let entry = Entry::deserialize(value).map_err(|e| e.to_string())?;
    if entry.name.trim().is_empty()
        || entry.name.chars().count() > 32
        || entry.name.chars().any(char::is_control)
    {
        return Err("name 显示名须为 1 至 32 个字符，不能全空白或含控制符".into());
    }
    let style = style_from_key(&entry.style).ok_or("style 未知的基础外观")?;
    if !(1..=128).contains(&entry.parts.len()) {
        return Err("parts 须有 1 至 128 个部件".into());
    }
    if entry.joints.len() > 32 {
        return Err("joints 最多 32 个附加关节".into());
    }

    let mut names = BTreeMap::new();
    let mut joints = Vec::with_capacity(entry.joints.len());
    for (idx, value) in entry.joints.into_iter().enumerate() {
        let spec = JointSpec::deserialize(value).map_err(|e| format!("joints[{idx}] {e}"))?;
        if !valid_id(&spec.name)
            || bone_from_key(&spec.name).is_some()
            || names.contains_key(&spec.name)
        {
            return Err(format!("joints[{idx}].name 关节名无效或重复"));
        }
        joints.push(joint(&spec, &names).map_err(|e| format!("joints[{idx}].{e}"))?);
        names.insert(spec.name, idx);
    }

    let mut parts = Vec::with_capacity(entry.parts.len());
    for (idx, val) in entry.parts.iter().enumerate() {
        let label = format!("parts[{idx}]");
        let obj = val.as_object().ok_or_else(|| format!("{label} 须为对象"))?;
        let parent = obj
            .get("parent")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("{label} 缺少 parent"))?;
        let target = anchor(parent, &names).map_err(|e| format!("{label} {e}"))?;
        let part = parse_part_on(obj, &label, body_bone(target, &joints))?;
        if part.pivot.is_some() {
            return Err(format!("{label} 的 pivot 请写在对应关节中"));
        }
        check_point(part.lo).map_err(|e| format!("{label}.from {e}"))?;
        check_point(part.hi).map_err(|e| format!("{label}.to {e}"))?;
        parts.push((target, part));
    }

    Ok(Outfit {
        name: entry.name,
        style,
        replace: entry.replace,
        parts,
        joints,
    })
}
