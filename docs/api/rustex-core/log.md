# `rustex-core::log` API 文档

> 模块路径：`crates/rustex-core/src/log/`
> crate：`rustex-core`（版本 `0.1.0`）
> 工具链：Rust `1.95` / edition `2024`
> 形式化契约：[`docs/spec/rustex-core/log.md`](../../spec/rustex-core/log.md)
> 时钟模块：[`clock.md`](clock.md)
> 状态：与当前实现及端到端测试同步

---

## 1. 模块概览

`rustex_core::log` 是一套同步、线程安全、零新增依赖的结构化日志基础设施。

处理流程：

```text
LogConfig (JSON/TOML/环境变量)
        │ ConfigLoader + ConfigSchema
        ▼
Logger::log / log_at / log_record
        │ 级别过滤
        ▼
LogRecord { timestamp_ms, level, target, message }
        │
        ▼
LogSink (TextSink / JsonSink / FormatSink / 自定义)
        │
        ▼
Write + flush
```

### 1.1 公开 API 一览

| 类型 | 作用 | 关键 trait |
| :--- | :--- | :--- |
| `LogLevel` | 日志级别 | `Debug`、`Clone`、`Copy`、`Ord`、`Hash`、`Display`、`FromStr`、serde、JsonSchema |
| `LogLevelFilter` | 最低可见级别 / 关闭 | 同上（含 `Default`） |
| `ParseLogLevelError` | 级别解析错误 | `Debug`、`Clone`、`PartialEq`、`Eq`、`Error`、`ErrorCodeProvider` |
| `LogRecord<'a>` | 不可变日志记录 | `Debug`、`Clone`、`Copy`、`PartialEq`、`Eq` |
| `LogSink` | 输出目标 trait | `Send + Sync` |
| `TextSink<W>` | 单行文本输出 | `Debug`、`LogSink` |
| `JsonSink<W>` | JSON Lines 输出 | `Debug`、`LogSink` |
| `FormatSink<W>` | 按配置格式分派 | `Debug`、`LogSink` |
| `Logger<S>` | 日志门面 | `Debug`；`S: Send + Sync` 时为 `Send + Sync` |
| `LogConfig` | 日志配置 | `Debug`、`Clone`、`Copy`、`Default`、serde、JsonSchema |
| `LogFormat` | 输出格式 | `Debug`、`Clone`、`Copy`、`Default`、`Display`、serde、JsonSchema |
| `LogError` | 写入/序列化错误 | `Debug`、`Error`、`ErrorCodeProvider` |
| `LogErrorCode` | 稳定错误码 | `Debug`、`Clone`、`Copy`、`Hash`、`Display`、`ErrorCodeProvider` |

crate 根 re-export：

```rust
use rustex_core::{
    Clock, FixedClock, FormatSink, JsonSink, LogConfig, LogError, LogErrorCode, LogFormat,
    LogLevel, LogLevelFilter, LogRecord, LogSink, Logger, ParseLogLevelError, TextSink,
};
```

### 1.2 设计特性

- **同步、显式错误**：写入与 flush 成功才返回 `Ok`，错误通过 `LogError` 传播。
- **线程安全**：内置 Sink 使用互斥锁覆盖单条记录的完整输出，避免穿插。
- **可复现**：`log_at` 接受调用方时间戳；`FixedClock` 可注入固定时间。
- **单行保证**：文本输出转义控制字符；JSON 由 `serde_json` 转义，二者都保证一条记录一行。
- **稳定错误码**：`LOG_WRITE`、`LOG_SERIALIZE`、`LOG_PARSE_LEVEL`。
- **配置驱动**：`LogConfig` 可直接通过既有 `config` 模块加载。

### 1.3 不负责的能力

- 全局日志单例、跨 crate 宏、`log`/`tracing` 桥接。
- 文件轮转、保留策略、压缩、异步队列、采样、限流。
- 结构化键值字段、span、分布式追踪。
- 日志脱敏；调用方应在构造 `LogRecord` 前完成。
- 时区转换；输出固定 UTC。

---

## 2. 快速开始

### 2.1 直接构造 Logger

```rust
use rustex_core::log::{LogLevel, LogLevelFilter, Logger, TextSink};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut buffer = Vec::new();
    {
        let logger = Logger::new(LogLevelFilter::Info, TextSink::new(&mut buffer));
        logger.log_at(0, LogLevel::Info, "demo", "hello")?;
        logger.log_at(0, LogLevel::Trace, "demo", "filtered")?;
    }

    assert_eq!(
        String::from_utf8(buffer)?,
        "1970-01-01T00:00:00.000Z info demo: hello\n"
    );
    Ok(())
}
```

### 2.2 通过配置加载

```rust
use rustex_core::config::{ConfigLoader, ConfigSchema};
use rustex_core::log::LogConfig;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let schema = ConfigSchema::for_type::<LogConfig>()?;
    let config: LogConfig = ConfigLoader::new(schema)
        .env("APP_", [("APP_LEVEL", "debug"), ("APP_FORMAT", "json")])
        .load()?;

    let logger = config.build_logger(std::io::stderr());
    logger.debug("demo", "configured logger")?;
    Ok(())
}
```

### 2.3 写入文件

```rust
use std::fs::File;

use rustex_core::log::{LogConfig, LogFormat, LogLevelFilter};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let file = File::create("app.log")?;
    let config = LogConfig::new(LogLevelFilter::Info, LogFormat::Text);
    let logger = config.build_logger(file);

    logger.info("app", "started")?;
    Ok(())
}
```

Sink 在每条记录后 flush；`logger` 离开作用域时文件句柄由 RAII 关闭。

---

## 3. 核心概念

### 3.1 级别

```rust
pub enum LogLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}
```

| 级别 | 稳定名称 | 严重级别 |
| :--- | :--- | :--- |
| `Trace` | `trace` | 0 |
| `Debug` | `debug` | 1 |
| `Info` | `info` | 2 |
| `Warn` | `warn` | 3 |
| `Error` | `error` | 4 |

枚举顺序即严重级别顺序，可直接使用 `<` / `>` 比较。

### 3.2 过滤器

```rust
pub enum LogLevelFilter {
    Off,
    Trace,
    Debug,
    Info, // Default
    Warn,
    Error,
}
```

- `Off` 关闭全部输出。
- 其余过滤器允许“不低于自身级别”的记录。
- `LogLevelFilter::from_level(level)` 保留该级别及以上。
- `LogLevelFilter::allows(level)` 是纯谓词。

过滤矩阵：

| 过滤器 \ 记录 | Trace | Debug | Info | Warn | Error |
| :--- | :---: | :---: | :---: | :---: | :---: |
| `Off` | ✗ | ✗ | ✗ | ✗ | ✗ |
| `Trace` | ✓ | ✓ | ✓ | ✓ | ✓ |
| `Debug` | ✗ | ✓ | ✓ | ✓ | ✓ |
| `Info` | ✗ | ✗ | ✓ | ✓ | ✓ |
| `Warn` | ✗ | ✗ | ✗ | ✓ | ✓ |
| `Error` | ✗ | ✗ | ✗ | ✗ | ✓ |

### 3.3 记录

```rust
pub struct LogRecord<'a> {
    /* 私有字段 */
}
```

字段：

| 访问器 | 含义 |
| :--- | :--- |
| `timestamp_ms()` | Unix 毫秒时间戳（UTC） |
| `level()` | 记录级别 |
| `target()` | 来源标识，惯例为模块路径 |
| `message()` | 日志消息 |

记录借用 `target` 与 `message`，不复制内容。Sink 不得把借用数据带出 `emit`。

### 3.4 Sink

```rust
pub trait LogSink: Send + Sync {
    fn emit(&self, record: &LogRecord<'_>) -> Result<(), LogError>;
}
```

- 内置 Sink 在 `emit` 内完成写入与 flush。
- `Arc<T>`、`Box<T>` 自动转发 `LogSink`。
- 自定义 Sink 应对每一次失败返回结构化 `LogError`，不得吞掉。

---

## 4. API 参考

## 4.1 `LogLevel`

```rust
pub enum LogLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}
```

### 关联常量

```rust
pub const ALL: [LogLevel; 5]
```

按严重级别升序排列。

### `LogLevel::as_str`

```rust
pub const fn as_str(self) -> &'static str
```

返回稳定小写名称。

### `LogLevel::severity`

```rust
pub const fn severity(self) -> u8
```

返回 `0..=4`。

### `FromStr`

```rust
impl FromStr for LogLevel {
    type Err = ParseLogLevelError;
}
```

接受去除首尾空白后的 `trace` / `debug` / `info` / `warn` / `error`，ASCII 大小写不敏感；不接受别名。

### `Display`

输出与 `as_str` 相同的小写名称。

### serde / JsonSchema

使用小写稳定名称：

```json
{ "level": "debug" }
```

---

## 4.2 `LogLevelFilter`

```rust
pub enum LogLevelFilter {
    Off,
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}
```

### 关联常量

```rust
pub const ALL: [LogLevelFilter; 6]
```

顺序为 `Off`、`Trace` … `Error`。

### `LogLevelFilter::as_str`

```rust
pub const fn as_str(self) -> &'static str
```

返回 `off` / `trace` / `debug` / `info` / `warn` / `error`。

### `LogLevelFilter::from_level`

```rust
pub const fn from_level(level: LogLevel) -> Self
```

由可记录级别构造过滤器，不会返回 `Off`。

### `LogLevelFilter::level`

```rust
pub const fn level(self) -> Option<LogLevel>
```

`Off` 返回 `None`，其余返回最低级别。

### `LogLevelFilter::allows`

```rust
pub const fn allows(self, level: LogLevel) -> bool
```

`Off` 恒为 `false`；其余按严重级别比较。

### `FromStr`

```rust
impl FromStr for LogLevelFilter {
    type Err = ParseLogLevelError;
}
```

额外接受 `off`；大小写不敏感并 trim。

### serde / JsonSchema

使用小写稳定名称，例如 `"off"`、`"debug"`。

---

## 4.3 `ParseLogLevelError`

```rust
pub struct ParseLogLevelError { /* 私有字段 */ }
```

### 访问器

```rust
pub fn input(&self) -> &str
pub const fn expected(&self) -> &'static str
pub const fn code(&self) -> LogErrorCode
```

| 方法 | 返回 |
| :--- | :--- |
| `input` | 被拒绝的原始输入（未 trim） |
| `expected` | 期望值列表文本 |
| `code` | `LogErrorCode::ParseLevel` |

### 错误码

实现 `ErrorCodeProvider`，统一错误码为 `LOG_PARSE_LEVEL`。

### `Display`

包含被拒绝的原文与期望值列表；不含敏感信息。

---

## 4.4 `LogRecord`

```rust
pub struct LogRecord<'a> {
    /* 私有字段 */
}
```

### `LogRecord::new`

```rust
pub const fn new(
    timestamp_ms: u64,
    level: LogLevel,
    target: &'a str,
    message: &'a str,
) -> Self
```

**参数**

- `timestamp_ms`：Unix 毫秒时间戳（UTC）。
- `level`：记录级别。
- `target`：来源标识；允许空字符串。
- `message`：消息；允许任意 UTF-8 与空字符串。

**返回**

- 借用 `target` 与 `message` 的不可变记录。

### 访问器

```rust
pub const fn timestamp_ms(&self) -> u64
pub const fn level(&self) -> LogLevel
pub const fn target(&self) -> &'a str
pub const fn message(&self) -> &'a str
```

---

## 4.5 `LogSink`

```rust
pub trait LogSink: Send + Sync {
    fn emit(&self, record: &LogRecord<'_>) -> Result<(), LogError>;
}
```

### `emit`

**参数**

- `record`：仅在本次调用内有效的记录。

**返回**

- 写入并 flush 成功：`Ok(())`。

**错误**

- 写入或 flush 失败：`LogError::Write`。
- JSON 序列化失败：`LogError::Serialize`。

### 自动实现

```rust
impl<T: LogSink + ?Sized> LogSink for Arc<T>
impl<T: LogSink + ?Sized> LogSink for Box<T>
```

### 自定义 Sink 示例

```rust
use std::sync::Mutex;

use rustex_core::log::{LogError, LogRecord, LogSink};

struct MemorySink {
    lines: Mutex<Vec<String>>,
}

impl LogSink for MemorySink {
    fn emit(&self, record: &LogRecord<'_>) -> Result<(), LogError> {
        let line = format!(
            "{} {} {}: {}",
            record.timestamp_ms(),
            record.level(),
            record.target(),
            record.message()
        );
        self.lines.lock().expect("锁不应中毒").push(line);
        Ok(())
    }
}
```

---

## 4.6 `TextSink<W>`

```rust
pub struct TextSink<W> { /* 私有字段 */ }
```

要求 `W: Write + Send` 才能实现 `LogSink`。

### 格式

```text
YYYY-MM-DDTHH:MM:SS.mmmZ LEVEL target: message\n
```

- 固定 UTC，毫秒精度。
- 级别使用小写稳定名称。
- `target` 与 `message` 按转义规则处理。
- 每条记录后 flush。

### `TextSink::new`

```rust
pub const fn new(writer: W) -> Self
```

Sink 取得写入器所有权并在内部加锁。

### `TextSink::into_inner`

```rust
pub fn into_inner(self) -> W
```

取回写入器；若互斥锁曾被 poison，则恢复其内部值。

### 转义规则

| 原字符 | 输出 |
| :--- | :--- |
| `\` | `\\` |
| 换行（U+000A） | `\n` |
| 回车（U+000D） | `\r` |
| 制表（U+0009） | `\t` |
| 其它 Unicode 控制字符 | `\u{HEX}` |
| 其它字符 | 原样（UTF-8） |

这保证除行尾 `\n` 外不会出现原始换行。

### 示例

```rust
use rustex_core::log::{LogLevel, LogRecord, LogSink, TextSink};

let sink = TextSink::new(Vec::new());
sink.emit(&LogRecord::new(0, LogLevel::Info, "demo", "hello"))?;
let output = String::from_utf8(sink.into_inner())?;
assert_eq!(output, "1970-01-01T00:00:00.000Z info demo: hello\n");
```

---

## 4.7 `JsonSink<W>`

```rust
pub struct JsonSink<W> { /* 私有字段 */ }
```

要求 `W: Write + Send` 才能实现 `LogSink`。

### 格式

```json
{"timestamp_ms":0,"level":"info","target":"demo","message":"hello"}
```

- 键顺序固定：`timestamp_ms`、`level`、`target`、`message`。
- 每条记录一行，行尾 `\n`。
- 字符串转义由 `serde_json` 完成。
- 每条记录后 flush。

### `JsonSink::new` / `into_inner`

```rust
pub const fn new(writer: W) -> Self
pub fn into_inner(self) -> W
```

语义与 `TextSink` 相同。

### 示例

```rust
use rustex_core::log::{JsonSink, LogLevel, LogRecord, LogSink};

let sink = JsonSink::new(Vec::new());
sink.emit(&LogRecord::new(0, LogLevel::Info, "demo", "hello"))?;
let output = String::from_utf8(sink.into_inner())?;
assert!(output.starts_with("{\"timestamp_ms\":0,"));
```

---

## 4.8 `FormatSink<W>`

```rust
pub enum FormatSink<W> {
    Text(TextSink<W>),
    Json(JsonSink<W>),
}
```

按 `LogFormat` 分派输出，使 Logger 不需要在类型参数中区分文本与 JSON。

### `FormatSink::new`

```rust
pub fn new(format: LogFormat, writer: W) -> Self
```

### `FormatSink::format`

```rust
pub const fn format(&self) -> LogFormat
```

返回当前格式。

### `FormatSink::into_inner`

```rust
pub fn into_inner(self) -> W
```

取回底层写入器。

### `LogSink` 实现

```rust
impl<W: Write + Send> LogSink for FormatSink<W>
```

---

## 4.9 `Logger<S>`

```rust
pub struct Logger<S: LogSink> { /* 私有字段 */ }
```

日志门面：持有 Sink、过滤器与 `Arc<dyn Clock>`。

### `Logger::new`

```rust
pub fn new(min_level: LogLevelFilter, sink: S) -> Self
```

使用 `SystemClock`。

### `Logger::with_clock`

```rust
pub fn with_clock(
    min_level: LogLevelFilter,
    sink: S,
    clock: std::sync::Arc<dyn Clock>,
) -> Self
```

使用注入时钟；可在多个 Logger 间共享。

### `Logger::min_level`

```rust
pub const fn min_level(&self) -> LogLevelFilter
```

### `Logger::is_enabled`

```rust
pub const fn is_enabled(&self, level: LogLevel) -> bool
```

用于在构造昂贵消息前提前判断。

### `Logger::log`

```rust
pub fn log(&self, level: LogLevel, target: &str, message: &str)
    -> Result<(), LogError>
```

- 被过滤：不读取时钟、不调用 Sink，返回 `Ok(())`。
- 启用：读取时钟一次，构造记录并输出。
- Sink 错误原样返回。

### `Logger::log_at`

```rust
pub fn log_at(
    &self,
    timestamp_ms: u64,
    level: LogLevel,
    target: &str,
    message: &str,
) -> Result<(), LogError>
```

使用调用方提供的时间戳，不读取时钟；适合可复现输出。

### `Logger::log_record`

```rust
pub fn log_record(&self, record: &LogRecord<'_>) -> Result<(), LogError>
```

输出已构造记录；时间戳、级别、目标与消息原样传递。

### 便捷方法

```rust
pub fn trace(&self, target: &str, message: &str) -> Result<(), LogError>
pub fn debug(&self, target: &str, message: &str) -> Result<(), LogError>
pub fn info(&self, target: &str, message: &str) -> Result<(), LogError>
pub fn warn(&self, target: &str, message: &str) -> Result<(), LogError>
pub fn error(&self, target: &str, message: &str) -> Result<(), LogError>
```

均等价于 `log` 对应级别。

### 线程安全

`Logger<S>` 在 `S: Send + Sync` 时自动满足 `Send + Sync`，可通过 `Arc` 共享：

```rust
use std::sync::Arc;

use rustex_core::log::{LogConfig, LogFormat, LogLevel, LogLevelFilter};

let config = LogConfig::new(LogLevelFilter::Info, LogFormat::Text);
let logger = Arc::new(config.build_logger(std::io::stderr()));

let handle = {
    let logger = Arc::clone(&logger);
    std::thread::spawn(move || logger.info("worker", "started"))
};
handle.join().expect("线程不应 panic")?;
```

> 示例中的 `?` 需在返回 `Result` 的函数中使用；仅用于说明 API。

---

## 4.10 `LogFormat`

```rust
pub enum LogFormat {
    Text, // Default
    Json,
}
```

### `LogFormat::as_str`

```rust
pub const fn as_str(self) -> &'static str
```

返回 `text` 或 `json`。

### `Display`

与 `as_str` 相同。

### serde / JsonSchema

使用 `text` / `json` 小写名称。

---

## 4.11 `LogConfig`

```rust
#[serde(default, deny_unknown_fields)]
pub struct LogConfig {
    pub level: LogLevelFilter,
    pub format: LogFormat,
}
```

### 默认值

```rust
LogConfig {
    level: LogLevelFilter::Info,
    format: LogFormat::Text,
}
```

### `LogConfig::new`

```rust
pub const fn new(level: LogLevelFilter, format: LogFormat) -> Self
```

### `LogConfig::build_logger`

```rust
pub fn build_logger<W: Write + Send>(&self, writer: W) -> Logger<FormatSink<W>>
```

使用系统时钟构建 Logger。

### `LogConfig::build_logger_with_clock`

```rust
pub fn build_logger_with_clock<W: Write + Send>(
    &self,
    writer: W,
    clock: Arc<dyn Clock>,
) -> Logger<FormatSink<W>>
```

使用注入时钟；不得回退到系统时钟。

### 配置示例

`config.toml`：

```toml
level = "debug"
format = "json"
```

环境变量：

```text
APP_LEVEL=debug
APP_FORMAT=json
```

未知字段、非法级别与非法格式都会被 serde / schema 拒绝，不会被静默忽略。

---

## 4.12 `LogError` 与 `LogErrorCode`

```rust
#[non_exhaustive]
pub enum LogError {
    Write { sink: &'static str, source: std::io::Error },
    Serialize { sink: &'static str, source: serde_json::Error },
}
```

### 访问器

```rust
pub const fn code(&self) -> LogErrorCode
pub const fn sink(&self) -> &'static str
```

### 错误码

| 错误码 | 触发条件 |
| :--- | :--- |
| `LOG_WRITE` | Sink 写入或 flush 失败 |
| `LOG_SERIALIZE` | JSON Sink 序列化失败 |
| `LOG_PARSE_LEVEL` | 级别或过滤器解析失败 |

```rust
use rustex_core::error::ErrorCodeProvider;
use rustex_core::log::LogError;

fn describe(error: &LogError) -> String {
    format!("{}: {}", error.error_code(), error)
}
```

### `Display` 与 `source()`

- `Write`：包含 Sink 名与 I/O 根因；`source()` 返回 `io::Error`。
- `Serialize`：包含 Sink 名与 serde 根因；`source()` 返回 `serde_json::Error`。

### 错误匹配

```rust
use rustex_core::log::{LogError, LogErrorCode};

match result {
    Ok(()) => {}
    Err(error) if error.code() == LogErrorCode::Write => {
        eprintln!("日志写入失败：{}", error.sink());
    }
    Err(other) => eprintln!("日志失败：{other}"),
}
```

`LogError` 标注 `#[non_exhaustive]`，外部 crate 的 `match` 必须包含兜底分支。

---

## 5. 输出格式

### 5.1 文本

```text
2026-12-11T11:22:45.123Z info rustex_core::app: started
2026-12-11T11:22:45.124Z warn rustex_core::app: slow request
```

### 5.2 JSON Lines

```json
{"timestamp_ms":1765452165123,"level":"info","target":"rustex_core::app","message":"started"}
{"timestamp_ms":1765452165124,"level":"warn","target":"rustex_core::app","message":"slow request"}
```

JSON Lines 可直接被日志采集器按行解析。

---

## 6. 配置集成

`LogConfig` 复用既有配置基础设施：

```rust
use rustex_core::config::{ConfigLoader, ConfigSchema};
use rustex_core::log::LogConfig;

let schema = ConfigSchema::for_type::<LogConfig>()?;
let config: LogConfig = ConfigLoader::new(schema)
    .file("config.toml")
    .env("APP_", [("APP_LEVEL", "debug")])
    .load()?;
```

生成的 schema：

- `{}` 合法，使用默认值。
- `level` / `format` 均可选。
- `level` 枚举为 `off`、`trace`、`debug`、`info`、`warn`、`error`。
- `format` 枚举为 `text`、`json`。
- `additionalProperties: false`，未知字段被拒绝。

配置层错误（文件读取、解析、schema 校验、反序列化）仍由
[`ConfigError`](config.md#45-configerror) 返回，并使用 `CONFIG_*` 错误码。
`LogErrorCode` 只覆盖日志运行时错误与级别解析错误。

---

## 7. 并发、资源与限制

### 7.1 并发

- 内置 Sink 用 `Mutex<W>` 保护写入器；锁覆盖“格式化 + 写入 + flush”。
- 同一记录不会与其它记录穿插。
- `Logger` 不缓存状态；共享 `Arc<Logger>` 即可。
- 锁中毒时恢复内部写入器继续工作，不 panic。

### 7.2 资源

- Sink 拥有写入器，`Drop` 由 RAII 负责。
- 每条记录后 flush；文件句柄、管道等由调用方管理生命周期。
- 不支持文件轮转；需要时由上层封装 `Write` 实现。

### 7.3 限制

- 同步写日志；不要在极热路径中每条记录都写慢速设备。
- 不提供异步队列、采样、限流。
- 不提供全局宏；调用方需要显式传递 `Logger`。
- 不提供结构化字段；需要时扩展自定义 Sink。

---

## 8. 测试与契约追溯

完整 FC-Matrix 与追溯矩阵见
[`docs/spec/rustex-core/log.md`](../../spec/rustex-core/log.md)。

端到端测试：

| 套件 | 覆盖 |
| :--- | :--- |
| `tests/log/basic.rs` | 配置加载、格式分派、文本/JSON 多记录文件输出、固定时钟 |
| `tests/log/config_e2e.rs` | 默认值、JSON 文件 + 环境变量覆盖、非法枚举/未知字段拒绝、`Off` 时钟与写入屏障 |
| `tests/log/lifecycle.rs` | 6 × 5 过滤器矩阵、`log_record` 双格式、`Arc`/`Box` 自定义 Sink、Debug、锁中毒恢复 |
| `tests/log/errors_e2e.rs` | 所有入口写/flush 错误、稳定错误码与根因、瞬时错误恢复、解析错误 |
| `tests/log/boundaries.rs` | 日历边界、空值、Unicode、控制字符、超长负载、JSON 键顺序 |
| `tests/log/sinks.rs` | 精确格式、Unicode/控制字符、确定性、错误传播 |
| `tests/log/concurrency.rs` | 多线程文本/JSON 原子性、混合级别过滤、注入时钟读取次数 |
| `tests/log/properties.rs` | PBT：时间戳形状与往返、单行输出与转义往返、JSON 往返 |

单元测试位于 `crates/rustex-core/src/log/tests/`，覆盖级别矩阵、格式转义、时钟读取次数、锁中毒恢复与错误码稳定性。
