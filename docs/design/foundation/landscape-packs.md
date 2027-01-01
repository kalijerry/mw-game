# 山海大陆地形包 v1

## 选择地表

建档目录里的“山海大陆”使用经典方块，“平缓山海”在缓坡上使用八分格表层，“素岩山海”只保留基础岩土与水体。对应的独服标识依次为 `ranges:presets/grand`、`ranges:presets/grand_smooth`、`ranges:presets/grand_basic`。

外部预设可声明 `surface_mode`（`classic`、`smooth` 或 `basic`，默认 `classic`）及 `settlements`（是否启用聚落，默认关闭）。旧快照省略这些字段，建档后切换数据包不会更改已选模式。

预设字段 `ecology_version` 默认 0，保留原有树木、植被与地下资源分布。新建的“山海大陆”和“平缓山海”填 1，按当地降雨、水位、树冠和海拔选择生态。素岩模式不种植林木。

## 加一个预设

[山海大陆](../../../crates/mw-worldgen/data/ranges/)是内置包，[潮汐石林](../../../examples/worldgen/tide/)是可直接复制的外置包。把整个 `tide` 文件夹放到 `worldgen/` 下。若设置了 `MW_SAVE_DIR`，就在该目录下找 `worldgen/`，否则从运行目录找。也可以设置 `MW_WORLDGEN_PACKS` 直接指定所有包的父目录。目录缺失时仍有内置包。

复制 `tide/worldgen_overrides/presets/bay.json` 为同目录的 `shoal.json`，改名和海面，保留已有大陆引用。例如

```json
{
  "version": 1,
  "name": "远岸浅滩",
  "description": "海面退去，砂岩台地从浅湾升起。",
  "sea": 48,
  "continents": [{"id": "tide:continents/isle", "weight": 1}]
}
```

下次读取目录会增加 `tide:presets/shoal`。也可以新增一份仅含预设的包，引用内置大陆。以下两个文件组成一个完整示例。

`cliffs/pack.txt`

```text
id = cliffs
format_version = 1
categories = worldgen_overrides
depends = ranges
```

`cliffs/worldgen_overrides/presets/bays.json`

```json
{
  "version": 1,
  "name": "群岭深湾",
  "continents": [
    {"id": "ranges:continents/inlet", "weight": 3},
    {"id": "ranges:continents/crest", "weight": 1}
  ]
}
```

## 目录、标识与依赖

沿用数据包清单。每包一个 `pack.txt`，必填 `id`、`format_version = 1`，声明 `categories = worldgen_overrides`。可选 `description` 为空串、`enabled` 默认为 `true`、`depends` 默认为空。同一清单内的多个依赖用逗号分开。跨包直接引用的目标包必须在本包 `depends` 内，先加载依赖，拒绝重复包名、缺失或禁用的依赖和环路。内置包已占用 `ranges`。

标识由清单中的包 ID、冒号和相对 `worldgen_overrides/` 的路径拼成，路径去掉末尾 `.json`，按 `/` 分段。例如 `ranges:presets/grand`。包 ID 允许 `[a-z0-9_-]`，1 至 64 字节。路径各段可额外使用点，不能是空段、单点或双点。完整标识最长 128 字节。引用使用完整标识。不同包可使用相同的相对路径。每个标识只定义一次，文件内字段不能重复。

外置包在运行时按文件发现。内置包由构建过程自动收集原文，与外置包使用同一份 JSON 规则。目录只接受普通文件和目录，资源为 UTF-8 编码的 JSON 对象。包只能选择已支持的算法，不执行代码。

## 四种文件

每种文件必填整数 `version = 1`。下面未标默认值的字段全部必填。所有数值为整数且包含上下界。拒绝未声明字段和错误类型。

| 子目录 | 字段 | 范围或含义 |
| --- | --- | --- |
| `presets/` | `name` | 显示名，1 至 32 字符，不全为空白 |
| | `description` | 建档简介，最多 128 字符，默认空串。名称与简介都不能包含控制字符 |
| | `sea` | 海面世界高度，32 至 128 格，默认 62 |
| | `hydrology_version` | 水系算法，默认 0 恢复旧地形。1 启用单向下切、湖底与补水面分离插值和近水噪声衰减。内置新档使用 1 |
| | `coast_warp` | 水平扭曲强度，0 至 100，默认 0。内置山海大陆为 90。省略或填 0 保持旧快照字节、摘要和坐标不变 |
| | `continents` | 1 至 16 项数组，每项包含大陆配方标识 `id` 与相对选择权重 `weight`（1 至 1,000,000）。同一标识不能重复，数组顺序参与选择 |
| `continents/` | `shape` | 高山脊 `alpine`、冰蚀峡湾 `fjord` 或岩溶石林 `karst` |
| | `size` | 大陆直径，1,024 至 32,768 格 |
| | `relief` | 地表起伏，64 至 2,048 格 |
| | `spacing` | 山脊平均间距，64 至 4,096 格 |
| | `erosion` | 侵蚀强度，0 至 100% |
| | `biome` | 生态规则标识 |
| `biomes/` | `rain` | 降水强度，0 至 100% |
| | `snow_line` | 雪线相对海面高度，0 至 2,048 格 |
| | `vegetation` | 植被密度，0 至 100% |
| | `palette` | 方块调色板标识 |
| `palettes/` | `surface` | 表土注册名，可选 `base:grass`、`base:dirt`、`base:sand`、`base:red_sand`、`base:gravel` |
| | `rock` | 岩层注册名，可选 `base:stone`、`base:deep_stone`、`base:limestone`、`base:sandstone`、`base:moss_stone` |

## 内存与重载

- 单文件上限 64 KiB，一批地形资源原文上限 8 MiB。网格为固定 97 × 97 节点，尺寸参数只调采样尺度。按每节点 32 字节、每种大陆保留一张网格估算，16 项上限是 4,817,408 字节，未计临时运算和索引。不能在包里调整网格分辨率。
- 明确按调色板、生态、大陆、预设依次解析，连同未引用的资源一起校验。宿主用 `DataPackStore` 整批提交，成功才更新快照、摘要、可用预设和代次。出错时保留原目录，定位消息给出清单或者包名、相对路径及失败原因。内置预设优先展示，其余按标识排序。
- 选定的预设可以通过 `Definition::encode` 保存为紧凑 UTF-8 JSON，其中含版本、全部展开的参数以及资源和方块注册名。摘要取固定字段顺序编码的 64 位 FNV-1a 值，文件发现顺序与原文空白不影响它。重载只改变新建世界可选的定义，已有世界从快照还原，不需原包仍在目录里。

## 验收

在仓库根执行

```text
cargo test --locked --manifest-path network/Cargo.toml --test worldgen_pack
cargo test --locked -p mw-cheats --test datapack_reload
```

第一条覆盖两套样例、建档列表、逆序装入、修改参数、移除文件和失败回滚。第二条复核通用数据包重载规则。

## 建档、开服和迁移

单机从新建世界的地形列表选择「山海大陆」或已安装的预设。选择后若包发生变化，需要刷新并重新选择，服务端会核对标识和摘要。空岛与固定地图不接受地形包。

独立服务端可在首次创建世界前向 `server.txt` 添加以下设置。留空保留默认地形。使用外置样例时可将值换成 `tide:presets/bay`，并让 `MW_WORLDGEN_PACKS` 指向含有 `tide` 目录的父目录。

```text
landscape = ranges:presets/grand
```

建档时保存种子、生成器版本、预设 ID、展开全部引用的 JSON 及内容摘要。重开时只读存档快照，修改配置、更新或移除地形包均不会改变旧世界。缺快照、版本不支持或摘要不符时须恢复有效的存档备份。原有默认预设沿用历史取值规则。

开启 `share_seed` 时，支持地形包的客户端收到生成器版本、种子、摘要和不超过 64 KiB 的快照，校验成功后才可重建远景。关闭后不下发种子和配方。默认和超平坦世界的进服字段编码保持不变。

使用 `cargo test --locked --manifest-path network/Cargo.toml --test continent_restore --test preset_spawn` 核对本地与独立服务器的建档、联机和续生成。
