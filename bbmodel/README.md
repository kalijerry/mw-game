# 机器造型工程库

下载 [rigs.zip](rigs.zip) 并解压，用支持 5.0 通用模型的建模软件打开其中的 `.bbmodel`。每份工程都内嵌贴图，无需另配材质包。

在 [造型索引](index.csv) 里搜中文名、方块键或造型名，按「压缩包」和「包内路径」取文件。例如搜「合金炉 T3」或 `alloyer_t3`，打开 `rigs.zip` 里的 `early/alloy_foundry.bbmodel`。一份工程可能供多个方块使用，中文名与方块键按相同顺序列出。

## 收录范围

本批关联 #5896。只使用仓库的 [机器造型工具](../tools/rig_model.py)。文件放在独立分支 `art/bbmodel-library`，游戏不会加载这里的压缩包。请保留原文件名，仅把实际修改过、通过检查的单件按 [美术原稿说明](../art/README.md) 交付。不要把整包解压进 `art/`。

| 类别 | 导出 | 回读通过 | 待复核 |
| --- | ---: | ---: | ---: |
| 821 个方块共用的造型 | 791 | 790 | 1 |
| 客户端单独放置的部件 | 32 | 32 | 0 |
| 仅在脚本中登记的样件 | 29 | 28 | 1 |
| 合计 | 852 | 850 | 2 |

前两行覆盖[默认包全部 98 份造型清单](../assets/packs/default/models/rigs)中的 823 个条目。第三行可供编辑参考，未在默认包中登记。索引给出每件的脚本、默认包清单、部件数、动画数、贴图名和工程文件 SHA-256。共 603 份工程带动画。

[贴图索引](textures.csv) 记录 9,264 次内嵌引用涉及的 52 种 16×16 PNG。51 种与默认包同名文件逐像素一致。`rig_void.png` 仅用于两个脚本样件，由 [材质脚本](../tools/pack_rig_tiles.py) 生成，两份工程内的 PNG 相同。工具按面指定材质，游戏按自身规则铺贴图，长面在编辑器里的拉伸效果可能不同。

[军舰样稿索引](samples.csv) 单列 29 个样稿名，均未批量导出。9 份[已有原稿](../art/ships)保留原位，另 20 个只登记脚本来源。造船厂设备归在 `ship/`。

本批只覆盖机器造型及其内嵌贴图。普通方块和带部件的方块、多方块建筑、生物与人物、手持模型、物品图标和独立二维素材等类别等待对应工具。未另转默认包的 32、64 档及 `modern`、`relief` 的 256 档贴图。

## 两份待复核工程

[review.zip](review.zip) 单独收录以下原始导出结果。两件均可解包，回读检查提示静止部件超出占地，修正前请勿用来覆盖原稿。索引保留了完整错误信息。

| 包内路径 | 对应内容 | 越界位置 |
| --- | --- | --- |
| `substation/accumulator_rack.bbmodel` | 三级储能柜 T3 | 占地 3×2×1 格，部件最小 Z 为 −1.4 |
| `works/works_stairs.bbmodel` | 楼梯样件 | 占地 4×3×2 格，部件最小 Y 为 −1 |

## 复现导出和检查

在仓库根目录运行。导出基线为 `953e8210267f667958fa56a0b976a329727cc429ff4271401811e2536c8969a3`，使用 Python 3.10.11 和 Pillow 12.3.0。输出目录指定在 `target/`，避免覆盖美术原稿。

```powershell
py -3.10 -B tools/rig_model.py export alloy_foundry target/bb-export/early
```

按索引批量导出时使用同一条命令，保留主题目录。建议使用空的输出目录。

```powershell
$models = Import-Csv -Encoding UTF8 bbmodel/index.csv
foreach ($row in $models) {
    $folder = Split-Path -Parent (Join-Path target/bb-export $row.包内路径)
    py -3.10 -B tools/rig_model.py export $row.造型名 $folder
    if ($LASTEXITCODE -ne 0) { throw $row.造型名 }
}
```

索引的回读结果采用 #5895 已合入的提交 `83856222fdd118b528b75fb40750068afa797b1e7fa897999df5d0edbd69a6fe`。旧基线会将一些斜件和圆柱也判为越界。可从本地已有的合入提交取出工具与原稿到临时目录，保持当前分支不变。

```powershell
git archive --format=zip --output=target/rig-check.zip 83856222f tools art
py -3.10 -B -m zipfile -e target/rig-check.zip target/rig-check
foreach ($row in $models) {
    $file = Join-Path target/bb-export $row.包内路径
    py -3.10 -B target/rig-check/tools/rig_model.py check $file
    if ($LASTEXITCODE -ne 0) { Write-Warning $row.造型名 }
}
```

本批检查覆盖工具回读、内嵌 PNG、材质引用、压缩包完整性和逐件文件校验。未逐一在图形界面打开或在游戏中渲染。

| 文件 | SHA-256 |
| --- | --- |
| `rigs.zip` | `5776da81df00ceed8f255ef2b25b0ad45b6a41f91d861e9fd6e25a0046649310` |
| `review.zip` | `66c2208ef4e23528ddbf2055f061a17a49eeca5da5b30bcfc14b500b6bcd647b` |
