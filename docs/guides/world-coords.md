# 世界格子坐标的写法

[协作约定](../../CONTRIBUTING.md) · [协作指南](collaboration.md) · [架构](../../ARCHITECTURE.md)

世界坐标的类型是 `Coord`（`mw-coord`）。默认是 32 位，打开特性 `wide` 是 64 位，水平可到 1000 亿格。默认值翻转之前，**两种宽度都要能编译**。

本机平常只编 32 位，这时 `Coord` 就是 `i32`，写死 `i32` 也不报错。PR 的基本检查、主干合入后的检查和 `tools/premerge.py --full` 会再按 64 位编一遍，写死的地方会报 ``expected `i64`, found `i32` ``。

## 怎么写

| 场合 | 写法 | 不要写 |
| --- | --- | --- |
| 存世界坐标的字段、键、参数、返回值 | `Coord`、`[Coord; 3]`、`BlockPos` | `i32`、`[i32; 3]` |
| 位置加偏移 | `pos.offset([dx, dy, dz])` | `BlockPos::new(pos.x + dx, …)`（`dx` 是 `i32` 时） |
| 单根轴加偏移 | `pos.x + coord(dx)` | `pos.x + dx` |
| 两个位置相减 | `delta(a.x, b.x)`，得 `i32` | `(a.x - b.x) as i32` |
| 循环下标转坐标 | `i as Coord` | `i as i32` |
| 浮点位置取格 | `mw_player::cell_at(p)`，或 `x.floor() as Coord` | `x.floor() as i32` |
| 参与散列、随机 | `hash_bits(v)` | `v as u32` |
| 哨兵和边界 | `Coord::MIN`、`HORIZONTAL_LIMIT` | `i32::MIN`、`i32::MAX` |
| 存盘和发网络 | `mw_world::put_pos`、`take_pos`，或 `mw-save` 的 `pos`、`coord` | 自己写小端 `i32` |

朝向、半径、速度、蓝图和造型里的相对偏移、区块内的局部坐标照旧用 `i32`。

测试、示例和试玩场景一样要遵守，它们最容易漏。例如在玩家脚边找方块：

```rust
// 64 位下编不过：dx 是 i32，feet.x 是 Coord。
let at = BlockPos::new(feet.x + dx, feet.y + dy, feet.z + dz);
// 两种宽度都能编。
let at = feet.offset([dx, dy, dz]);
```

接线包（`mw-mod-*`）从 `mw_world` 或 `mw_runtime` 引入这些名字，不直接依赖 `mw-coord`。

## 推送前自查

在包所在的工作区目录里跑，把 `包名` 换成自己改的包：

```bash
cargo check -p mw-coord -p 包名 --features mw-coord/wide --all-targets   # 根工作区
cargo check -p mw-stream -p 包名 --features mw-coord/wide --all-targets  # client 目录
cargo check --features mw-coord/wide --all-targets                       # network 目录
```

多带一个包是因为特性只能由直接依赖 `mw-coord` 的包传进去。

要查的包由 `tools/ci/basic.py` 按依赖关系算出：直接或间接依赖 `mw-coord` 的都查，新包不用登记。
