# 日志基础设施（log）形式化契约

> 状态：已生效
> 模块路径：`crates/rustex-core/src/log/`
> 依赖模块：`crates/rustex-core/src/clock.rs`（时钟）、`crate::config`（配置加载）
> 最后更新：2026-12-11
> 风险等级：一般（判定依据：模块只处理内存中的日志记录与顺序写入，不涉及资金、安全关键逻辑或持久化状态机；但位于 I/O 边界且会被多线程共享，错误语义、并发安全与资源释放按强制项执行。输出内容可能进入生产日志，控制字符转义与防注入按强制项执行）

## 1. 范围与职责

负责：

- 日志级别 [`LogLevel`](crate::log::LogLevel) 与级别过滤器
  [`LogLevelFilter`](crate::log::LogLevelFilter) 的定义、稳定名称、解析、排序与过滤判定。
- 不可变的日志记录 [`LogRecord`](crate::log::LogRecord)：时间戳（Unix 毫秒）、级别、
  目标与消息。
- 可插拔输出目标 [`LogSink`](crate::log::LogSink)：同步、线程安全、按记录原子写入。
- 内置文本输出 [`TextSink`](crate::log::TextSink)、JSON Lines 输出
  [`JsonSink`](crate::log::JsonSink) 与按配置分派的 [`FormatSink`](crate::log::FormatSink)。
- 日志门面 [`Logger`](crate::log::Logger)：级别过滤、时间注入、便捷级别方法。
- 日志配置 [`LogConfig`](crate::log::LogConfig) 与输出格式
  [`LogFormat`](crate::log::LogFormat)：实现 `serde::Deserialize` 与
  `schemars::JsonSchema`，可直接通过 `crate::config::ConfigSchema::for_type`
  生成 schema，并用 `ConfigLoader` 从内联层、JSON/TOML 文件或环境变量加载。
- 结构化日志错误 [`LogError`](crate::log::LogError) 与稳定错误码
  [`LogErrorCode`](crate::log::LogErrorCode)。

不负责：

- 全局日志单例、跨 crate 宏、`log` / `tracing` 生态桥接。
- 日志文件轮转、保留策略、压缩、异步队列、采样、限流。
- 结构化字段（键值对）、span / 分布式追踪上下文。
- 日志脱敏；调用方必须在构造 `LogRecord` 前完成敏感信息处理。
- 时间戳的人类时区转换；内置输出固定使用 UTC。

## 2. 形式化约束矩阵（FC-Matrix）

| 编号 | 类型 | 形式化描述 | 错误语义 / 边界 |
| :--- | :--- | :--- | :--- |
| `FC-PRE-001` | 前置约束 | `LogLevel` 的解析输入必须在去除首尾空白后按 ASCII 大小写不敏感匹配 `trace` / `debug` / `info` / `warn` / `error`；`LogLevelFilter` 额外接受 `off`。不得接受别名、空串或任意其它文本 | 解析失败返回 `ParseLogLevelError`，携带被拒绝的原文与期望值列表；不得 panic |
| `FC-PRE-002` | 前置约束 | 内置 Sink 的写入目标必须实现 `std::io::Write + Send`；`LogSink` 实现必须为 `Send + Sync`，且 `emit` 不得持有借用记录跨越调用边界 | 编译期 trait 约束；违反无法通过编译 |
| `FC-PRE-003` | 前置约束 | `LogConfig` 仅包含 `level` 与 `format` 两个可选字段，缺省值分别为 `info` 与 `text`；反序列化只接受稳定小写名称，未知字段必须拒绝。经 `ConfigLoader` 加载时由配置模块统一执行 schema 校验与错误码 | 反序列化失败由 `serde` / `ConfigLoader` 返回 `ConfigError`；模块不得静默忽略未知字段或非法枚举值 |
| `FC-POST-001` | 后置约束 | `LogLevel::as_str` 与 `Display` 必须逐字节返回小写稳定名；`severity` 必须满足 `Trace < Debug < Info < Warn < Error`；`FromStr` 与 `as_str` 在合法输入上互为逆运算；`LogLevel::ALL` 必须按严重级别升序排列 | 字符串相等断言；变异测试可证伪 |
| `FC-POST-002` | 后置约束 | `LogLevelFilter::allows(level)` 当且仅当过滤器为 `Off` 时返回 `false`；否则当且仅当 `level.severity() >= filter.level().severity()` 返回 `true`。`LogLevelFilter::from_level` 与其逆映射 `level()` 必须一致 | 6 × 5 全矩阵测试 |
| `FC-POST-003` | 后置约束 | `Logger::log_at` / `log_record` 对被过滤的记录必须不调用 Sink 并返回 `Ok(())`；对启用记录必须恰好调用 Sink 一次并把原始记录（时间戳、级别、目标、消息）原样传入；Sink 返回的错误必须原样向上传播，不得被包装成成功 | 计数 Sink + 内容捕获 Sink |
| `FC-POST-004` | 后置约束 | `Logger::log` 在记录被过滤时不得读取时钟；记录启用时必须恰好读取时钟一次。`log_at` / `log_record` 不得读取时钟，必须使用调用方提供的时间戳或记录本身的时间戳 | 计数时钟；`log_at` 注入时间戳；`log_record` 保留时间戳 |
| `FC-POST-005` | 后置约束 | `TextSink` 每条记录输出一行，格式固定为 `YYYY-MM-DDTHH:MM:SS.mmmZ LEVEL target: message\n`：UTC 时间、毫秒精度、级别小写、字段间单个空格、目标与消息采用 2.3 节转义规则；写入后必须 flush，flush 失败按写错误返回 | 精确字节断言；换行/控制字符测试 |
| `FC-POST-006` | 后置约束 | `JsonSink` 每条记录输出一行紧凑 JSON Lines，键顺序固定为 `timestamp_ms`、`level`、`target`、`message`，级别为小写稳定名；结尾追加 `\n`；写入后必须 flush，flush 失败按写错误返回 | 精确字节断言 + `serde_json` 反序列化断言 |
| `FC-POST-007` | 后置约束 | `LogConfig::build_logger` 必须把 `level` 映射为 `Logger` 的过滤器、把 `format` 映射为 `TextSink` 或 `JsonSink`，返回统一的 `Logger<FormatSink<W>>`；`build_logger_with_clock` 必须使用注入的 `Clock`，不得回退到系统时钟 | 文本/JSON 分派测试；固定时钟时间戳断言 |
| `FC-INV-001` | 系统不变量 | 内置 Sink 在并发调用下必须保证单条记录原子输出：同一记录的字节不被其它记录的字节穿插；实现通过持有互斥锁覆盖“格式化 + 写入 + flush”全过程达成 | 多线程压力测试；逐行精确匹配 |
| `FC-INV-002` | 系统不变量 | 不存在静默失败：所有可预期写入、flush、序列化失败均返回 `LogError` 并携带稳定错误码；互斥锁中毒（poison）时恢复内部写入器继续写入，不 panic、不丢弃后续记录 | 失败写入器测试；`LogErrorCode` 稳定性测试 |
| `FC-INV-003` | 系统不变量 | 模块不使用 `unsafe`、不读写全局可变状态、不访问网络或环境变量；时间只能来自 `crate::clock::Clock`（`Logger::new` 默认注入 `SystemClock`） | `unsafe_code = deny` 编译期约束；代码审计 |
| `FC-INV-004` | 系统不变量 | 相同 `LogRecord` 与相同 Sink 配置必然产生逐字节相同的输出；输出不依赖进程环境、线程调度或本地时区 | 重复输出相等断言；并发测试 |
| `FC-ERR-001` | 异常与边界 | `LogError::Write` 必须包含 Sink 名与 `io::Error` 根因，`LogError::Serialize` 必须包含 Sink 名与 `serde_json::Error` 根因；`Display` 包含根因摘要，`source()` 返回根因；不得吞掉错误 | 错误 Display / `source()` 测试 |
| `FC-ERR-002` | 异常与边界 | 所有可预期错误必须提供稳定机器可读错误码：`LogError::code()` 返回 `LogErrorCode`，`ErrorCodeProvider::error_code()` 返回统一 `ErrorCode`；`ParseLogLevelError` 同样实现错误码接口。稳定码见 2.1 节，发布后不得随意变更 | 错误码字符串相等断言 |
| `FC-ERR-003` | 异常与边界 | 非法级别解析不得 panic、不得静默回退到默认级别；空串、纯空白、未知单词、带内部空白的输入必须被拒绝，并在错误中保留原文；错误消息不得包含敏感信息 | 解析错误 BVA 与 Display 测试 |
| `FC-ERR-004` | 异常与边界 | 时间戳格式化必须对 `0`、毫秒进位边界、闰年 2 月 29 日、世纪边界与 `u64::MAX` 给出确定的 UTC 文本；年份至少 4 位、不足补零，超出 4 位时完整输出；不得 panic、不得回绕为错误日期 | 边界值测试 + PBT 格式不变量 |
| `FC-ERR-005` | 异常与边界 | 文本输出必须转义 `\`、`\n`、`\r`、`\t` 与所有 Unicode 控制字符，保证除记录末尾的单个 `\n` 外不存在原始换行；JSON 输出由 `serde_json` 负责转义；Unicode / Emoji 必须原样保留 | 控制字符、Unicode、长字符串测试 |
| `FC-STA-001` | 状态机 | 不适用：级别过滤是纯谓词，`Logger` 与 Sink 均不维护生命周期状态 | — |

### 2.1 稳定错误码（FC-ERR-002）

| 错误码 | 触发条件 | 错误上下文 |
| :--- | :--- | :--- |
| `LOG_WRITE` | Sink 写入或 flush 失败 | Sink 名、`io::Error` 根因 |
| `LOG_SERIALIZE` | JSON Sink 序列化失败 | Sink 名、`serde_json::Error` 根因 |
| `LOG_PARSE_LEVEL` | 日志级别或过滤器解析失败 | 被拒绝的原文、期望值列表 |

`LogErrorCode` 与 `ParseLogLevelError` 均实现
`crate::error::ErrorCodeProvider`，其 `ErrorCode` 字符串与上表逐字节一致。

### 2.2 级别与稳定名称（FC-POST-001 / FC-POST-002）

| 严重级别 | `LogLevel` | 稳定名称 | `LogLevelFilter` 额外名称 |
| :--- | :--- | :--- | :--- |
| 0 | `Trace` | `trace` | `off` 表示全部关闭 |
| 1 | `Debug` | `debug` | — |
| 2 | `Info` | `info` | — |
| 3 | `Warn` | `warn` | — |
| 4 | `Error` | `error` | — |

`LogLevelFilter::Off` 不对应任何可记录级别；它只用于关闭 Sink 写入。
`LogLevel` / `LogLevelFilter` / `LogFormat` / `LogConfig` 的 serde 表示使用同一组
稳定小写名称，确保配置 schema、JSON 与运行时 `as_str` 不会漂移。

### 2.3 文本格式与转义（FC-POST-005）

记录

```text
timestamp_ms = 0
level        = Info
target       = demo
message      = hello
```

在 `TextSink` 中输出：

```text
1970-01-01T00:00:00.000Z info demo: hello
```

另起一行写出 `\n` 结尾。转义规则：

| 原字符 | 输出 |
| :--- | :--- |
| `\` | `\\` |
| 换行（U+000A） | `\n` |
| 回车（U+000D） | `\r` |
| 制表（U+0009） | `\t` |
| 其它 Unicode 控制字符 | `\u{HEX}`（HEX 为大写十六进制） |
| 其它字符 | 原样输出（UTF-8） |

### 2.4 JSON Lines 格式（FC-POST-006）

```json
{"timestamp_ms":0,"level":"info","target":"demo","message":"hello"}
```

每条记录一行，行尾 `\n`；JSON 转义由 `serde_json` 保证。

### 2.5 配置集成（FC-PRE-003 / FC-POST-007）

`LogConfig` 的默认值与 schema：

```rust
LogConfig {
    level: LogLevelFilter::Info,
    format: LogFormat::Text,
}
```

支持通过既有配置基础设施加载：

```rust
let schema = ConfigSchema::for_type::<LogConfig>()?;
let config: LogConfig = ConfigLoader::new(schema)
    .env("APP_", [("APP_LEVEL", "debug"), ("APP_FORMAT", "json")])
    .load()?;
let logger = config.build_logger(writer);
```

约束：

- `{}` 合法，等价于默认配置。
- `{"level":"debug"}`、`{"format":"json"}` 合法。
- `{"level":"verbose"}`、`{"format":"yaml"}`、`{"extra":1}` 必须被 schema / serde 拒绝。
- 环境变量经 `ConfigLoader` 映射后仍需通过 enum 校验；配置层不绕过 schema。
- `LogConfig` 不负责打开文件或轮转；调用方提供 `Write` 目标。

## 3. 状态机（如适用）

不适用。

- `LogLevelFilter::allows` 是无状态纯函数。
- `Logger` 的过滤器在构造时固定，不提供运行时变更；需要动态级别时由调用方替换
  `Logger` 或在外层自行过滤。
- 内置 Sink 的互斥锁只保护单次写入事务，不构成业务生命周期。

## 4. 追溯矩阵

### 4.1 单元测试（`crates/rustex-core/src/log/tests/`）

| 约束编号 | 对应测试 | 验证状态 |
| :--- | :--- | :--- |
| `FC-PRE-001` | `from_str_accepts_known_levels_case_insensitively_and_trims`、`from_str_rejects_invalid_levels_and_preserves_input`、`filter_parse_covers_off_and_levels`、`filter_parse_rejects_invalid_input` | Passed |
| `FC-PRE-002` | 编译期 trait 约束；`logger_is_send_and_sync`、`built_in_sinks_are_send_and_sync` | Passed |
| `FC-PRE-003` | `log_config_defaults_to_info_and_text`、`log_config_deserializes_lowercase_names`、`log_config_rejects_unknown_fields`、`log_config_schema_accepts_defaults_and_rejects_invalid_values` | Passed |
| `FC-POST-001` | `level_as_str_is_stable_and_lowercase`、`level_display_matches_as_str`、`level_ordering_matches_severity`、`level_all_is_in_severity_order`、`level_round_trips_through_from_str` | Passed |
| `FC-POST-002` | `filter_allows_matrix_is_exact`、`filter_from_level_round_trips` | Passed |
| `FC-POST-003` | `filtered_records_do_not_reach_sink`、`enabled_records_reach_sink_exactly_once`、`sink_errors_are_propagated_unchanged` | Passed |
| `FC-POST-004` | `disabled_log_does_not_read_clock`、`enabled_log_reads_clock_exactly_once`、`log_at_uses_supplied_timestamp`、`log_record_preserves_record` | Passed |
| `FC-POST-005` | `text_sink_writes_exact_line`、`text_sink_flushes_after_each_record`、`text_sink_escapes_control_characters` | Passed |
| `FC-POST-006` | `json_sink_writes_exact_line`、`json_sink_flushes_after_each_record`、`json_sink_escapes_control_characters` | Passed |
| `FC-POST-007` | `log_config_builds_text_logger`、`log_config_builds_json_logger`、`log_config_builds_logger_with_injected_clock`、`format_sink_dispatches_text_and_json` | Passed |
| `FC-INV-001` | `concurrent_text_logging_keeps_records_atomic`、`concurrent_json_logging_keeps_records_atomic`（端到端） | Passed |
| `FC-INV-002` | `text_sink_returns_write_error`、`text_sink_returns_flush_error`、`json_sink_returns_write_error`、`json_sink_returns_flush_error`、`text_sink_recovers_from_poisoned_writer`、`error_codes_are_stable` | Passed |
| `FC-INV-003` | 代码审计；`unsafe_code = deny` 编译期约束；`log_config_builds_logger_with_injected_clock` | Passed |
| `FC-INV-004` | `text_sink_output_is_deterministic`、`json_sink_output_is_deterministic`、PBT `timestamp_format_shape_is_stable` | Passed |
| `FC-ERR-001` | `write_error_display_includes_sink_and_root_cause`、`write_error_exposes_io_source`、`serialize_error_exposes_serde_source` | Passed |
| `FC-ERR-002` | `error_codes_are_stable`、`error_code_provider_matches_category`、`parse_error_exposes_code` | Passed |
| `FC-ERR-003` | `from_str_rejects_invalid_levels_and_preserves_input`、`filter_parse_rejects_invalid_input`、`parse_error_display_and_accessors` | Passed |
| `FC-ERR-004` | `formats_epoch_and_millisecond_boundaries`、`formats_known_dates_including_leap_day`、`formats_century_boundary`、`formats_max_timestamp_without_panic`、PBT `timestamp_format_shape_is_stable` | Passed |
| `FC-ERR-005` | `text_sink_escapes_control_characters`、`text_sink_preserves_unicode`、`json_sink_preserves_unicode`、PBT `text_output_has_single_line_shape` | Passed |
| `FC-STA-001` | 不适用（无状态机） | N/A |

### 4.2 端到端测试（`crates/rustex-core/tests/log/`）

端到端入口为 `crates/rustex-core/tests/log.rs`，仅通过 `rustex_core::log`、
`rustex_core::config` 与 `rustex_core::clock` 公共 API 驱动。

| 套件 | 覆盖角度 |
| :--- | :--- |
| `log/basic.rs` | 级别解析 → 过滤器 → Logger → Sink 全链路；ConfigLoader 文件/环境变量；文本 / JSON 多记录文件输出 |
| `log/config_e2e.rs` | 空层默认值；JSON 文件 + 环境变量覆盖；非法枚举、未知字段与未知环境变量拒绝；`Off` 不读时钟、不写 Sink |
| `log/lifecycle.rs` | 6 × 5 过滤器矩阵；`log_record` 双格式字段保真；自定义 Sink 的 `Arc` / `Box` 转发；Debug；互斥锁中毒恢复与 `into_inner`；`FormatSink` 分派 |
| `log/errors_e2e.rs` | 所有 Logger 入口的写 / flush 错误；`FormatSink` 后端名；稳定错误码、根因、瞬时错误恢复与解析错误 |
| `log/boundaries.rs` | 日历边界精确输出；空值与 Unicode；全部控制字符转义；超长负载；JSON 键顺序 |
| `log/sinks.rs` | 文本/JSON 精确格式、Unicode、控制字符、确定性、错误传播 |
| `log/concurrency.rs` | `Arc<Logger>` 多线程共享；文本与 JSON 输出不穿插；混合级别过滤；注入时钟逐记录读取次数 |
| `log/properties.rs` | PBT：时间戳形状与往返、任意字符串单行输出与转义往返、JSON 往返 |

| 约束编号 | 端到端测试 |
| :--- | :--- |
| `FC-PRE-001` / `FC-POST-002` | `log_level_from_config_string_controls_output`、`invalid_level_inputs_return_stable_parse_errors`、`config_filter_matrix_controls_all_convenience_methods` |
| `FC-PRE-003` / `FC-POST-007` | `empty_layers_use_documented_defaults`、`json_file_is_overridden_by_env_layer_and_builds_json_logger`、`invalid_enum_names_are_rejected_on_env_path_with_stable_code`、`invalid_format_from_toml_file_is_rejected_with_pointer`、`unknown_fields_are_rejected_with_extra_property_pointer`、`unknown_env_key_is_rejected_by_log_schema`、`log_config_loads_from_toml_and_builds_logger`、`format_sink_dispatches_text_and_json` |
| `FC-POST-003` / `FC-POST-004` | `logger_writes_enabled_levels_and_skips_disabled_levels`、`logger_uses_injected_clock_for_convenience_methods`、`logger_reports_filter_and_enabled_levels`、`off_filter_from_env_never_reads_clock_or_writes`、`filtered_records_never_touch_sink`、`log_record_preserves_fields_through_builtin_sinks`、`custom_sinks_are_supported_through_arc_and_box`、`concurrent_logging_reads_injected_clock_once_per_emitted_record` |
| `FC-POST-005` | `text_sink_writes_to_file`、`text_sink_writes_multiple_records_to_file_in_order`、`text_and_json_outputs_are_deterministic`、`timestamps_are_exact_at_calendar_boundaries`、`empty_and_unicode_payloads_are_lossless` |
| `FC-POST-006` | `json_sink_writes_to_file`、`json_sink_writes_multiple_records_to_file_in_order`、`json_output_round_trips_through_serde_json`、`json_line_keeps_stable_key_order_and_compact_escaping` |
| `FC-INV-001` | `concurrent_text_logging_keeps_records_atomic`、`concurrent_json_logging_keeps_records_atomic`、`concurrent_mixed_levels_are_filtered_exactly` |
| `FC-INV-002` / `FC-ERR-001` / `FC-ERR-002` | `writer_failure_surfaces_structured_error`、`all_text_entry_points_propagate_write_errors`、`text_flush_failure_is_structured`、`json_write_and_flush_failures_are_structured`、`format_sink_reports_the_selected_backend`、`sinks_remain_usable_after_transient_write_failure`、`poisoned_json_writer_recovers_on_next_emit`、`poisoned_sinks_can_return_their_writer_without_panic`、`error_code_conversions_are_stable_for_every_category` |
| `FC-ERR-003` | `invalid_level_inputs_return_stable_parse_errors` |
| `FC-ERR-005` | `unicode_and_control_characters_are_preserved_in_json`、`control_characters_never_create_extra_text_lines`、`control_characters_are_escaped_and_json_round_trips`、`text_escaping_round_trips_and_stays_single_line` |
| `FC-ERR-004` / `FC-INV-004` | `timestamp_format_shape_is_stable`、`timestamp_text_round_trips_to_original_millis`、`text_output_has_single_line_shape`、`long_payloads_are_not_truncated` |

### 4.3 变异测试（cargo-mutants）

CI 与配置见 `.github/workflows/mutation.yml` 与 `.cargo/mutants.toml`。当前基线
（2026-12-11，隔离快照 `--in-place`）：

| 指标 | 数值 |
| :--- | :--- |
| 变异体总数 | 208 |
| 被测试杀死 | 155 |
| 不可编译（unviable） | 48 |
| 显式排除的不可达变异 | 5 |
| 存活（missed） | 0 |

排除项为 `civil_from_days` 的负数天数分支（`format.rs:47`，共 4 个）以及
`LogError::serialize`（1 个）：`timestamp_ms` 为 `u64` 时天数恒非负，且当前
记录字段全部为 `u64` / `&str`，JSON 序列化失败路径在公共 API 下不可达；均已在
`.cargo/mutants.toml` 中注明理由并显式排除。

## 5. 变更记录

| 日期 | 变更内容 | 兼容性 |
| :--- | :--- | :--- |
| 2026-12-11 | 初稿：定义级别、过滤器、记录、Sink、Logger 与文本/JSON 输出契约 | — |
| 2026-12-11 | 引入 `LogConfig` / `LogFormat` / `FormatSink`，通过既有 `config` 模块加载；错误码新增 `LOG_PARSE_LEVEL`；时钟拆分到独立 `clock` 模块 | — |
| 2026-12-11 | 补充 clock/log/config 端到端与变异测试；日志模块 208 个变异体中 0 个存活，CI 自动执行增量与每周全量变异 | 非破坏性：测试与 CI 增强 |
| 2026-12-11 | 整理单元测试目录：`src/log/tests/` 下的测试文件统一改为与生产模块同名（移除 `_tests` 后缀），测试函数与断言不变，模块路径随文件名统一 | 非破坏性：仅调整文件组织方式 |
| 2026-12-11 | 补齐 `Logger` 便捷方法与 `log` 的 rustdoc 章节与示例 | 非破坏性：文档补全 |
