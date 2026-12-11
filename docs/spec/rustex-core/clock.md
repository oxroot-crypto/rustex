# 可注入时钟（clock）形式化契约

> 状态：已生效
> 模块路径：`crates/rustex-core/src/clock.rs`
> 最后更新：2026-12-11
> 风险等级：一般（判定依据：无状态机、无 I/O、无持久化；作为日志等模块的时间来源，仅要求线程安全、可注入与确定性。时间溢出与系统时钟回拨边界按强制项处理）

## 1. 范围与职责

负责：

- [`Clock`](crate::clock::Clock) trait：统一的 Unix 毫秒时间源接口。
- [`SystemClock`](crate::clock::SystemClock)：基于 [`std::time::SystemTime`] 的真实时钟。
- [`FixedClock`](crate::clock::FixedClock)：返回固定时间戳的确定性时钟，供测试与
  可复现输出使用。
- `Arc<C>` 的 `Clock` 转发实现，便于在多个组件之间共享同一时间源。

不负责：

- 单调时钟、超时、定时器、时间区间测量。
- 时区转换与人类可读格式化（由日志 Sink 负责）。
- 系统时钟校准、NTP、时钟回拨检测。

## 2. 形式化约束矩阵（FC-Matrix）

| 编号 | 类型 | 形式化描述 | 错误语义 / 边界 |
| :--- | :--- | :--- | :--- |
| `FC-PRE-001` | 前置约束 | `Clock` 实现必须为 `Send + Sync`，`now_ms` 可被任意线程并发调用且不得阻塞等待外部 I/O | 编译期 trait 约束 |
| `FC-PRE-002` | 前置约束 | `FixedClock::new` 接受任意 `u64` 毫秒时间戳，包括 `0` 与 `u64::MAX` | 无错误；不得 panic |
| `FC-POST-001` | 后置约束 | `FixedClock::now_ms` 必须逐次返回构造时给定的 `timestamp_ms`；`timestamp_ms` 访问器返回同一值 | 精确相等断言 |
| `FC-POST-002` | 后置约束 | `SystemClock::now_ms` 返回当前 UTC Unix 毫秒：由 `SystemTime::now()` 与 `UNIX_EPOCH` 的差值换算；早于 epoch 的时间返回 `0`；超出 `u64::MAX` 毫秒时饱和为 `u64::MAX` | 时间注入辅助函数边界测试 |
| `FC-POST-003` | 后置约束 | `Clock for Arc<T>` 必须把 `now_ms` 原样转发给 `T`，不得读取其它时间源 | 计数时钟转发测试 |
| `FC-INV-001` | 系统不变量 | 不使用 `unsafe`、不读写全局可变状态、不访问网络或环境变量；实现无内部可变状态 | `unsafe_code = deny` 编译期约束；代码审计 |
| `FC-INV-002` | 系统不变量 | 相同输入（固定时钟）必然返回相同时间戳；时钟实现本身不缓存、不修改时间 | 重复调用相等断言 |
| `FC-ERR-001` | 异常与边界 | 所有时钟操作均不可失败、不得 panic；系统时间异常（早于 epoch、溢出）必须按 `0` / `u64::MAX` 饱和，不得回绕 | 边界测试 |
| `FC-STA-001` | 状态机 | 不适用：时钟是无状态时间源 | — |

## 3. 状态机（如适用）

不适用。

## 4. 追溯矩阵

| 约束编号 | 对应测试 | 验证状态 |
| :--- | :--- | :--- |
| `FC-PRE-001` | `clock_types_are_send_and_sync` | Passed |
| `FC-PRE-002` | `fixed_clock_returns_configured_timestamp` | Passed |
| `FC-POST-001` | `fixed_clock_returns_configured_timestamp` | Passed |
| `FC-POST-002` | `system_time_converts_to_unix_millis`、`pre_epoch_time_maps_to_zero`、`large_duration_saturates_to_u64_max` | Passed |
| `FC-POST-003` | `arc_clock_is_forwarded` | Passed |
| `FC-INV-001` | 代码审计；`unsafe_code = deny` 编译期约束 | Passed |
| `FC-INV-002` | `fixed_clock_returns_configured_timestamp`、`arc_clock_is_forwarded` | Passed |
| `FC-ERR-001` | `pre_epoch_time_maps_to_zero`、`large_duration_saturates_to_u64_max` | Passed |
| `FC-STA-001` | 不适用（无状态机） | N/A |

### 4.1 端到端测试（`crates/rustex-core/tests/clock.rs`）

端到端测试仅通过 `rustex_core::clock` 与 `rustex_core::log` 公共 API 驱动，覆盖固定值边界、`Arc` / trait object 转发、多线程共享以及时钟到日志输出的组合路径。真实系统时间窗口测试为显式规范例外，默认标记 `#[ignore]`，需手动启用。

| 约束编号 | 端到端测试 | 验证角度 |
| :--- | :--- | :--- |
| `FC-PRE-001` | `fixed_clocks_can_be_shared_across_threads`、`clock_trait_objects_are_send_and_sync` | 跨线程共享与编译期线程安全约束 |
| `FC-PRE-002` / `FC-POST-001` | `fixed_clock_returns_exact_boundary_values_deterministically` | `0`、`u64::MAX` 与中间边界；重复调用精确相等 |
| `FC-POST-002` | `system_clock_reports_current_unix_millis_within_measured_window`、`logger_default_clock_uses_real_wall_clock`（均 `#[ignore]`） | 真实系统时间窗口；直接读取与经 `Logger::new` 默认时钟两条路径。按 Rust 规范第 9 节，默认测试集不依赖真实时间，需手动启用 |
| `FC-POST-003` | `arc_and_dyn_clock_forward_calls_exactly_once` | `Arc<T>` 与 `Arc<dyn Clock>` 均精确转发一次 |
| `FC-INV-002` | `injected_clock_is_read_once_per_emitted_record_in_order` | 每条启用记录恰好读取一次，顺序确定且被过滤记录不读取 |
| `FC-ERR-001` | `fixed_clock_u64_max_flows_through_text_and_json_without_panic` | `u64::MAX` 经文本 / JSON 输出不 panic、不回绕 |
| 跨模块 | `fixed_clock_drives_text_and_json_loggers_exactly` | `FixedClock` → `Logger` → 文本 / JSON 全链路 |

### 4.2 变异测试（cargo-mutants）

CI 与配置见 `.github/workflows/mutation.yml` 与 `.cargo/mutants.toml`。当前基线
（2026-12-11，隔离快照 `--in-place`）：

| 范围 | 变异体 | 被杀死 | unviable | 存活 |
| :--- | :--- | :--- | :--- | :--- |
| `clock.rs` | 12 | 12 | 0 | 0 |
| `error.rs` + CLI（共享基础设施，另排除 1 个 timeout 变异） | 44 | 43 | 1 | 0 |

`error.rs` 中 `index += 1` 变为 `index *= 1` 的死循环变异已在配置中显式排除；
其余变异全部由测试杀死。

## 5. 变更记录

| 日期 | 变更内容 | 兼容性 |
| :--- | :--- | :--- |
| 2026-12-11 | 初稿：定义 `Clock`、`SystemClock`、`FixedClock` 与 `Arc` 转发契约 | — |
| 2026-12-11 | 真实系统时间测试改为显式 `#[ignore]` 规范例外；多线程共享测试改用 `FixedClock`，默认测试集不再依赖真实时间 | 非破坏性：测试语义不变 |
| 2026-12-11 | 补充 clock 端到端测试与变异测试基线：12 个 clock 变异体全部被杀死；共享 error/CLI 44 个变异体 0 存活；CI 增量与每周全量自动执行 | 非破坏性：测试与 CI 增强 |
