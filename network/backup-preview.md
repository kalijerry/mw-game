# 备份轮转预览

服主可在不启动服务的情况下比较备份保留份数与容量额度。`backup-preview` 从标准输入接收一份备份元数据清单，在标准输出返回轮转计划。它只计算清单，不打开世界、读取备份目录或删除任何备份。运行中定时备份使用现有的自动清理设置。

将下面的示例存为 UTF-8 编码的 `backup-inventory.json`。替换额度与记录即可预览其他方案。

```json
{
  "max_count": 2,
  "max_total_bytes": 140,
  "backups": [
    {"id": "pinned", "created_tick": 10, "size_bytes": 50, "pinned": true},
    {"id": "old", "created_tick": 20, "size_bytes": 20},
    {"id": "medium", "created_tick": 30, "size_bytes": 75},
    {"id": "large", "created_tick": 40, "size_bytes": 110}
  ]
}
```

在服务端程序所在目录运行。独立服务端包的程序名为 `mw-server`，从源码编译的程序名为 `mw-network`。

```sh
./mw-server backup-preview < backup-inventory.json
```

Windows 命令提示符中的写法如下。

```bat
mw-server.exe backup-preview < backup-inventory.json
```

- `id` 是唯一且非空的备份标识。`created_tick` 是备份创建时的逻辑游戏刻，`size_bytes` 是备份字节数。省略 `pinned` 时按未钉选处理。
- 钉选备份总会保留并占用份数与容量额度。按最新优先选取预算容许的未钉选备份。同一游戏刻按标识降序评估未钉选备份。
- `keep_ids` 按新到旧列出保留项。`eviction_candidates` 按旧到新列出候选项。`over_max_count` 和 `over_total_bytes` 在候选项中分别表示份数与容量原因。
- `inventory_bytes` 是输入清单的总字节数，`retained_bytes` 是计划保留的总字节数。输出顶层的 `over_max_count` 和 `over_total_bytes` 表示保留结果是否因钉选备份而超额。
- 示例会保留 `medium` 和 `pinned`，占用 125 字节。`old` 因份数额度、`large` 因容量额度列入候选。

## 留存理由与异常

`retention_decisions` 按 `keep_ids` 的顺序解释每个保留项。原因 `pinned` 表示钉选保护，`within_limits` 表示按最新优先评估时有可用份数和容量。此字段与 `eviction_candidates` 均提供机器可读的 `reason` 和便于阅读的 `reason_detail`。

如果服主已经发现备份缺失、内容不完整或损坏，可以在对应记录设置可选的 `reported_issue`，分别填写 `missing`、`incomplete` 或 `corrupt`。例如，已知副本大小为零且缺少 `world.txt` 时填写如下记录。

```json
{"id": "partial", "created_tick": 50, "size_bytes": 0, "pinned": true, "reported_issue": "incomplete"}
```

`inventory_anomalies` 会分别列出 `partial` 的 `zero_bytes` 和 `incomplete`。每条都带有 `id`、`source`、`reason` 和 `reason_detail`。异常按 ID 升序排列，同一 ID 先列零字节，再列服主报告。报告只反映清单，命令不会读取或校验备份文件。

异常记录仍按清单中的份数、字节数和钉选状态参与额度计算。如果上面的 `partial` 是唯一一条记录，计划会因钉选保留它，同时列出两条异常。`recovery_status` 始终为 `not_verified`。即使异常列表为空，恢复能力也需另行验证。
