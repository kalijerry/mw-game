//! 载具扩展存档块 `mw:hydro\0`：持久化各舱室进水体积、进水总质量、吃水与平衡微调状态。
//!
//! - 不含任何物理求解器句柄；
//! - 对不含 `mw:hydro\0` 的旧版 V1/V2 存档严格向后兼容，返回 `Ok(None)`；
//! - 若扩展区开头已有 `mw:loose\0`，始终保持其位置不变。
use mw_save::{Reader, Writer};

/// 写在扩展区中的水动力状态标签。
pub(crate) const HYDRO_TAG: &[u8] = b"mw:hydro\0";
/// 水动力扩展块当前格式版本。
const HYDRO_VERSION: u8 = 1;
/// 单车最大允许保存的舱室数量（防坏档超限分配）。
const MAX_HOLDS: usize = mw_vehicle::ROOMIEST as usize;

/// 保存在扩展区（`mw:hydro\0`）中的水动力进水与平衡微调记录。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HydroNote {
    /// 进水总质量（项目质量单位）。
    pub flood_mass: f32,
    /// 实时吃水深度（格）。
    pub draft: f32,
    /// 实时干舷高度（格）。
    pub freeboard: f32,
    /// 各舱室进水体积（格³；按舱室拓扑次序）。
    pub hold_volumes: Vec<f32>,
    /// 平衡微调状态 `[俯仰, 滚转, 配平偏移]`。
    pub trim: [f32; 3],
}

/// 将 `hydro` 编码并写入扩展字节区（若已有旧 `mw:hydro\0` 块则原地替换）。
pub(crate) fn embed_from_live(ext: &mut Vec<u8>, st: &mw_vehicle::Status, hold_volumes: Vec<f32>) {
    embed_hydro(
        ext,
        &HydroNote {
            flood_mass: st.telemetry.flood_mass,
            draft: st.telemetry.draft,
            freeboard: st.telemetry.freeboard,
            hold_volumes,
            trim: [0.0; 3],
        },
    );
}

/// 将 `hydro` 编码并写入扩展字节区（若已有旧 `mw:hydro\0` 块则原地替换）。
pub(crate) fn embed_hydro(ext: &mut Vec<u8>, hydro: &HydroNote) {
    remove_hydro_block(ext);
    let mut payload = Writer::new();
    payload
        .u8(HYDRO_VERSION)
        .u32(hydro.flood_mass.to_bits())
        .u32(hydro.draft.to_bits())
        .u32(hydro.freeboard.to_bits());
    for v in hydro.trim {
        payload.u32(v.to_bits());
    }
    let vols = &hydro.hold_volumes;
    payload.u32(vols.len() as u32);
    for &v in vols {
        payload.u32(v.to_bits());
    }
    let body = payload.finish();
    ext.extend_from_slice(HYDRO_TAG);
    ext.extend_from_slice(&(body.len() as u32).to_le_bytes());
    ext.extend_from_slice(&body);
}

/// 从扩展字节区解析 `mw:hydro\0` 块；不存在时返回 `Ok(None)`。
///
/// # Errors
///
/// 找到标签但负载截断、版本未知或含非有限/负进水值时返回错误描述。
pub fn extract_hydro(ext: &[u8]) -> Result<Option<HydroNote>, String> {
    let Some((pos, body_len)) = find_hydro_span(ext)? else {
        return Ok(None);
    };
    let start = pos + HYDRO_TAG.len() + 4;
    let body = &ext[start..start + body_len];
    let mut r = Reader::new(body);
    let ver = r.u8()?;
    if ver != HYDRO_VERSION {
        return Err(format!("水动力扩展存档版本 {ver} 不认识"));
    }
    let flood_mass = read_non_neg(&mut r, "进水质量")?;
    let draft = read_finite(&mut r, "吃水")?;
    let freeboard = read_finite(&mut r, "干舷")?;
    let trim = [
        read_finite(&mut r, "俯仰微调")?,
        read_finite(&mut r, "滚转微调")?,
        read_finite(&mut r, "配平微调")?,
    ];
    let n = r.u32()? as usize;
    // 一字节版本和七个四字节字段已读完，先核对余下的体积数组。
    if n > MAX_HOLDS || body.len() - 29 != n * 4 {
        return Err("舱室进水体积条目超限".into());
    }
    let mut hold_volumes = Vec::with_capacity(n);
    for _ in 0..n {
        hold_volumes.push(read_non_neg(&mut r, "舱室进水体积")?);
    }
    if !r.is_empty() {
        return Err("水动力扩展块末尾有多余字节".into());
    }
    Ok(Some(HydroNote {
        flood_mass,
        draft,
        freeboard,
        hold_volumes,
        trim,
    }))
}

fn find_hydro_span(ext: &[u8]) -> Result<Option<(usize, usize)>, String> {
    let Some(pos) = ext.windows(HYDRO_TAG.len()).position(|w| w == HYDRO_TAG) else {
        return Ok(None);
    };
    let len_start = pos + HYDRO_TAG.len();
    let len_end = len_start
        .checked_add(4)
        .filter(|&e| e <= ext.len())
        .ok_or("水动力扩展块长度字段截断")?;
    let body_len = u32::from_le_bytes(ext[len_start..len_end].try_into().unwrap()) as usize;
    let total_end = len_end
        .checked_add(body_len)
        .filter(|&e| e <= ext.len())
        .ok_or("水动力扩展块内容截断")?;
    debug_assert!(total_end <= ext.len());
    Ok(Some((pos, body_len)))
}

fn remove_hydro_block(ext: &mut Vec<u8>) {
    if let Ok(Some((pos, body_len))) = find_hydro_span(ext) {
        let end = pos + HYDRO_TAG.len() + 4 + body_len;
        ext.drain(pos..end);
    }
}

fn read_finite(r: &mut Reader<'_>, label: &str) -> Result<f32, String> {
    let v = f32::from_bits(r.u32()?);
    if !v.is_finite() {
        return Err(format!("水动力存档{label}不是有限数"));
    }
    Ok(v)
}

fn read_non_neg(r: &mut Reader<'_>, label: &str) -> Result<f32, String> {
    let v = read_finite(r, label)?;
    if v < 0.0 {
        return Err(format!("水动力存档{label}不能为负数"));
    }
    Ok(v)
}
