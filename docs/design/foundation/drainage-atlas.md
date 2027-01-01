# 山海大陆的离线图集与回归检查

从仓库根目录运行。图集直接调用世界生成器，不启动窗口，也不接触已有存档。以下两次使用同一种子和采样窗口。第一次绘制内置大陆，第二次从上次的展开快照出发，降低峡湾的降水量和雪线。

```sh
cargo run --locked -p mw-seed-preview --bin range-atlas -- --seed 42 --side 800 --step 10 --out atlas
cargo run --locked -p mw-seed-preview --bin range-atlas -- --seed 42 --side 800 --step 10 --input atlas/definition.json --recipe ranges:continents/inlet --rain 40 --snow-line 180 --out trial
```

打开各目录中的 `index.html` 并排比较，或直接看四张 PNG。输出目录可自选，同名文件会覆盖。浏览器版瓦片接口仍可单独构建。多轮试验可先用 `cargo build --release -p mw-seed-preview` 构建，再直接执行 `range-atlas`。

| 图层 | 读法 |
| --- | --- |
| altitude.png | 西北斜光照亮坡面，绿、黄褐、灰白依次表示低地、山地和高峰。深蓝表示深海。 |
| water.png | 深蓝为海，亮蓝为河，青色为湖。每个像素是一个采样点，窄河可能在大步长下缺段。 |
| biomes.png | 由游戏地表取样返回群系。图例列出当前窗口的旱地群系，百分比以全部采样点为分母。 |
| snow.png | 白色为积雪，浅青为冰面。水下床高不用来判断雪线。 |

## 复查窄河与岸线

默认绘制 `ranges:presets/grand`。也可用 `--preset ranges:presets/grand_smooth` 或 `--preset ranges:presets/grand_basic` 切换内置预设。`--preset` 和 `--input` 任选一项。图集显示地貌基底与表层覆盖，薄层的八分之一格厚度、树冠和聚落不单独绘制。

```sh
cargo run --locked -p mw-seed-preview --bin range-atlas -- --seed -12345 --x -6240 --z 848 --side 256 --step 1 --out bend
cargo run --locked -p mw-seed-preview --bin range-atlas -- --seed -12345 --x 440 --z 71 --side 128 --step 1 --size 1024 --warp 0 --out rim
```

`--x` 和 `--z` 指定中心的世界格坐标。向右为正 X，向下为正 Z。每边 `--side` 取 64 至 1536 像素，`--step` 取 1 至 64 格。像素坐标从 0 开始，边长为偶数时中心在第 `side / 2` 列、行。调参可用 `--sea`、`--warp`、`--size`、`--spacing`、`--relief`、`--snow-line`、`--rain`、`--erosion`、`--vegetation`。海面和扭曲作用于整个世界，其余参数默认作用于全部大陆，提供 `--recipe` 可限制到单项。范围与[地形包](landscape-packs.md)一致。`--input` 读取展开的快照，含全部引用和生成版本。

`summary.csv` 记录种子、窗口、配方摘要和以下指标。复测时同时保留统计表与 `definition.json`。

- `peak, x, z` 记录取样的最高床面及坐标。`water_pct` 为含冰水体百分比，`ocean, lake, river, snow, ice` 均为采样点计数。`vegetation_sum` 为旱地各列植被密度百分值之和。
- `links, broken` 仅检查中心所在大陆的完整 97 × 97 流向图。汇流量达到 1000 的陆上流段中，越界、跨过邻格、下游水头未下降、溢流面上升或汇流量减小均记为断流。
- `isolated` 为实际四邻无水的河格数，`raised_banks` 为切槽后地面高于原始床面的格数。`leaks` 统计比湖面低的相邻干岸边，`curtains` 统计相邻水面低于该湖面超过一格的边。即便图幅采样稀疏，邻接检查也总是走一格。这些数字只适用于窗口采样点。

## 生成器的自动回归

`crates/mw-worldgen/tests/` 下有四组集成测试。

- `continent_drainage` 在九个种子上比较有无侵蚀的同一大陆，逐条追踪主支流至湖或海。每格水头有 16384 个定点单位，整数水位可以持平，水头必须下降。另从海边按床高向内淹没，分别用各湖的溢流高度及其下一格检验对应的连通域。
- `continent_hydrology` 在完整小大陆、两个泄漏口和曲岸河湾逐格核验下切、湖底和补水掩码、四邻实体岸线、河格连通与近水噪声衰减，同时要求内陆保留原有细节。
- `continent_budget` 在独立进程统计堆分配，检查建档定义和标题概览路径没有生成大陆格网。连续跨越 48 个远距地点并生成区块，限制 16 片格网缓存、预热后增量和 1 GiB 峰值。统计范围为世界生成进程的分配器请求，未计桌面渲染、系统保留页和线程栈。
- `continent_golden` 用种子 42。旧世界 `frozen` 以提交 `4c3e4a8f2` 为基准，独立保存当时的展开快照，覆盖扭曲和未扭曲海岸以及六种既有预设。新世界 `new_worlds` 分别验证经典、平缓和基础三种地表。覆盖世界生成器自身的阶段，宿主额外安装的聚落由宿主验证。

### 如何独立核验指纹

参考路径逐阶段写入独立的 4096 格线性数组，跳过区块存储、列缓存与批量派发。局部格 `(x, y, z)` 的索引为 `i = x + 16z + 256y`。先核查基准坐标的地貌、地表、方块名称与数量。设 `a[i]` 为该格的注册编号，独立按位权求和得到区块指纹。

```text
sum((a[i] + 1) × 1099511628211^(4095 - i), i = 0..4095) mod 2^64
```

测试中用逐格乘加检验参考数组指纹，再用全新生成器逐格比对单线程和二、三线程的正序、逆序、打乱与重复请求。修改规则前保留旧版真值，分开审查新旧快照开关和新样本的方块构成。指纹失败时先定位具体的阶段和坐标，禁止把失败输出直接抄成期望值。
