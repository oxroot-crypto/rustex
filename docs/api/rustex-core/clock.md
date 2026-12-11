# `rustex-core::clock` API 文档

> 模块路径：`crates/rustex-core/src/clock.rs`
> crate：`rustex-core`（版本 `0.1.0`）
> 工具链：Rust `1.95` / edition `2024`
> 形式化契约：[`docs/spec/rustex-core/clock.md`](../../spec/rustex-core/clock.md)
> 状态：与当前实现、单元测试及端到端测试同步

---

## 1. 模块概览

`rustex_core::clock` 提供统一、可注入的 Unix 毫秒时间源。

设计目标：

- 业务代码依赖 trait，而不是直接调用 `SystemTime::now()`。
- 测试与可复现输出可以注入固定时间。
- 多个组件可以共享同一个时钟（`Arc<dyn Clock>`）。
- 时间转换的边界（epoch 之前、溢出）显式定义且不会 panic。

### 1.1 公开 API 一览

| 类型 | 作用 | 关键 trait |
| :--- | :--- | :--- |
| `Clock` | Unix 毫秒时间源接口 | `Send + Sync` |
| `SystemClock` | 基于 `SystemTime::now()` 的真实时钟 | `Debug`、`Clone`、`Copy`、`Default`、`PartialEq`、`Eq` |
| `FixedClock` | 始终返回固定时间戳的时钟 | `Debug`、`Clone`、`Copy`、`PartialEq`、`Eq` |

crate 根 re-export：

```rust
use rustex_core::{Clock, FixedClock, SystemClock};
```

也可使用模块路径：

```rust
use rustex_core::clock::{Clock, FixedClock, SystemClock};
```

### 1.2 不负责的能力

- 单调时钟、超时、定时器、耗时统计。
- 时区转换与人类可读格式化。
- NTP、系统时钟校准、时钟回拨检测。

---

## 2. 快速开始

```rust
use rustex_core::clock::{Clock, FixedClock};

let clock = FixedClock::new(0);
assert_eq!(clock.now_ms(), 0);
```

在日志中使用：

```rust
use std::sync::Arc;

use rustex_core::clock::FixedClock;
use rustex_core::log::{LogConfig, LogFormat, LogLevelFilter};

let clock = Arc::new(FixedClock::new(1_234));
let config = LogConfig::new(LogLevelFilter::Info, LogFormat::Text);
let logger = config.build_logger_with_clock(Vec::new(), clock);

logger.info("demo", "hello")?;
```

输出时间戳为 `1970-01-01T00:00:01.234Z`。

---

## 3. API 参考

## 3.1 `Clock`

```rust
pub trait Clock: Send + Sync {
    fn now_ms(&self) -> u64;
}
```

### 约束

- 实现必须为 `Send + Sync`。
- `now_ms` 可被任意线程并发调用，不得阻塞等待外部 I/O。
- 返回自 1970-01-01T00:00:00Z 起的毫秒数。

### `now_ms`

```rust
fn now_ms(&self) -> u64
```

**返回**

- 当前 Unix 毫秒时间戳。

**错误**

- 该接口不可失败。

### `Arc<C>` 转发

```rust
impl<T: Clock + ?Sized> Clock for Arc<T>
```

`Arc<C>` 直接把 `now_ms` 转发给内部时钟，便于在多个 Logger 或组件之间共享同一时间源。

---

## 3.2 `SystemClock`

```rust
pub struct SystemClock;
```

基于 `SystemTime::now()` 的真实时钟。

### 派生 trait

`Debug`、`Clone`、`Copy`、`Default`、`PartialEq`、`Eq`。

### `SystemClock::now_ms`

```rust
fn now_ms(&self) -> u64
```

**语义**

| 场景 | 返回值 |
| :--- | :--- |
| 正常系统时间 | 当前 Unix 毫秒 |
| 系统时间早于 Unix epoch | `0` |
| 毫秒数超出 `u64::MAX` | `u64::MAX`（饱和） |

**注意**

- 不检测系统时钟回拨；需要单调时间的场景应使用专门时间源。
- 不处理闰秒，与 `SystemTime` 语义一致。

### 示例

```rust
use rustex_core::clock::{Clock, SystemClock};

let now_ms = SystemClock.now_ms();
assert!(now_ms > 0);
```

---

## 3.3 `FixedClock`

```rust
pub struct FixedClock { /* 私有字段 */ }
```

始终返回构造时给定时间戳的确定性时钟，用于测试与可复现输出。

### `FixedClock::new`

```rust
pub const fn new(timestamp_ms: u64) -> Self
```

**参数**

- `timestamp_ms`：固定返回的 Unix 毫秒时间戳，允许 `0` 与 `u64::MAX`。

**返回**

- 固定时钟。

### `FixedClock::timestamp_ms`

```rust
pub const fn timestamp_ms(self) -> u64
```

返回构造时给定的时间戳。

### `Clock` 实现

```rust
fn now_ms(&self) -> u64
```

始终返回 `timestamp_ms`，不修改任何状态。

### 示例

```rust
use rustex_core::clock::{Clock, FixedClock};

let clock = FixedClock::new(1_700_000_000_000);
assert_eq!(clock.now_ms(), 1_700_000_000_000);
assert_eq!(Clock::now_ms(&clock), 1_700_000_000_000);
```

---

## 4. 边界与并发

| 场景 | 行为 |
| :--- | :--- |
| epoch 之前 | `0` |
| 毫秒溢出 | `u64::MAX` |
| 并发调用 | 无共享可变状态，线程安全 |
| 固定时钟重复调用 | 返回值完全一致 |
| 时钟被 `Arc` 共享 | 所有持有者读取同一时间源 |

时钟模块不使用 `unsafe`、不读写全局可变状态、不访问网络或环境变量。

---

## 5. 测试与契约追溯

完整约束矩阵与追溯见
[`docs/spec/rustex-core/clock.md`](../../spec/rustex-core/clock.md)。

主要单元测试：

| 测试 | 覆盖 |
| :--- | :--- |
| `fixed_clock_returns_configured_timestamp` | 固定值、`0`、`u64::MAX` |
| `arc_clock_is_forwarded` | `Arc` 转发与调用计数 |
| `system_time_converts_to_unix_millis` | epoch 与毫秒换算 |
| `pre_epoch_time_maps_to_zero` | epoch 之前饱和为 `0` |
| `large_duration_saturates_to_u64_max` | 毫秒溢出饱和 |
| `clock_types_are_send_and_sync` | 线程安全编译期约束 |

端到端测试（`crates/rustex-core/tests/clock.rs`）：

| 测试 | 覆盖 |
| :--- | :--- |
| `fixed_clock_returns_exact_boundary_values_deterministically` | `0`、`u64::MAX` 与中间边界；重复调用确定性 |
| `system_clock_reports_current_unix_millis_within_measured_window`（`#[ignore]`） | 真实系统时间窗口；显式规范例外，需手动启用 |
| `arc_and_dyn_clock_forward_calls_exactly_once` | `Arc<T>` / `Arc<dyn Clock>` 精确转发 |
| `fixed_clocks_can_be_shared_across_threads` | 多线程共享固定时钟 |
| `injected_clock_is_read_once_per_emitted_record_in_order` | 每条启用记录读取一次、顺序确定 |
| `fixed_clock_drives_text_and_json_loggers_exactly` | 与日志模块组合的文本 / JSON 全链路 |
| `logger_default_clock_uses_real_wall_clock`（`#[ignore]`） | `Logger::new` 默认系统时钟；显式规范例外，需手动启用 |
| `fixed_clock_u64_max_flows_through_text_and_json_without_panic` | `u64::MAX` 输出边界 |
| `clock_trait_objects_are_send_and_sync` | trait object 线程安全约束 |
