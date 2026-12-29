//! 玩家模型包单元测试使用的内存 `.zip`、PNG 与 `.bbmodel` 构造器。

use flate2::{write::DeflateEncoder, Compression};
use serde_json::json;
use std::io::Write;

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

pub(super) fn build_zip(entries: &[(&str, &[u8], bool)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut cd = Vec::new();
    for &(name, content, deflate) in entries {
        let off = out.len() as u32;
        let crc = crc32(content);
        let (method, payload): (u16, Vec<u8>) = if deflate {
            let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
            enc.write_all(content).unwrap();
            (8, enc.finish().unwrap())
        } else {
            (0, content.to_vec())
        };
        let nb = name.as_bytes();
        out.extend(0x0403_4b50u32.to_le_bytes());
        out.extend(20u16.to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out.extend(method.to_le_bytes());
        out.extend([0u8; 4]);
        out.extend(crc.to_le_bytes());
        out.extend((payload.len() as u32).to_le_bytes());
        out.extend((content.len() as u32).to_le_bytes());
        out.extend((nb.len() as u16).to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out.extend(nb);
        out.extend(&payload);

        cd.extend(0x0201_4b50u32.to_le_bytes());
        cd.extend(20u16.to_le_bytes());
        cd.extend(20u16.to_le_bytes());
        cd.extend(0u16.to_le_bytes());
        cd.extend(method.to_le_bytes());
        cd.extend([0u8; 4]);
        cd.extend(crc.to_le_bytes());
        cd.extend((payload.len() as u32).to_le_bytes());
        cd.extend((content.len() as u32).to_le_bytes());
        cd.extend((nb.len() as u16).to_le_bytes());
        cd.extend([0u8; 6]);
        cd.extend(0u16.to_le_bytes());
        cd.extend(0u16.to_le_bytes());
        cd.extend(0u32.to_le_bytes());
        cd.extend(off.to_le_bytes());
        cd.extend(nb);
    }
    let cd_off = out.len() as u32;
    out.extend(&cd);
    out.extend(0x0605_4b50u32.to_le_bytes());
    out.extend([0u8; 4]);
    out.extend((entries.len() as u16).to_le_bytes());
    out.extend((entries.len() as u16).to_le_bytes());
    out.extend((cd.len() as u32).to_le_bytes());
    out.extend(cd_off.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out
}

pub(super) fn solid_png(w: u32, h: u32, rgba: [u8; 4]) -> Vec<u8> {
    let mut raw = Vec::new();
    for _ in 0..h {
        raw.extend(std::iter::once(0).chain(std::iter::repeat_n(rgba, w as usize).flatten()));
    }
    let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
    enc.write_all(&raw).unwrap();
    let idat = enc.finish().unwrap();
    let chunk = |tag: &[u8; 4], data: &[u8]| {
        let mut c = Vec::new();
        c.extend((data.len() as u32).to_be_bytes());
        c.extend(tag);
        c.extend(data);
        let mut body = tag.to_vec();
        body.extend(data);
        c.extend(crc32(&body).to_be_bytes());
        c
    };
    let mut ihdr = Vec::new();
    ihdr.extend(w.to_be_bytes());
    ihdr.extend(h.to_be_bytes());
    ihdr.extend([8, 6, 0, 0, 0]);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    out.extend(chunk(b"IHDR", &ihdr));
    out.extend(chunk(b"IDAT", &idat));
    out.extend(chunk(b"IEND", &[]));
    out
}

pub(super) fn bbmodel(parts: usize, joints: usize, extra_rot: f64) -> String {
    let mut groups = vec![
        json!({"uuid": "b-hips", "name": "hips", "origin": [0, 12.4, 0], "rotation": [0, 0, 0]}),
        json!({"uuid": "b-torso", "name": "torso", "origin": [0, 13.2, 0], "rotation": [0, 0, 0]}),
    ];
    let mut children = Vec::new();
    let mut elems = Vec::new();
    let faces = json!({
        "north": {"uv": [0, 0, 16, 16], "texture": 0},
        "south": {"uv": [0, 0, 16, 16], "texture": 0},
        "east": {"uv": [0, 0, 16, 16], "texture": 0},
        "west": {"uv": [0, 0, 16, 16], "texture": 0},
        "up": {"uv": [0, 0, 16, 16], "texture": 0},
        "down": {"uv": [0, 0, 16, 16], "texture": 0},
    });
    for i in 0..parts {
        let uid = format!("e-{i}");
        elems.push(json!({
            "uuid": uid, "name": format!("p_{i}"), "type": "cube",
            "from": [-1, 14, -1], "to": [1, 16, 1], "rotation": [extra_rot, 0, 0], "faces": faces,
        }));
        children.push(json!(uid));
    }
    for i in 0..joints {
        let uid = format!("j-{i}");
        groups.push(json!({
            "uuid": uid, "name": format!("j_{i}"), "origin": [0, 15, 0], "rotation": [0, 0, 0]
        }));
        children.push(json!({"uuid": uid, "children": []}));
    }
    json!({
        "meta": {"format_version": "5.0", "model_format": "free", "box_uv": false},
        "elements": elems,
        "groups": groups,
        "outliner": [{"uuid": "b-hips", "children": [{"uuid": "b-torso", "children": children}]}],
        "textures": [{"uuid": "t-0", "id": "0", "name": "coat.png"}],
    })
    .to_string()
}

pub(super) fn meta_bytes() -> Vec<u8> {
    json!({"name": "测试旅人", "author": "工坊甲"})
        .to_string()
        .into_bytes()
}
