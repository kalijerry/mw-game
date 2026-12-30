//! 远程运维管理请求与响应的确定性规范编解码。
//!
//! 使用显式版本号 + 大端定长字段 + 长度前缀 UTF-8 的无歧义帧格式，
//! 零外部依赖，严格拒绝截断帧、尾随字节、未知版本/操作码与非法 UTF-8。

use super::admin::{
    AdminAction, AdminError, AdminRequest, AdminResponse, AdminResponseStatus,
    MAX_BACKUP_LABEL_BYTES, MAX_BROADCAST_BYTES, MAX_DETAIL_BYTES, MAX_PLAYER_ID_BYTES,
    MAX_REASON_BYTES,
};

/// 编解码协议版本号。
pub const ADMIN_CODEC_VERSION: u8 = 1;

const OP_QUERY_STATUS: u8 = 1;
const OP_BROADCAST: u8 = 2;
const OP_SET_RULES_VERSION: u8 = 3;
const OP_KICK: u8 = 4;
const OP_BAN: u8 = 5;
const OP_TRIGGER_BACKUP: u8 = 6;

const ST_OK: u8 = 1;
const ST_UNAUTHORIZED: u8 = 2;
const ST_BAD_REQUEST: u8 = 3;
const ST_CONFLICT: u8 = 4;
const ST_INTERNAL_ERROR: u8 = 5;

/// 将校验通过的运维请求编码为确定性字节帧。
pub fn encode_request(request: &AdminRequest) -> Result<Vec<u8>, AdminError> {
    request.validate()?;
    let mut out = Vec::with_capacity(64);
    out.push(ADMIN_CODEC_VERSION);
    out.extend_from_slice(&request.request_id.to_be_bytes());
    out.extend_from_slice(&request.issued_tick.to_be_bytes());
    match &request.action {
        AdminAction::QueryStatus => {
            out.push(OP_QUERY_STATUS);
        }
        AdminAction::Broadcast { message } => {
            out.push(OP_BROADCAST);
            write_str(&mut out, message)?;
        }
        AdminAction::SetRulesVersion { version } => {
            out.push(OP_SET_RULES_VERSION);
            out.extend_from_slice(&version.to_be_bytes());
        }
        AdminAction::Kick { player_id, reason } => {
            out.push(OP_KICK);
            write_str(&mut out, player_id)?;
            write_str(&mut out, reason)?;
        }
        AdminAction::Ban {
            player_id,
            reason,
            duration_ticks,
        } => {
            out.push(OP_BAN);
            write_str(&mut out, player_id)?;
            write_str(&mut out, reason)?;
            match duration_ticks {
                None => out.push(0),
                Some(ticks) => {
                    out.push(1);
                    out.extend_from_slice(&ticks.to_be_bytes());
                }
            }
        }
        AdminAction::TriggerBackup { label } => {
            out.push(OP_TRIGGER_BACKUP);
            write_str(&mut out, label)?;
        }
    }
    Ok(out)
}

/// 从字节帧解码并校验运维请求。
pub fn decode_request(bytes: &[u8]) -> Result<AdminRequest, AdminError> {
    let mut cursor = Cursor::new(bytes);
    let version = cursor.read_u8()?;
    if version != ADMIN_CODEC_VERSION {
        return Err(AdminError::CodecError("unsupported version"));
    }
    let request_id = cursor.read_u64()?;
    let issued_tick = cursor.read_u64()?;
    let op = cursor.read_u8()?;
    let action = match op {
        OP_QUERY_STATUS => AdminAction::QueryStatus,
        OP_BROADCAST => AdminAction::Broadcast {
            message: cursor.read_str(MAX_BROADCAST_BYTES)?,
        },
        OP_SET_RULES_VERSION => AdminAction::SetRulesVersion {
            version: cursor.read_u32()?,
        },
        OP_KICK => AdminAction::Kick {
            player_id: cursor.read_str(MAX_PLAYER_ID_BYTES)?,
            reason: cursor.read_str(MAX_REASON_BYTES)?,
        },
        OP_BAN => {
            let player_id = cursor.read_str(MAX_PLAYER_ID_BYTES)?;
            let reason = cursor.read_str(MAX_REASON_BYTES)?;
            let duration_ticks = match cursor.read_u8()? {
                0 => None,
                1 => Some(cursor.read_u64()?),
                _ => return Err(AdminError::CodecError("invalid duration tag")),
            };
            AdminAction::Ban {
                player_id,
                reason,
                duration_ticks,
            }
        }
        OP_TRIGGER_BACKUP => AdminAction::TriggerBackup {
            label: cursor.read_str(MAX_BACKUP_LABEL_BYTES)?,
        },
        _ => return Err(AdminError::CodecError("unknown action opcode")),
    };
    cursor.finish()?;
    let request = AdminRequest {
        request_id,
        issued_tick,
        action,
    };
    request.validate()?;
    Ok(request)
}

/// 将校验通过的运维响应编码为确定性字节帧。
pub fn encode_response(response: &AdminResponse) -> Result<Vec<u8>, AdminError> {
    response.validate()?;
    let mut out = Vec::with_capacity(32 + response.detail.len());
    out.push(ADMIN_CODEC_VERSION);
    out.extend_from_slice(&response.request_id.to_be_bytes());
    let status_byte = match response.status {
        AdminResponseStatus::Ok => ST_OK,
        AdminResponseStatus::Unauthorized => ST_UNAUTHORIZED,
        AdminResponseStatus::BadRequest => ST_BAD_REQUEST,
        AdminResponseStatus::Conflict => ST_CONFLICT,
        AdminResponseStatus::InternalError => ST_INTERNAL_ERROR,
    };
    out.push(status_byte);
    write_str(&mut out, &response.detail)?;
    Ok(out)
}

/// 从字节帧解码并校验运维响应。
pub fn decode_response(bytes: &[u8]) -> Result<AdminResponse, AdminError> {
    let mut cursor = Cursor::new(bytes);
    let version = cursor.read_u8()?;
    if version != ADMIN_CODEC_VERSION {
        return Err(AdminError::CodecError("unsupported version"));
    }
    let request_id = cursor.read_u64()?;
    let status = match cursor.read_u8()? {
        ST_OK => AdminResponseStatus::Ok,
        ST_UNAUTHORIZED => AdminResponseStatus::Unauthorized,
        ST_BAD_REQUEST => AdminResponseStatus::BadRequest,
        ST_CONFLICT => AdminResponseStatus::Conflict,
        ST_INTERNAL_ERROR => AdminResponseStatus::InternalError,
        _ => return Err(AdminError::CodecError("unknown response status")),
    };
    let detail = cursor.read_str(MAX_DETAIL_BYTES)?;
    cursor.finish()?;
    let response = AdminResponse {
        request_id,
        status,
        detail,
    };
    response.validate()?;
    Ok(response)
}

fn write_str(out: &mut Vec<u8>, s: &str) -> Result<(), AdminError> {
    let len =
        u32::try_from(s.len()).map_err(|_| AdminError::CodecError("string length overflow"))?;
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(s.as_bytes());
    Ok(())
}

struct Cursor<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    const fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], AdminError> {
        let end = self
            .pos
            .checked_add(n)
            .ok_or(AdminError::CodecError("cursor overflow"))?;
        let slice = self
            .buf
            .get(self.pos..end)
            .ok_or(AdminError::CodecError("unexpected eof"))?;
        self.pos = end;
        Ok(slice)
    }

    fn read_u8(&mut self) -> Result<u8, AdminError> {
        Ok(self.take(1)?[0])
    }

    fn read_u32(&mut self) -> Result<u32, AdminError> {
        let raw = self.take(4)?;
        let arr: [u8; 4] = raw
            .try_into()
            .map_err(|_| AdminError::CodecError("invalid u32"))?;
        Ok(u32::from_be_bytes(arr))
    }

    fn read_u64(&mut self) -> Result<u64, AdminError> {
        let raw = self.take(8)?;
        let arr: [u8; 8] = raw
            .try_into()
            .map_err(|_| AdminError::CodecError("invalid u64"))?;
        Ok(u64::from_be_bytes(arr))
    }

    fn read_str(&mut self, max_bytes: usize) -> Result<String, AdminError> {
        let len = self.read_u32()? as usize;
        if len > max_bytes {
            return Err(AdminError::CodecError("string exceeds limit"));
        }
        let raw = self.take(len)?;
        let s = std::str::from_utf8(raw).map_err(|_| AdminError::CodecError("invalid utf8"))?;
        Ok(s.to_string())
    }

    fn finish(&self) -> Result<(), AdminError> {
        if self.pos == self.buf.len() {
            Ok(())
        } else {
            Err(AdminError::CodecError("trailing bytes"))
        }
    }
}
