//! 二进制载荷编解码实现、枚举标签映射与 FNV-1a 校验和。

use crate::byproduct_atlas::{LoopStatus, ResourceKind, ResourceRef};
use crate::multiblock_codec::{
    validate_plan, ByproductLoopSnapshot, CodecError, DirectRoute, MultiblockPlanPayload,
    ParallelConfig, CODEC_MAGIC, CODEC_VERSION, MAX_BYPRODUCTS, MAX_KEY_BYTES,
    MAX_RECIPES_PER_SNAPSHOT, MAX_ROUTES,
};

/// 编码载荷为带 FNV-1a 校验和的紧凑小端字节序列。
pub fn encode_plan(payload: &MultiblockPlanPayload) -> Result<Vec<u8>, CodecError> {
    validate_plan(payload)?;
    let mut buf = Vec::with_capacity(64);
    buf.extend_from_slice(&CODEC_MAGIC);
    buf.push(CODEC_VERSION);
    write_parallel(&mut buf, payload.parallel);
    buf.extend_from_slice(&(payload.routes.len() as u16).to_le_bytes());
    for route in &payload.routes {
        write_route(&mut buf, route);
    }
    buf.extend_from_slice(&(payload.byproducts.len() as u16).to_le_bytes());
    for bp in &payload.byproducts {
        write_byproduct(&mut buf, bp);
    }
    let checksum = fnv1a_32(&buf);
    buf.extend_from_slice(&checksum.to_le_bytes());
    Ok(buf)
}

/// 解码并校验紧凑字节序列。
pub fn decode_plan(bytes: &[u8]) -> Result<MultiblockPlanPayload, CodecError> {
    if bytes.len() < 4 + 1 + 4 {
        return Err(CodecError::Truncated);
    }
    let (body, tail) = bytes.split_at(bytes.len() - 4);
    let expected = u32::from_le_bytes([tail[0], tail[1], tail[2], tail[3]]);
    let actual = fnv1a_32(body);
    if expected != actual {
        return Err(CodecError::ChecksumMismatch { expected, actual });
    }
    let mut r = Reader::new(body);
    if r.take_bytes(4)? != CODEC_MAGIC {
        return Err(CodecError::BadMagic);
    }
    let version = r.take_u8()?;
    if version != CODEC_VERSION {
        return Err(CodecError::UnsupportedVersion(version));
    }
    let parallel = read_parallel(&mut r)?;
    let route_count = usize::from(r.take_u16()?);
    if route_count > MAX_ROUTES {
        return Err(CodecError::CountTooLarge("routes", route_count));
    }
    let mut routes = Vec::with_capacity(route_count);
    for _ in 0..route_count {
        routes.push(read_route(&mut r)?);
    }
    let bp_count = usize::from(r.take_u16()?);
    if bp_count > MAX_BYPRODUCTS {
        return Err(CodecError::CountTooLarge("byproducts", bp_count));
    }
    let mut byproducts = Vec::with_capacity(bp_count);
    for _ in 0..bp_count {
        byproducts.push(read_byproduct(&mut r)?);
    }
    if r.remaining() != 0 {
        return Err(CodecError::TrailingBytes(r.remaining()));
    }
    let payload = MultiblockPlanPayload {
        parallel,
        routes,
        byproducts,
    };
    validate_plan(&payload)?;
    Ok(payload)
}

fn write_str(buf: &mut Vec<u8>, s: &str) {
    buf.push(s.len() as u8);
    buf.extend_from_slice(s.as_bytes());
}

fn write_parallel(buf: &mut Vec<u8>, p: ParallelConfig) {
    buf.extend_from_slice(&p.base_parallel.to_le_bytes());
    buf.extend_from_slice(&p.input_hatches.to_le_bytes());
    buf.extend_from_slice(&p.energy_hatches.to_le_bytes());
    buf.extend_from_slice(&p.hatches_per_parallel.to_le_bytes());
    buf.extend_from_slice(&p.power_per_parallel.to_le_bytes());
    buf.extend_from_slice(&p.energy_hatch_capacity.to_le_bytes());
    buf.extend_from_slice(&p.shared_wall_cells.to_le_bytes());
    buf.extend_from_slice(&p.unit_shell_cells.to_le_bytes());
    buf.extend_from_slice(&p.target_parallel.to_le_bytes());
    buf.push(u8::from(p.pipe_direct));
}

fn write_route(buf: &mut Vec<u8>, route: &DirectRoute) {
    buf.extend_from_slice(&route.route_id.to_le_bytes());
    write_str(buf, &route.source_key);
    write_str(buf, &route.target_key);
    buf.push(encode_kind(route.kind));
    buf.push(u8::from(route.fluid_direct));
    buf.extend_from_slice(&route.max_rate_ml_per_s.to_le_bytes());
}

fn write_byproduct(buf: &mut Vec<u8>, bp: &ByproductLoopSnapshot) {
    buf.push(encode_kind(bp.origin.kind));
    write_str(buf, &bp.origin.key);
    buf.push(encode_loop_status(bp.status));
    buf.push(u8::from(bp.blocks_line));
    buf.push(u8::from(bp.pipe_direct_all));
    buf.extend_from_slice(&bp.cycle_node_count.to_le_bytes());
    buf.extend_from_slice(&(bp.reachable_recipes.len() as u16).to_le_bytes());
    for &rid in &bp.reachable_recipes {
        buf.extend_from_slice(&rid.to_le_bytes());
    }
}

fn read_parallel(r: &mut Reader<'_>) -> Result<ParallelConfig, CodecError> {
    Ok(ParallelConfig {
        base_parallel: r.take_u32()?,
        input_hatches: r.take_u32()?,
        energy_hatches: r.take_u32()?,
        hatches_per_parallel: r.take_u32()?,
        power_per_parallel: r.take_u64()?,
        energy_hatch_capacity: r.take_u64()?,
        shared_wall_cells: r.take_u32()?,
        unit_shell_cells: r.take_u32()?,
        target_parallel: r.take_u32()?,
        pipe_direct: r.take_bool("pipe_direct")?,
    })
}

fn read_route(r: &mut Reader<'_>) -> Result<DirectRoute, CodecError> {
    let route_id = r.take_u32()?;
    let source_key = r.take_str("source_key")?;
    let target_key = r.take_str("target_key")?;
    let kind = decode_kind(r.take_u8()?)?;
    let fluid_direct = r.take_bool("fluid_direct")?;
    let max_rate_ml_per_s = r.take_u64()?;
    Ok(DirectRoute {
        route_id,
        source_key,
        target_key,
        kind,
        fluid_direct,
        max_rate_ml_per_s,
    })
}

fn read_byproduct(r: &mut Reader<'_>) -> Result<ByproductLoopSnapshot, CodecError> {
    let kind = decode_kind(r.take_u8()?)?;
    let key = r.take_str("origin.key")?;
    let status = decode_loop_status(r.take_u8()?)?;
    let blocks_line = r.take_bool("blocks_line")?;
    let pipe_direct_all = r.take_bool("pipe_direct_all")?;
    let cycle_node_count = r.take_u16()?;
    let recipe_count = usize::from(r.take_u16()?);
    if recipe_count > MAX_RECIPES_PER_SNAPSHOT {
        return Err(CodecError::CountTooLarge("reachable_recipes", recipe_count));
    }
    let mut reachable_recipes = Vec::with_capacity(recipe_count);
    for _ in 0..recipe_count {
        reachable_recipes.push(r.take_u32()?);
    }
    Ok(ByproductLoopSnapshot {
        origin: ResourceRef { kind, key },
        status,
        blocks_line,
        pipe_direct_all,
        cycle_node_count,
        reachable_recipes,
    })
}

const fn encode_kind(kind: ResourceKind) -> u8 {
    match kind {
        ResourceKind::Item => 0,
        ResourceKind::Fluid => 1,
    }
}

fn decode_kind(tag: u8) -> Result<ResourceKind, CodecError> {
    match tag {
        0 => Ok(ResourceKind::Item),
        1 => Ok(ResourceKind::Fluid),
        _ => Err(CodecError::InvalidEnum("ResourceKind", tag)),
    }
}

const fn encode_loop_status(status: LoopStatus) -> u8 {
    match status {
        LoopStatus::ClosedLoop => 0,
        LoopStatus::Refined => 1,
        LoopStatus::DeadEnd => 2,
    }
}

fn decode_loop_status(tag: u8) -> Result<LoopStatus, CodecError> {
    match tag {
        0 => Ok(LoopStatus::ClosedLoop),
        1 => Ok(LoopStatus::Refined),
        2 => Ok(LoopStatus::DeadEnd),
        _ => Err(CodecError::InvalidEnum("LoopStatus", tag)),
    }
}

/// 确定性 FNV-1a 32 位校验和。
pub fn fnv1a_32(bytes: &[u8]) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for &b in bytes {
        hash ^= u32::from(b);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    fn remaining(&self) -> usize {
        self.bytes.len().saturating_sub(self.pos)
    }

    fn take_bytes(&mut self, len: usize) -> Result<&'a [u8], CodecError> {
        let end = self.pos.checked_add(len).ok_or(CodecError::Truncated)?;
        let slice = self.bytes.get(self.pos..end).ok_or(CodecError::Truncated)?;
        self.pos = end;
        Ok(slice)
    }

    fn take_u8(&mut self) -> Result<u8, CodecError> {
        Ok(self.take_bytes(1)?[0])
    }

    fn take_bool(&mut self, field: &'static str) -> Result<bool, CodecError> {
        match self.take_u8()? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(CodecError::InvalidEnum(field, other)),
        }
    }

    fn take_u16(&mut self) -> Result<u16, CodecError> {
        let b = self.take_bytes(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn take_u32(&mut self) -> Result<u32, CodecError> {
        let b = self.take_bytes(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn take_u64(&mut self) -> Result<u64, CodecError> {
        let b = self.take_bytes(8)?;
        Ok(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    fn take_str(&mut self, field: &'static str) -> Result<String, CodecError> {
        let len = usize::from(self.take_u8()?);
        if len > MAX_KEY_BYTES {
            return Err(CodecError::StringTooLong(field, len));
        }
        let raw = self.take_bytes(len)?;
        std::str::from_utf8(raw)
            .map(str::to_owned)
            .map_err(|_| CodecError::InvalidUtf8(field))
    }
}
