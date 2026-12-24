# 存档异常场景验收清单

对应 Issue #1781 的六个异常场景。早期记录见 [save-recovery-acceptance.md](../reports/save-recovery-acceptance.md)；本指南补充了后续合入的 `region_v2` / 清单 v4（`Fast64`）格式、跨维度行舱航段（`mw-voyage`）、争抢取货断线以及活跃清单零半写校验等自动化验收测试。

## 场景与测试映射

| 场景 | 新增测试 | 既有互补测试 | 可复现命令 | 本次结果 |
| --- | --- | --- | --- | --- |
| 1 · 自动保存过程中强制结束进程 | [`fault_acceptance::autosave_crash_yields_complete_gen_with_no_torn_active_files`](../../crates/mw-save/tests/fault_acceptance.rs) | [`background_crash`](../../crates/mw-save/tests/background_crash.rs)、[`generations`](../../crates/mw-save/tests/generations.rs)、[`region_bg_delta`](../../crates/mw-save/tests/region_bg_delta/main.rs) | `cargo +1.92.0 test -p mw-save --test fault_acceptance --locked` | 通过（`Tear::Empty` / `Tear::Half` 全步崩溃均无混读、无 `problems()`、活跃文件长度与校验和全部吻合、回收后零 `.tmp` 残留） |
| 2 · 更新游戏版本后读旧档或新档 | [`fault_acceptance_recovery::older_v2_manifest_upgrades_to_v4_and_newer_refuses_untouched`](../../crates/mw-save/tests/fault_acceptance_recovery.rs) | [`refuse_newer`](../../crates/mw-save/tests/refuse_newer.rs)、[`generations_guard`](../../crates/mw-save/tests/generations_guard.rs)、[`legacy_import_fault`](../../crates/mw-save/tests/legacy_import_fault.rs) | `cargo +1.92.0 test -p mw-save --test fault_acceptance_recovery --locked` | 通过（v2 清单 + v1 区域 + `MWST` 状态读档成功并在下次写入升至 v4 `fast64`；v9 清单明确返回 `SaveError::Version(9)` 且原目录逐字节不变） |
| 3 · 停用玩法包再启用 | [`fault_acceptance::disabled_pack_domains_survive_gc_without_cross_contamination`](../../crates/mw-save/tests/fault_acceptance.rs) | [`pack_persistence`](../../crates/mw-runtime/tests/pack_persistence.rs)、[`paged_save`](../../crates/mw-runtime/tests/paged_save.rs) | `cargo +1.92.0 test -p mw-save --test fault_acceptance --locked` | 通过（停用 `pack_a` 期间 `pack_b` 连续提交 3 代触发旧清单回收，重启用后整域、分页键与额外维度域原样保留、零串写） |
| 4 · 跨维度运输（行舱航段）途中保存 | [`save_fault_voyage_pod::cross_dim_pod_save_mid_flight_conserves_cargo_without_loss_or_dup`](../../network/tests/save_fault_voyage_pod.rs) | [`live_voyage_freight`](../../network/tests/live_voyage_freight.rs)、[`contract`](../../crates/mw-mod-gates/tests/contract.rs) | `cargo +1.92.0 test --manifest-path network/Cargo.toml --test save_fault_voyage_pod --locked` | 通过（300 份钨矿在飞途经边界保存与重启，任意时刻满足 `本土箱 + 在途舱 == 300`，到货后再次崩溃重启不重复入库） |
| 5 · 多人同时取货时服务器断开 | [`save_fault_concurrent_take::contested_concurrent_takers_disconnect_preserve_stock_and_receipts`](../../network/tests/save_fault_concurrent_take.rs) | [`live_chests_two_players`](../../network/tests/live_chests_two_players.rs)、[`live_chests_replay`](../../network/tests/live_chests_replay.rs) | `cargo +1.92.0 test --manifest-path network/Cargo.toml --test save_fault_concurrent_take --locked` | 通过（5 个圆石两人同时各取 4 个仅 1 人成功，未做边界存档直接中断并重启两次重发原号，回执一致且 `背包 A + 背包 B + 箱内 == 5`） |
| 6 · 最新一代存档损坏回退 | [`fault_acceptance_recovery::corrupt_newest_v4_generation_falls_back_reports_and_continues`](../../crates/mw-save/tests/fault_acceptance_recovery.rs) | [`generations_guard`](../../crates/mw-save/tests/generations_guard.rs)、[`generations`](../../crates/mw-save/tests/generations.rs) | `cargo +1.92.0 test -p mw-save --test fault_acceptance_recovery --locked` | 通过（v4 清单、状态域、区域截断、元数据四类损坏均自动回退上一代、`problems()` 标出 `第 N 代`、续写跳过坏代；全部代损坏则返回 `SaveError::Corrupt`） |

## 统一复现与静态检查

在仓库根目录执行（工具链固定 `1.92.0`）：

```bash
cargo +1.92.0 test -p mw-save --locked
cargo +1.92.0 test --manifest-path network/Cargo.toml --test save_fault_voyage_pod --locked
cargo +1.92.0 test --manifest-path network/Cargo.toml --test save_fault_concurrent_take --locked
cargo +1.92.0 clippy -p mw-save --all-targets --locked -- -D warnings
python3 -B tools/check_names.py --jobs 8
python3 -B tools/check_structure.py
python3 -B tools/check_doc_links.py
```

验证环境：macOS，Rust `1.92.0`。

## 已知限制

- 崩溃注入使用内存模型 `FaultIo`（`Tear::Empty` / `Tear::Half`）与进程级服务中断，未在真实物理硬件断电条件下压测文件系统日志。
- 独立服务端遇不完整代仍会拒绝启动（`ambiguous save generation`，见 `network/src/authority/service/loader.rs`），以免自动回退后与交接日志失配；单机端自动回退上一完整代并提示。
- `complete()` 在开档阶段对区域与 `.mwd` 补丁文件仅校对长度，完整校验和由后台巡检完成（见 `crates/mw-save/src/generation/store.rs`）。
- 场景 4 验证的是联机服务端跨维度行舱航段边界存档与崩溃重启；桌面端 `client/play` 的货运同样复用 `mw-voyage::freight` 规则，但不包含服务端交接日志。
