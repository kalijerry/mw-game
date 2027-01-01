//! 启动选项仅在入口消费一次，避免把后端名称传给其它命令的位置参数。

use mw_ui::settings::GraphicsBackend;
use std::ffi::OsString;

/// 未指定时窗口读取存盘偏好，离屏工具保持默认值。参数优先于环境变量。
pub(crate) fn resolve_backend(args: &mut Vec<OsString>) -> Result<Option<GraphicsBackend>, String> {
    parse(args, std::env::var("MW_BACKEND").ok().as_deref())
}

fn parse(
    args: &mut Vec<OsString>,
    env_val: Option<&str>,
) -> Result<Option<GraphicsBackend>, String> {
    let mut cli_choice = None;
    let mut all = std::mem::take(args).into_iter();
    while let Some(arg) = all.next() {
        if arg == "--backend" {
            let value = all.next().ok_or("--backend 需要后端名称")?;
            cli_choice = Some(value.into_string().map_err(|_| "后端名称不是有效文字")?);
        } else if let Some(value) = arg.to_str().and_then(|v| v.strip_prefix("--backend=")) {
            cli_choice = Some(value.to_owned());
        } else {
            args.push(arg);
        }
    }
    let Some(raw) = cli_choice
        .as_deref()
        .or_else(|| env_val.filter(|v| !v.trim().is_empty()))
    else {
        return Ok(None);
    };
    let choice = match raw.trim().to_ascii_lowercase().as_str() {
        "auto" | "wgpu" => GraphicsBackend::Auto,
        "metal" => GraphicsBackend::NativeMetal,
        "native" if cfg!(all(windows, target_arch = "x86_64")) => GraphicsBackend::NativePipeline,
        "vulkan" if cfg!(windows) => GraphicsBackend::Vulkan,
        "dx12" if cfg!(windows) => GraphicsBackend::Dx12,
        other => return Err(format!("本平台不支持后端 `{other}`")),
    };
    // Windows 兼容模式在窗口和离屏渲染器都固定使用 DX12，覆盖环境或参数中的其它偏好。
    if cfg!(windows) && args.iter().any(|v| v == "--compat") {
        return Ok(Some(GraphicsBackend::Auto));
    }
    if choice == GraphicsBackend::NativePipeline
        && args.iter().any(|v| {
            matches!(
                v.to_str(),
                Some(
                    "--frame-bench"
                        | "--dual-bench"
                        | "--gpu-bench"
                        | "--gpu-light-bench"
                        | "--audit"
                        | "--lab-bench"
                )
            )
        })
    {
        return Err("该离屏工具未接入本机管线，请使用 --bench --mode desktop".into());
    }
    if args.iter().any(|arg| arg == "--scene-replay") {
        if choice == GraphicsBackend::NativeMetal {
            return Err("此后端未接入离屏回放".into());
        }
        return Ok(Some(choice));
    }
    if matches!(choice, GraphicsBackend::Dx12 | GraphicsBackend::Vulkan)
        && args.iter().any(|v| {
            matches!(
                v.to_str(),
                Some(
                    "--snapshot"
                        | "--frame-bench"
                        | "--dual-bench"
                        | "--bench"
                        | "--lab-bench"
                        | "--audit"
                )
            )
        })
    {
        return Err("该工具不支持指定图形接口，请使用 --backend=auto".into());
    }
    Ok(Some(choice))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn os(items: &[&str]) -> Vec<OsString> {
        items.iter().map(OsString::from).collect()
    }

    fn parse_backend(
        args: &[OsString],
        env_val: Option<&str>,
    ) -> Result<Option<GraphicsBackend>, String> {
        parse(&mut args.to_vec(), env_val)
    }

    #[test]
    fn backend_flags_never_become_report_paths() {
        let mut args = os(&[
            "--backend=metal",
            "--gpu-compare",
            "a",
            "b",
            "--backend",
            "auto",
        ]);
        assert_eq!(parse(&mut args, None), Ok(Some(GraphicsBackend::Auto)));
        assert_eq!(args, os(&["--gpu-compare", "a", "b"]));
    }

    #[cfg(windows)]
    #[test]
    fn compat_owns_device_selection_even_with_a_native_override() {
        let mut args = os(&["--compat", "--backend=metal"]);
        assert_eq!(parse(&mut args, None), Ok(Some(GraphicsBackend::Auto)));
        assert_eq!(args, os(&["--compat"]));
        assert_eq!(
            parse(&mut args, Some("metal")),
            Ok(Some(GraphicsBackend::Auto))
        );
    }

    #[cfg(all(windows, target_arch = "x86_64"))]
    #[test]
    fn pipeline_is_explicit_and_compat_still_owns_device_choice() {
        let mut a = os(&["--backend=native", "--scene-replay", "scene.jsonl"]);
        assert_eq!(
            parse(&mut a, Some("dx12")),
            Ok(Some(GraphicsBackend::NativePipeline))
        );
        assert_eq!(a, os(&["--scene-replay", "scene.jsonl"]));
        assert_eq!(
            parse_backend(&os(&["--compat"]), Some("native")),
            Ok(Some(GraphicsBackend::Auto))
        );
        assert!(parse_backend(&os(&["--frame-bench"]), Some("native")).is_err());
        assert_eq!(
            parse_backend(
                &os(&["--scene-replay", "frames", "--snapshot", "view.png"]),
                Some("vulkan")
            ),
            Ok(Some(GraphicsBackend::Vulkan))
        );
    }

    #[test]
    fn no_override_uses_saved_window_preference() {
        assert_eq!(parse_backend(&[], None), Ok(None));
        assert_eq!(parse_backend(&[], Some("")), Ok(None));
        assert_eq!(parse_backend(&os(&["--smoke"]), None), Ok(None));
    }

    #[test]
    fn backend_parses_cli_and_env() {
        assert_eq!(
            parse_backend(&os(&["--backend=metal"]), None),
            Ok(Some(GraphicsBackend::NativeMetal))
        );
        assert_eq!(
            parse_backend(&os(&["--backend", "wgpu"]), Some("metal")),
            Ok(Some(GraphicsBackend::Auto))
        );
        assert_eq!(
            parse_backend(&os(&["--backend", "METAL"]), None),
            Ok(Some(GraphicsBackend::NativeMetal))
        );
        assert_eq!(
            parse_backend(&[], Some("metal")),
            Ok(Some(GraphicsBackend::NativeMetal))
        );
    }

    #[test]
    fn backend_rejects_invalid_or_missing_values() {
        for (flag, kind) in [
            ("--backend=vulkan", GraphicsBackend::Vulkan),
            ("--backend=dx12", GraphicsBackend::Dx12),
        ] {
            let parsed = parse_backend(&os(&[flag]), Some("metal"));
            if cfg!(windows) {
                assert_eq!(parsed, Ok(Some(kind)));
            } else {
                assert!(parsed.is_err());
            }
        }
        assert_eq!(
            parse_backend(&os(&["--backend=auto"]), Some("metal")),
            Ok(Some(GraphicsBackend::Auto))
        );
        assert!(parse_backend(&os(&["--backend=dx12", "--audit"]), None).is_err());
        assert!(parse_backend(&os(&["--backend"]), None).is_err());
        assert!(parse_backend(&[], Some("unknown")).is_err());
    }
}
