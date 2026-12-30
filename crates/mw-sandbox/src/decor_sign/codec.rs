//! 告示牌长度前缀 UTF-8 编解码实现。

use crate::building_palette::DyeColor;

use super::{
    validate_sign_line, SignError, SignFace, SignKind, SignState, SignWood, SIGN_LINE_COUNT,
};

const SIGN_MAGIC: &str = "MWSIGN1";

pub(super) fn encode_sign(sign: &SignState) -> String {
    let mut out = format!(
        "{SIGN_MAGIC}\nkind:{}\nwood:{}\nwaxed:{}\n",
        sign.kind().code(),
        sign.wood().code(),
        u8::from(sign.is_waxed())
    );
    encode_face(&mut out, "f", sign.face(super::SignSide::Front));
    encode_face(&mut out, "b", sign.face(super::SignSide::Back));
    out
}

pub(super) fn decode_sign(raw: &str) -> Result<SignState, SignError> {
    let mut rest = raw
        .strip_prefix(SIGN_MAGIC)
        .and_then(|s| s.strip_prefix('\n'))
        .ok_or(SignError::InvalidEncoding("bad header"))?;
    let kind = SignKind::from_code(take_u8(&mut rest, "kind")?)?;
    let wood = SignWood::from_code(take_u8(&mut rest, "wood")?)?;
    let waxed = take_bool(&mut rest, "waxed")?;
    let front = decode_face(&mut rest, "f")?;
    let back = decode_face(&mut rest, "b")?;
    if !rest.is_empty() {
        return Err(SignError::InvalidEncoding("trailing data"));
    }
    Ok(SignState::from_parts(kind, wood, front, back, waxed))
}

fn color_to_id(color: DyeColor) -> u8 {
    DyeColor::ALL
        .iter()
        .position(|&c| c == color)
        .expect("every DyeColor is in DyeColor::ALL") as u8
}

fn encode_face(out: &mut String, tag: &str, face: &SignFace) {
    out.push_str(&format!(
        "{tag}_color:{}\n{tag}_glow:{}\n",
        color_to_id(face.ink_color()),
        u8::from(face.is_glowing())
    ));
    for (idx, line) in face.lines().iter().enumerate() {
        out.push_str(&format!("{tag}{idx}:{}:{line}\n", line.len()));
    }
}

fn decode_face(rest: &mut &str, tag: &str) -> Result<SignFace, SignError> {
    let ink_color = DyeColor::ALL
        .get(usize::from(take_u8(rest, &format!("{tag}_color"))?))
        .copied()
        .ok_or(SignError::InvalidEncoding("unknown ink color"))?;
    let glowing = take_bool(rest, &format!("{tag}_glow"))?;
    let mut lines: [String; SIGN_LINE_COUNT] = std::array::from_fn(|_| String::new());
    for (idx, slot) in lines.iter_mut().enumerate() {
        let value = take_field(rest, &format!("{tag}{idx}"))?;
        validate_sign_line(idx, &value)?;
        *slot = value;
    }
    Ok(SignFace::from_parts(lines, ink_color, glowing))
}

fn take_bool(rest: &mut &str, label: &str) -> Result<bool, SignError> {
    match take_u8(rest, label)? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(SignError::InvalidEncoding("bad bool flag")),
    }
}

fn take_u8(rest: &mut &str, label: &str) -> Result<u8, SignError> {
    let (line, tail) = rest
        .split_once('\n')
        .ok_or(SignError::InvalidEncoding("unexpected eof"))?;
    let raw = line
        .strip_prefix(label)
        .and_then(|s| s.strip_prefix(':'))
        .ok_or(SignError::InvalidEncoding("bad label"))?;
    let value = raw
        .parse::<u8>()
        .map_err(|_| SignError::InvalidEncoding("bad integer"))?;
    *rest = tail;
    Ok(value)
}

fn take_field(rest: &mut &str, label: &str) -> Result<String, SignError> {
    let prefix = rest
        .strip_prefix(label)
        .and_then(|s| s.strip_prefix(':'))
        .ok_or(SignError::InvalidEncoding("bad field label"))?;
    let (len_str, after_len) = prefix
        .split_once(':')
        .ok_or(SignError::InvalidEncoding("bad field length"))?;
    let byte_len: usize = len_str
        .parse()
        .map_err(|_| SignError::InvalidEncoding("invalid byte len"))?;
    let value = after_len
        .get(..byte_len)
        .ok_or(SignError::InvalidEncoding("truncated field"))?;
    let tail = after_len
        .get(byte_len..)
        .and_then(|s| s.strip_prefix('\n'))
        .ok_or(SignError::InvalidEncoding("missing field newline"))?;
    *rest = tail;
    Ok(value.to_string())
}
