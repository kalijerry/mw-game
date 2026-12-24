//! 从 `process` 拆出：`wait_for_agent_ready`、`wait_or_kill`、`spawn_and_wait`。

use super::*;

/// 等待宿主主循环就绪（能应答 `agent.state`）；桌面端另跑几帧以完成首帧呈现。
pub(crate) fn wait_for_agent_ready(
    dir: &Path,
    kind: &str,
    child: &mut Child,
    timeout: Duration,
) -> Result<(), String> {
    let deadline = Instant::now() + timeout;
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            return Err(format!("子进程提前退出（状态 {status}），主循环未就绪"));
        }
        let rem = deadline.saturating_duration_since(Instant::now());
        if rem.is_zero() {
            return Err(format!(
                "等待 {} 秒仍未收到 {kind} 主循环的 agent.state 应答",
                timeout.as_secs()
            ));
        }
        let probe_timeout = rem.min(Duration::from_secs(5));
        if let Ok(reply) = client::ask_at(dir, json!({"cmd": "agent.state"}), probe_timeout) {
            if reply["ok"] != json!(false) {
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    if kind == "desktop" {
        let rem = deadline
            .saturating_duration_since(Instant::now())
            .max(Duration::from_secs(1));
        let _ = client::ask_at(
            dir,
            json!({"cmd": "agent.frames", "n": 3}),
            rem.min(Duration::from_secs(10)),
        );
    }
    Ok(())
}

/// 在宽限期内等待子进程自行退出；超时则强制结束并回收。返回是否执行了强制结束。
pub(crate) fn wait_or_kill(child: &mut Child, grace: Duration) -> bool {
    let deadline = Instant::now() + grace;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return false,
            Ok(None) => {}
            Err(_) => return false,
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// 分配临时探针目录、拉起代理子进程并等待 `endpoint.json` 与主循环就绪。
pub(crate) fn spawn_and_wait(
    kind: &str,
    counter: u64,
    args: &Value,
    opts: &LaunchOpts,
    timeout: Duration,
) -> Result<(PathBuf, Child, client::Endpoint), String> {
    let bin = find_binary(kind)?;
    let dir = std::env::temp_dir()
        .join("mw-probe")
        .join(format!("agent-{}-{counter}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建探针目录失败：{e}"))?;
    let mut child = build_command(&bin, kind, &dir, args, opts)
        .spawn()
        .map_err(|e| format!("启动 {} 失败：{e}", bin.display()))?;
    match wait_for_endpoint(&dir, &mut child, timeout)
        .and_then(|ep| wait_for_agent_ready(&dir, kind, &mut child, timeout).map(|()| ep))
    {
        Ok(ep) => Ok((dir, child, ep)),
        Err(e) => {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_dir_all(&dir);
            Err(e)
        }
    }
}
