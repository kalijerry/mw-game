//! 从 `launch` 拆出：`launch`、`list_targets`、`select` 等。

use super::*;

impl Drop for Manager {
    fn drop(&mut self) {
        self.shutdown_all();
    }
}

impl Manager {
    /// 启动无头、桌面代理实例或独立服务端，校验参数并等待就绪。
    pub fn launch(&mut self, args: &Value) -> Result<Value, String> {
        let kind = args["target"]
            .as_str()
            .ok_or("缺少 target 参数（headless、desktop 或 server）")?;
        let opts = validate_launch_opts(kind, args)?;
        self.allow_think_pause = opts.allows_think_pause();
        if let Some(dir) = &opts.evidence_dir {
            self.evidence_dir = Some(dir.clone());
        }
        if let Some(edge) = opts.max_shot_edge {
            self.max_shot_edge = Some(edge);
        }
        self.counter += 1;
        if kind == "server" {
            let (srv, info) = server::launch_server_temp(self.counter, args)?;
            self.servers.push(srv);
            return Ok(info);
        }
        let timeout = Duration::from_secs(LAUNCH_WAIT_SECS);
        let (dir, child, ep) = spawn_and_wait(kind, self.counter, args, &opts, timeout)?;
        let pid = child.id();
        self.targets.push(ManagedTarget {
            dir: dir.clone(),
            kind: kind.to_string(),
            child,
        });
        self.current = Some(dir.clone());
        let tool_names: Vec<String> = self
            .dynamic_tools()
            .into_iter()
            .map(|t| t.mcp_name)
            .collect();
        Ok(json!({
            "ok": true,
            "target": kind,
            "dir": dir,
            "pid": pid,
            "addr": ep.addr,
            "kind": ep.kind,
            "control": ep.control,
            "profile": ep.profile,
            "clock": opts.clock.map(LaunchOpts::clock_str),
            "backend": opts.backend.map(|b| b.as_str()),
            "tools": tool_names,
        }))
    }

    /// 列出已启动和默认目录里发现的目标。
    pub fn list_targets(&mut self) -> Value {
        self.prune_exited();
        let active = self.active_dir();
        targets::format_target_list(&self.targets, &self.servers, active.as_deref())
    }

    /// 切换当前目标目录。
    pub fn select(&mut self, args: &Value) -> Result<Value, String> {
        let dir = PathBuf::from(args["dir"].as_str().ok_or("缺少 dir 参数")?);
        let ep = client::discover_at(&dir)?;
        self.current = Some(dir.clone());
        let tool_names: Vec<String> = self
            .dynamic_tools()
            .into_iter()
            .map(|t| t.mcp_name)
            .collect();
        Ok(json!({
            "ok": true,
            "dir": dir,
            "addr": ep.addr,
            "kind": ep.kind,
            "pid": ep.pid,
            "control": ep.control,
            "profile": ep.profile,
            "tools": tool_names,
        }))
    }

    /// 停止目标进程：先发 `agent.quit`，等待片刻后仍未退出再强制结束。
    pub fn stop(&mut self, args: &Value) -> Result<Value, String> {
        self.prune_exited();
        let spec = args.get("target").and_then(Value::as_str);
        if let Some(res) = server::try_stop(&mut self.servers, spec) {
            return res;
        }
        let dir = targets::resolve_stop_target(&self.targets, self.current.as_deref(), spec)?;
        let (quit_reply, killed) = targets::stop_managed_target(&mut self.targets, &dir);
        if self.current.as_deref() == Some(dir.as_path()) {
            self.current = None;
            self.clear_cache();
        }
        Ok(json!({"ok": true, "stopped": dir, "quit_reply": quit_reply, "killed": killed}))
    }

    /// 结束所有由本进程拉起的子进程，在 stdin 关闭或对象析构时调用。
    pub fn shutdown_all(&mut self) {
        targets::shutdown_targets(&mut self.targets, &mut self.servers);
        self.current = None;
        self.clear_cache();
    }

    pub(super) fn clear_cache(&mut self) {
        self.cached_tools.clear();
        self.cached_for = None;
    }

    pub(super) fn prune_exited(&mut self) {
        self.targets
            .retain_mut(|t| matches!(t.child.try_wait(), Ok(None)));
        server::prune_exited(&mut self.servers);
    }
}
