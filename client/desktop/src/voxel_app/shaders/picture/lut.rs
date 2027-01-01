//! 画面设置引用的本地查找表。
use mw_graphics::{lens, Renderer};

pub(super) fn sync_cube_lut(gpu: &mut Renderer, path: &str) {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        gpu.set_cube_lut(None);
        return;
    }
    let loaded = std::fs::metadata(trimmed)
        .map_err(|e| format!("无法读取 LUT 文件 {trimmed}：{e}"))
        .and_then(|meta| {
            let max = lens::MAX_LUT_BYTES as u64;
            if meta.len() > max {
                Err(format!("LUT 文件过大：{} 字节（上限 {max}）", meta.len()))
            } else {
                std::fs::read_to_string(trimmed).map_err(|e| format!("读取 LUT 文本失败：{e}"))
            }
        });
    match loaded {
        Ok(text) => {
            if let Err(err) = gpu.load_cube_lut_from_str(&text) {
                eprintln!("3D LUT 校验失败，已回退为单位表：{err}");
            }
        }
        Err(err) => {
            gpu.set_cube_lut(None);
            eprintln!("3D LUT 加载失败，已回退为单位表：{err}");
        }
    }
}
