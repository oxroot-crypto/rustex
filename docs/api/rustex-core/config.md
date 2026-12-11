# `rustex-core::config` API 文档

> 模块路径：`crates/rustex-core/src/config/`
> crate：`rustex-core`（版本 `0.1.0`）
> 工具链：Rust `1.95` / edition `2024`
> 形式化契约： [`docs/spec/rustex-core/config.md`](../../spec/rustex-core/config.md)
> 状态：与当前实现及端到端测试同步
>
> 示例为聚焦 API 用法，部分省略了 `fn main` 与错误处理包装；`?` 表示向上返回 `ConfigError`。

---

## 目录

- [1. 模块概览](#1-模块概览)
- [2. 快速开始](#2-快速开始)
- [3. 核心概念](#3-核心概念)
- [4. API 参考](#4-api-参考)
  - [`ConfigFormat`](#41-configformat)
  - [`ConfigSchema`](#42-configschema)
  - [`ConfigLoader`](#43-configloader)
  - [`ConfigViolation`](#44-configviolation)
  - [`ConfigError`](#45-configerror)
- [5. 配置层与合并规则](#5-配置层与合并规则)
- [6. 环境变量映射规则](#6-环境变量映射规则)
- [7. 类型转换规则](#7-类型转换规则)
- [8. 嵌套配置指南](#8-嵌套配置指南)
- [9. 文件格式与 TOML 转换](#9-文件格式与-toml-转换)
- [10. 校验与错误处理](#10-校验与错误处理)
- [11. 安全、并发与限制](#11-安全并发与限制)
- [12. 完整生产示例](#12-完整生产示例)
- [13. 常见问题](#13-常见问题)
- [14. 测试与契约追溯](#14-测试与契约追溯)

---

## 1. 模块概览

`rustex_core::config` 是一套**以 JSON Schema 为唯一事实来源**的分层配置基础设施。

它解决的问题：

1. 用 Rust 类型自动生成 JSON Schema（`schemars`），避免手写 schema 漂移。
2. 从内联 JSON、JSON/TOML 文件、环境变量多来源装配配置。
3. 对多来源配置做确定性合并。
4. 在所有层合并完成后统一做 JSON Schema 校验。
5. 校验通过后反序列化为强类型 Rust 配置。

### 1.1 处理流程

```text
Rust 类型 ──schemars──▶ JSON Schema ──jsonschema(offline)──▶ ConfigSchema
                                                               │
内联 JSON 层 ───────────────┐                                  │
JSON 文件层 ────────────────┤                                  │
TOML 文件层 ────────────────┼──▶ 逐层读取/映射 ──▶ 深度合并 ──▶ 统一校验 ──▶ JSON Value
环境变量层 ─────────────────┘                                                │
                                                                             ▼
                                                                     serde 反序列化
                                                                             │
                                                                             ▼
                                                                     强类型 Rust 配置
```

### 1.2 公开 API 一览

| 类型 | 作用 | 关键 trait |
| :--- | :--- | :--- |
| `ConfigFormat` | 配置文件格式（JSON / TOML） | `Debug`、`Clone`、`Copy`、`PartialEq`、`Eq`、`Hash`、`Display` |
| `ConfigSchema` | 编译后的 JSON Schema，可复用校验 | `Debug`、`Clone`、`Send`、`Sync` |
| `ConfigLoader` | 分层配置构建器 | `Debug`、`Send`、`Sync` |
| `ConfigViolation` | 单条校验违规 | `Debug`、`Clone`、`PartialEq`、`Eq`、`Display` |
| `ConfigError` | 统一错误类型 | `Debug`、`std::error::Error`、`#[non_exhaustive]` |

crate 根同时 re-export：

```rust
use rustex_core::{ConfigError, ConfigFormat, ConfigLoader, ConfigSchema, ConfigViolation};
```

或使用模块路径：

```rust
use rustex_core::config::{ConfigError, ConfigFormat, ConfigLoader, ConfigSchema, ConfigViolation};
```

### 1.3 设计特性

- **schema 只编译一次**：`ConfigSchema` 构造时完成编译，后续校验复用。
- **离线校验**：不访问网络，不解析远程 `$ref` 或文件 `$ref`。
- **分层覆盖**：后加入的层覆盖先加入的层。
- **对象深度合并**：嵌套对象递归合并，数组和标量整体替换。
- **校验时机统一**：所有层合并完成后才校验，必填字段可以分散在不同层。
- **错误结构化**：所有可预期失败返回 `ConfigError`，不静默忽略。
- **输入规模受限**：单个配置文件上限 8 MiB，输入嵌套深度上限 128 层，超限返回结构化错误。
- **环境变量防泄漏**：`EnvMapping` 错误只包含变量名、稳定错误码与原因，不包含原始值。
- **可并发使用**：`ConfigSchema` 与 `ConfigLoader` 均为 `Send + Sync`。

### 1.4 不负责的能力

- 远程 `$ref`、网络/文件引用解析；只支持同文档本地 `$ref`。
- 配置文件监听与热更新。
- YAML、INI、XML 等格式；可自行解析后通过 `ConfigLoader::layer` 注入。
- 密钥托管、加密、解密。
- 隐式删除语义；`null` 是普通值，不是删除标记。
- 环境变量路径中的数组下标（如 `ITEMS__0__NAME`）。

---

## 2. 快速开始

### 2.1 从 Rust 类型生成 schema 并加载

```rust
use rustex_core::config::{ConfigLoader, ConfigSchema};
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Deserialize, JsonSchema)]
struct AppConfig {
    name: String,
    port: u16,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let schema = ConfigSchema::for_type::<AppConfig>()?;

    let config: AppConfig = ConfigLoader::new(schema)
        .layer(serde_json::json!({
            "name": "rustex",
            "port": 8080
        }))
        .load()?;

    assert_eq!(config.name, "rustex");
    assert_eq!(config.port, 8080);
    Ok(())
}
```

### 2.2 文件 + 环境变量分层

```rust
use rustex_core::config::{ConfigLoader, ConfigSchema};
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Deserialize, JsonSchema)]
struct AppConfig {
    name: String,
    port: u16,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let schema = ConfigSchema::for_type::<AppConfig>()?;

    let config: AppConfig = ConfigLoader::new(schema)
        .file("config.toml")
        .env("RUSTEX_", [
            ("RUSTEX_PORT", "9000"),
        ])
        .load()?;

    println!("{config:?}");
    Ok(())
}
```

优先级：`config.toml` 先加入，环境变量后加入，因此 `RUSTEX_PORT=9000` 覆盖文件中的 `port`。

### 2.3 只取合并后的 JSON 值

```rust
use rustex_core::config::{ConfigLoader, ConfigSchema};
use serde_json::json;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let schema = ConfigSchema::from_json_schema(json!({
        "type": "object",
        "required": ["name"],
        "properties": { "name": { "type": "string" } }
    }))?;

    let value = ConfigLoader::new(schema)
        .layer(json!({ "name": "rustex" }))
        .load_value()?;

    assert_eq!(value["name"], "rustex");
    Ok(())
}
```

### 2.4 嵌套配置

```rust
use rustex_core::config::{ConfigLoader, ConfigSchema};
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Deserialize, JsonSchema)]
struct AppConfig {
    database: Database,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct Database {
    host: String,
    port: u16,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let schema = ConfigSchema::for_type::<AppConfig>()?;

    let config: AppConfig = ConfigLoader::new(schema)
        .env("APP_", [
            ("APP_DATABASE__HOST", "db.example"),
            ("APP_DATABASE__PORT", "5432"),
        ])
        .load()?;

    assert_eq!(config.database.host, "db.example");
    assert_eq!(config.database.port, 5432);
    Ok(())
}
```

---

## 3. 核心概念

### 3.1 配置层（Layer）

每个 `ConfigLoader` 持有有序的配置层列表：

| 层类型 | 构造方法 | 读取时机 |
| :--- | :--- | :--- |
| 内联 JSON 值 | `layer(value)` | 调用 `layer` 时传入，加载时直接使用（不再克隆） |
| JSON/TOML 文件 | `file(path)` | `load` / `load_value` 时读取 |
| 环境变量 | `env(prefix, vars)` | 调用 `env` 时冻结输入，`load` 时映射 |
| 进程环境变量 | `env_from_process(prefix)` | 调用时快照，`load` 时映射 |

层顺序即优先级：**后加入的层覆盖先加入的层**。

### 3.2 合并语义

`ConfigLoader` 从空对象 `{}` 开始，逐层合并：

| base | overlay | 结果 |
| :--- | :--- | :--- |
| 对象 | 对象 | 递归合并，键取并集 |
| 对象 | 标量/数组/`null` | overlay 整体替换 |
| 标量/数组/`null` | 任意值 | overlay 整体替换 |
| 数组 | 数组 | overlay 整体替换，不逐项合并 |

要点：

- 数组不做元素级合并。
- `null` 是普通值，会覆盖旧值，不是“删除该键”。
- 源层值不会被原地修改；`layer` 的输入可安全复用。
- 若第一层不是对象，根值会被整体替换；后续对象层可再替换回对象。

### 3.3 校验时机

```text
读取所有层 → 全部合并 → ConfigSchema::validate → serde 反序列化
```

因此：

- 必填字段可以分散在多个层。
- 中间层类型不合法、但后续层覆盖为合法值时，不会提前失败。
- 校验失败返回全部违规项，不返回部分构造的强类型配置。
- `load::<T>()` 等价于先 `load_value()` 再 `serde_json::from_value::<T>()`。

### 3.4 schema 来源

`ConfigSchema` 支持三种来源：

```rust
use rustex_core::config::ConfigSchema;
use serde_json::json;

// 1. 外部 JSON Schema 文档
let schema = ConfigSchema::from_json_schema(json!({
    "type": "object",
    "properties": { "port": { "type": "integer" } }
}))?;

// 2. 从 Rust 类型生成（需要 schemars::JsonSchema）
// let schema = ConfigSchema::for_type::<AppConfig>()?;

// 3. 从 JSON 文件读取 schema
// let schema = ConfigSchema::from_json_file("config.schema.json")?;
```

编译固定使用离线模式：

- 支持同文档本地 `$ref`，如 `#/$defs/Server`。
- 远程 `https://...`、`http://...`、`file:///...` 引用会在编译阶段返回 `InvalidSchema`。
- 已验证 Draft 2020-12、Draft 2019-09、Draft-07；其他受 `jsonschema 0.65` 支持的草稿由 `$schema` 自动识别。
- 布尔 schema（`true` / `false`）与空 schema `{}` 也受支持。

---

## 4. API 参考

## 4.1 `ConfigFormat`

```rust
pub enum ConfigFormat {
    Json,
    Toml,
}
```

表示支持的配置文件格式。

### 派生 trait

`Debug`、`Clone`、`Copy`、`PartialEq`、`Eq`、`Hash`、`Display`。

### `ConfigFormat::from_path`

```rust
pub fn from_path(path: impl AsRef<Path>) -> Option<Self>
```

根据文件扩展名推断格式。

**参数**

- `path`：文件路径，任何实现 `AsRef<Path>` 的类型。

**返回**

- 扩展名是 `.json`（ASCII 大小写不敏感）→ `Some(ConfigFormat::Json)`
- 扩展名是 `.toml`（ASCII 大小写不敏感）→ `Some(ConfigFormat::Toml)`
- 其他扩展名、没有扩展名、扩展名不是有效 UTF-8 → `None`

**示例**

```rust
use rustex_core::config::ConfigFormat;

assert_eq!(ConfigFormat::from_path("config.json"), Some(ConfigFormat::Json));
assert_eq!(ConfigFormat::from_path("config.JSON"), Some(ConfigFormat::Json));
assert_eq!(ConfigFormat::from_path("config.toml"), Some(ConfigFormat::Toml));
assert_eq!(ConfigFormat::from_path("config.ToMl"), Some(ConfigFormat::Toml));
assert_eq!(ConfigFormat::from_path("config.yaml"), None);
assert_eq!(ConfigFormat::from_path("config"), None);
assert_eq!(ConfigFormat::from_path(".json"), None); // 隐藏文件没有扩展名
```

**注意**

- 只检查扩展名，不检查文件是否存在。
- `ConfigLoader::file` 在加载时先识别扩展名；未知扩展名返回 `UnsupportedFormat`，不会尝试读取文件。
- 无扩展名或未知扩展名不会回退到内容探测。

### `ConfigFormat::as_str`

```rust
pub fn as_str(self) -> &'static str
```

返回 `"JSON"` 或 `"TOML"`。

### `Display`

`Json` 显示为 `JSON`，`Toml` 显示为 `TOML`。

---

## 4.2 `ConfigSchema`

```rust
pub struct ConfigSchema {
    // 私有字段
}
```

已编译的 JSON Schema。构造时完成编译，后续校验复用编译结果。

**trait**

- `Debug`
- `Clone`：克隆共享内部不可变结构，适合在多个加载器或线程之间传递。
- `Send + Sync`

### `ConfigSchema::from_json_schema`

```rust
pub fn from_json_schema(document: serde_json::Value) -> Result<Self, ConfigError>
```

从 JSON Schema 文档构造并编译。

**参数**

- `document`：JSON Schema 文档。草稿版本由 `$schema` 自动识别；未提供时使用校验器默认行为。

**返回**

- 编译成功：`Ok(ConfigSchema)`。
- 编译失败：`Err(ConfigError::InvalidSchema { detail, source })`。

**错误场景**

- 文档不是合法 JSON Schema，例如 `{"type": 42}`、`{"properties": []}`。
- 本地 `$ref` 无法解析，例如 `{"$ref": "#/$defs/Missing"}`。
- 远程或文件 `$ref`，例如 `https://...`、`http://...`、`file:///...`。
- schema 引用了离线模式下无法解析的资源。

**示例**

```rust
use rustex_core::config::ConfigSchema;
use serde_json::json;

let schema = ConfigSchema::from_json_schema(json!({
    "type": "object",
    "required": ["name"],
    "properties": {
        "name": { "type": "string" }
    }
}))?;

assert!(schema.validate(&json!({ "name": "rustex" })).is_ok());
assert!(schema.validate(&json!({})).is_err());
```

### `ConfigSchema::for_type`

```rust
pub fn for_type<T: schemars::JsonSchema>() -> Result<Self, ConfigError>
```

从 Rust 类型生成 Draft 2020-12 JSON Schema 并编译。

**参数**

- `T`：同时实现 `schemars::JsonSchema` 的配置类型。

**返回**

- 生成并编译成功：`Ok(ConfigSchema)`。
- 生成文档无法编译：`Err(ConfigError::InvalidSchema)`。

**serde/schemars 映射规则**

| Rust 写法 | 生成 schema 行为 |
| :--- | :--- |
| 普通字段 `name: String` | 属性 `name`，加入 `required` |
| `Option<T>` | 可空；嵌套对象生成 `anyOf: [$ref, {"type":"null"}]`，标量生成 `type: [..., "null"]` |
| `#[serde(default)]` | 字段通常不进入 `required` |
| `#[serde(rename = "x")]` | 属性名为 `x` |
| `#[serde(rename_all = "kebab-case")]` | 属性名改为 kebab-case，如 `log-level` |
| `#[serde(deny_unknown_fields)]` | 生成 `additionalProperties: false` |
| `#[serde(flatten)]` | 被展开字段内联到外层对象（schemars 当前行为） |
| `Vec<T>` | `type: "array"` + `items` |
| `HashMap<String, T>` | `type: "object"` + `additionalProperties` |
| 枚举 | 生成对应 `enum` / `oneOf` 约束 |

**示例**

```rust
use rustex_core::config::ConfigSchema;
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct AppConfig {
    log_level: String,
    #[serde(default)]
    timeout: Option<u64>,
}

let schema = ConfigSchema::for_type::<AppConfig>()?;

assert!(schema.validate(&serde_json::json!({ "log-level": "debug" })).is_ok());
assert!(schema.validate(&serde_json::json!({ "log-level": "debug", "timeout": null })).is_ok());
assert!(schema.validate(&serde_json::json!({ "log-level": "debug", "extra": 1 })).is_err());
```

**注意**

- `schemars` 的字段名遵循 `serde` 属性；schema 与反序列化字段名保持一致。
- 如果希望未知字段校验失败，必须在类型上使用 `#[serde(deny_unknown_fields)]`。
- `Option<T>` 的嵌套对象支持环境变量路径映射；细节见[嵌套配置指南](#8-嵌套配置指南)。
- `for_type` 生成的文档可通过 `document()` 导出或再次 `from_json_schema` 编译。

### `ConfigSchema::from_json_file`

```rust
pub fn from_json_file(path: impl AsRef<Path>) -> Result<Self, ConfigError>
```

从文件读取 JSON Schema 并编译。

**参数**

- `path`：schema 文件路径。

**返回**

- 读取、解析、编译成功：`Ok(ConfigSchema)`。

**错误**

| 场景 | 错误 |
| :--- | :--- |
| 文件不存在、无权限、不是 UTF-8 | `ConfigError::ReadFile { path, source }` |
| 文件超过 8 MiB | `ConfigError::FileTooLarge { path, max_bytes, actual_bytes }` |
| 文件内容不是合法 JSON | `ConfigError::ParseFile { path, format: Json, source }` |
| JSON 合法但不是有效 schema | `ConfigError::InvalidSchema { detail, source }` |

**注意**

- 该接口固定按 JSON 解析，不根据扩展名切换格式。
- schema 引用仍受离线限制：只支持同文档本地 `$ref`。

### `ConfigSchema::document`

```rust
pub fn document(&self) -> &serde_json::Value
```

返回原始 schema 文档。

**用途**

- 导出 schema 给编辑器补全、文档生成或外部工具。
- 调试生成的 schema。
- 将 `for_type` 生成的文档保存后再通过 `from_json_schema` 重新编译。

**示例**

```rust
use rustex_core::config::ConfigSchema;
use serde_json::json;

let document = json!({
    "type": "object",
    "properties": { "name": { "type": "string" } }
});
let schema = ConfigSchema::from_json_schema(document.clone())?;

assert_eq!(schema.document(), &document);
```

### `ConfigSchema::validate`

```rust
pub fn validate(&self, value: &serde_json::Value)
    -> Result<(), Vec<ConfigViolation>>
```

校验一个 JSON 值。

**参数**

- `value`：待校验的 JSON 值。

**返回**

- 校验通过：`Ok(())`。
- 校验失败：`Err(Vec<ConfigViolation>)`，包含**全部**违规项，不是遇到第一条就返回。

**语义**

- 每个违规项包含：
  - 实例 JSON Pointer（`ConfigViolation::instance_path`）
  - schema JSON Pointer（`ConfigViolation::schema_path`）
  - 校验器消息（`ConfigViolation::message`）
- JSON Pointer 遵循 RFC 6901：`~` 转义为 `~0`，`/` 转义为 `~1`。
- 根路径内部存储为空字符串，`Display` 展示为 `<root>`。
- `additionalProperties: false` 是对象级关键字，但本 API 会把它展开为**每个额外字段一条违规**，实例路径指向具体字段（如 `/extra`、`/a~1b`）。

**示例**

```rust
use rustex_core::config::ConfigSchema;
use serde_json::json;

let schema = ConfigSchema::from_json_schema(json!({
    "type": "object",
    "required": ["name", "port"],
    "additionalProperties": false,
    "properties": {
        "name": { "type": "string" },
        "port": { "type": "integer", "minimum": 1 }
    }
}))?;

let violations = schema
    .validate(&json!({ "name": 1, "port": 0, "extra": true }))
    .expect_err("三个字段均违规");

assert!(violations.iter().any(|v| v.instance_path() == "/name"));
assert!(violations.iter().any(|v| v.instance_path() == "/port"));
assert!(violations.iter().any(|v| v.instance_path() == "/extra"));
```

### `ConfigSchema` 使用建议

- 在应用启动时构造一次，通过 `Clone` 在多个加载器/线程间复用。
- 不要把 `ConfigSchema` 的构造放在每次请求的热路径中。
- 导出 schema 时注意其中可能包含内部 `$defs`；编辑器支持 Draft 2020-12 即可。

---

## 4.3 `ConfigLoader`

```rust
pub struct ConfigLoader {
    // 私有字段
}
```

分层配置构建器。所有构建方法都消耗并返回 `Self`，支持链式调用。

**trait**

- `Debug`
- `Send + Sync`

**生命周期**

1. `new(schema)` 创建空加载器。
2. 通过 `layer` / `file` / `env` / `env_from_process` 追加层。
3. 调用 `load_value` 或 `load` 一次完成读取、合并、校验与反序列化。

加载器不实现 `Clone`。如需重复加载，重新构建，或复用 `ConfigSchema::clone()`。

### `ConfigLoader::new`

```rust
pub fn new(schema: ConfigSchema) -> Self
```

使用已编译的 schema 创建空加载器。

**参数**

- `schema`：已编译的 `ConfigSchema`。

**返回**

- 不含任何配置层的加载器。

**注意**

- 构造本身不做 I/O、不做校验。
- 直接对空加载器调用 `load_value` 时，会用空对象 `{}` 执行 schema 校验；若 schema 有必填字段，会返回 `Validation`。

### `ConfigLoader::layer`

```rust
pub fn layer(self, value: serde_json::Value) -> Self
```

追加一个内联 JSON 值层。

**参数**

- `value`：该层的 JSON 值，通常为对象。

**返回**

- 追加该层后的加载器。

**注意**

- 输入值按所有权保存在加载器中，加载时直接使用；不会原地修改调用方的值。
- 层顺序决定优先级：后加入的层覆盖先加入的层。
- 如果 `value` 不是对象，会整体替换当前根值；后续对象层可再替换为对象。
- 常用于 YAML/INI 等外部格式解析后的注入。

**示例**

```rust
use rustex_core::config::{ConfigLoader, ConfigSchema};
use serde_json::json;

let schema = ConfigSchema::from_json_schema(json!({ "type": "object" }))?;
let value = ConfigLoader::new(schema)
    .layer(json!({ "name": "rustex" }))
    .load_value()?;

assert_eq!(value["name"], "rustex");
```

### `ConfigLoader::file`

```rust
pub fn file(self, path: impl Into<std::path::PathBuf>) -> Self
```

追加一个 JSON 或 TOML 配置文件层。

**参数**

- `path`：配置文件路径，扩展名必须是 `.json` 或 `.toml`（ASCII 大小写不敏感）。

**返回**

- 追加该层后的加载器。

**注意**

- 文件在 `load` / `load_value` 时才读取；构建加载器不会产生 I/O 错误。
- 构造后删除文件，加载时会得到 `ReadFile`。
- 扩展名未知时先返回 `UnsupportedFormat`，不会尝试读取文件。
- 文件内容必须是有效 UTF-8。
- JSON 文件根可以是对象、数组或标量，但最终要满足 schema。
- TOML 文件根始终是表，转换为 JSON 对象。

**示例**

```rust
use rustex_core::config::{ConfigLoader, ConfigSchema};
use serde_json::json;

let schema = ConfigSchema::from_json_schema(json!({ "type": "object" }))?;
let value = ConfigLoader::new(schema)
    .file("config.toml")
    .load_value()?;
let _ = value;
```

### `ConfigLoader::env`

```rust
pub fn env<I, K, V>(self, prefix: impl Into<String>, vars: I) -> Self
where
    I: IntoIterator<Item = (K, V)>,
    K: Into<String>,
    V: Into<String>,
```

追加一个环境变量层。

**参数**

- `prefix`：环境变量前缀，必须非空；建议包含结尾下划线，如 `RUSTEX_`。
- `vars`：变量名与值的迭代器。可传入数组、`Vec`、`std::env::vars()` 的过滤结果等。

**返回**

- 追加环境层后的加载器。

**注意**

- 输入在调用本方法时冻结为拥有所有权的 `String`；后续外部变化不影响该层。
- 只处理名称以 `prefix` 开头（区分大小写）的变量，其余变量忽略。
- 变量名去掉前缀后按 `__` 分割路径段。
- 路径段不能为空。
- 每个环境变量只映射到一个路径。
- 同一环境变量层内，同一路径重复映射或父子路径同时赋值会被拒绝。
- 不同 `.env()` 层之间不视为冲突，按层顺序覆盖（后加入的层优先）。
- 错误信息只包含变量名、稳定错误码与原因，不包含变量原始值。
- 路径展开规则见[第 6 节](#6-环境变量映射规则)。

**示例**

```rust
use rustex_core::config::{ConfigLoader, ConfigSchema};
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Deserialize, JsonSchema)]
struct Server {
    port: u16,
}

let schema = ConfigSchema::for_type::<Server>()?;
let server: Server = ConfigLoader::new(schema)
    .env("RUSTEX_", [("RUSTEX_PORT", "8080")])
    .load()?;

assert_eq!(server.port, 8080);
```

### `ConfigLoader::env_from_process`

```rust
pub fn env_from_process(self, prefix: impl Into<String>) -> Self
```

追加当前进程的环境变量层。

**参数**

- `prefix`：环境变量前缀，必须非空。

**返回**

- 追加进程环境层后的加载器。

**注意**

- 在调用时对 `std::env::vars_os()` 做快照。
- 名称或值不是有效 Unicode 的变量会被跳过；因为这些值无法无损映射为 JSON 字符串。
- 其余行为与 `env` 相同。
- 适合生产环境；测试中建议使用 `env` 显式注入，避免进程环境影响测试。

### `ConfigLoader::load_value`

```rust
pub fn load_value(self) -> Result<serde_json::Value, ConfigError>
```

读取、合并、校验全部配置层，返回通过校验的 JSON 值。

**返回**

- 通过 schema 校验的合并结果。

**错误**

| 场景 | 错误 |
| :--- | :--- |
| 文件扩展名不支持 | `ConfigError::UnsupportedFormat { path }` |
| 文件读取失败 | `ConfigError::ReadFile { path, source }` |
| 文件超过 8 MiB | `ConfigError::FileTooLarge { path, max_bytes, actual_bytes }` |
| 输入嵌套深度超过 128 层 | `ConfigError::MergeDepthExceeded { depth, max }` |
| JSON/TOML 解析失败 | `ConfigError::ParseFile { path, format, source }` |
| 环境变量前缀为空 | `ConfigError::EmptyEnvPrefix` |
| 环境变量映射/冲突/类型转换失败 | `ConfigError::EnvMapping { variable, code }` |
| 合并结果未通过 schema 校验 | `ConfigError::Validation { violations }` |

**语义**

- 校验在全部层合并完成后执行。
- 校验失败不会返回任何部分结果。
- 返回值是普通 `serde_json::Value`，适合需要动态处理的调用方。

### `ConfigLoader::load`

```rust
pub fn load<T: serde::de::DeserializeOwned>(self) -> Result<T, ConfigError>
```

加载、合并、校验并反序列化为强类型配置。

**参数**

- `T`：目标配置类型，必须实现 `DeserializeOwned`。

**返回**

- 反序列化成功的配置对象。

**错误**

- 包含 `load_value` 的全部错误。
- 若值通过了 schema 校验但仍无法反序列化为 `T`，返回 `ConfigError::Deserialize { source }`。
- 失败时不存在部分构造的配置对象。

**示例**

```rust
use rustex_core::config::{ConfigLoader, ConfigSchema};
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Deserialize, JsonSchema)]
struct AppConfig {
    name: String,
}

let schema = ConfigSchema::for_type::<AppConfig>()?;
let config: AppConfig = ConfigLoader::new(schema)
    .layer(serde_json::json!({ "name": "rustex" }))
    .load()?;

assert_eq!(config.name, "rustex");
```

**为什么会出现 `Deserialize`？**

Schema 校验只能证明 JSON 值满足 schema，不一定能证明它能反序列化为目标 Rust 类型。例如：

- schema 中 `port` 是 `string`，但目标字段是 `u16`。
- 自定义 `Deserialize` 实现有额外约束。
- `serde` 属性与 schema 生成属性不一致。

这类错误保留 serde 根因，可通过 `std::error::Error::source()` 获取。

---

## 4.4 `ConfigViolation`

```rust
pub struct ConfigViolation {
    // 私有字段
}
```

单条 JSON Schema 校验违规。

**trait**

`Debug`、`Clone`、`PartialEq`、`Eq`、`Display`。

### 访问器

```rust
pub fn instance_path(&self) -> &str
pub fn schema_path(&self) -> &str
pub fn message(&self) -> &str
```

| 方法 | 返回 |
| :--- | :--- |
| `instance_path` | 实例 JSON Pointer；根路径为空字符串 `""` |
| `schema_path` | 触发违规的 schema JSON Pointer |
| `message` | 校验器给出的错误消息 |

### `Display`

格式：

```text
<instance>: <message> (schema: <schema>)
```

根路径展示为 `<root>`：

```text
<root>: 缺少必填字段 (schema: <root>)
/name: 1 is not of type "string" (schema: /properties/name/type)
```

### JSON Pointer 转义

| 原始字符 | 转义 |
| :--- | :--- |
| `~` | `~0` |
| `/` | `~1` |

例如字段 `a/b` 的违规路径是 `/a~1b`，字段 `a~b` 是 `/a~0b`。

### 示例

```rust
use rustex_core::config::ConfigSchema;
use serde_json::json;

let schema = ConfigSchema::from_json_schema(json!({
    "type": "object",
    "properties": { "port": { "type": "integer", "maximum": 65535 } }
}))?;

let violations = schema
    .validate(&json!({ "port": 70000 }))
    .expect_err("port 超出范围");

assert_eq!(violations[0].instance_path(), "/port");
assert!(!violations[0].message().is_empty());
assert!(violations[0].to_string().contains("/port"));
```

---

## 4.5 `ConfigError`

```rust
#[non_exhaustive]
pub enum ConfigError {
    InvalidSchema {
        detail: String,
        source: Box<dyn std::error::Error + Send + Sync + 'static>,
    },
    ReadFile { path: PathBuf, source: std::io::Error },
    UnsupportedFormat { path: PathBuf },
    FileTooLarge {
        path: PathBuf,
        max_bytes: u64,
        actual_bytes: u64,
    },
    MergeDepthExceeded { depth: usize, max: usize },
    ParseFile {
        path: PathBuf,
        format: ConfigFormat,
        source: Box<dyn std::error::Error + Send + Sync + 'static>,
    },
    Validation { violations: Vec<ConfigViolation> },
    EnvMapping { variable: String, code: EnvErrorCode },
    EmptyEnvPrefix,
    Deserialize { source: serde_json::Error },
}
```

配置基础设施的统一错误类型。所有可预期失败均以本类型返回。

`EnvMapping` 的 `code` 为 `EnvErrorCode`（结构化具体原因），其 `as_str()` 返回稳定代码，`message()` 返回中文原因；`ConfigError::code()` 返回类别枚举 `ConfigErrorCode`。

> 迁移提示：`EnvMapping` 的 `reason: String` 已改为 `code: EnvErrorCode`；需要原始原因文本时使用 `code.message()`，需要稳定代码时使用 `code.as_str()`。该变更为破坏性变更；`0.1.0` 尚未发布，无弃用版本，后续发布时按 `0.1.0` 的迁移指引处理。

`EnvErrorCode` 的完整 30 项稳定码表见
[`docs/spec/rustex-core/config.md` 的 2.1 节](../../spec/rustex-core/config.md#21-稳定错误码分类fc-err-009)；
下表仅列常用示例，契约是完整列表的唯一真实来源。

### 变体说明

| 变体 | 触发场景 | 关键字段 | `source()` |
| :--- | :--- | :--- | :--- |
| `InvalidSchema` | JSON Schema 无法编译，或引用离线不可解析资源 | `detail`、`source` | JSON Schema 编译错误 |
| `ReadFile` | 文件读取失败、不是 UTF-8、路径是目录等 | `path`、`source` | `io::Error` |
| `UnsupportedFormat` | 扩展名不是 `.json` / `.toml` | `path` | 无 |
| `FileTooLarge` | 配置文件超过 8 MiB | `path`、`max_bytes`、`actual_bytes` | 无 |
| `MergeDepthExceeded` | 配置层输入嵌套深度超过 128 | `depth`、`max` | 无 |
| `ParseFile` | JSON/TOML 解析失败，或 TOML 无法无损转 JSON | `path`、`format`、`source` | 底层解析/转换错误 |
| `Validation` | 合并结果未通过 schema 校验 | `violations` | 无 |
| `EnvMapping` | 环境变量路径/类型转换/冲突失败 | `variable`、`code` | 无 |
| `EmptyEnvPrefix` | `env` / `env_from_process` 传入空前缀 | — | 无 |
| `Deserialize` | 已通过校验但无法反序列化为目标类型 | `source` | `serde_json::Error` |

### 错误码（ErrorCode）

错误处理统一使用稳定错误码，禁止在业务路径中拼接裸字符串再抛出：

- `rustex_core::error::ErrorCode`：跨模块统一的错误码 newtype。
- `rustex_core::error::ErrorCodeProvider`：错误类型实现该 trait 后，可通过 `error_code()` 获取统一错误码。
- `ConfigErrorCode`：`ConfigError` 的类别代码，由 `ConfigError::code()` 返回。
- `EnvErrorCode`：`EnvMapping` 的具体原因代码，由 `EnvErrorCode::as_str()` 返回稳定代码，`message()` 返回中文原因。

`EnvErrorCode` 的公开接口：

```rust
pub fn as_str(&self) -> &'static str
pub fn message(&self) -> String
```

`EnvErrorCode` 还实现了 `ErrorCodeProvider`，可通过 `error_code()` 获取统一 `ErrorCode`。

```rust
pub const fn code(&self) -> ConfigErrorCode
pub fn error_code(&self) -> rustex_core::error::ErrorCode // ErrorCodeProvider
```

| 错误类别 | `ConfigErrorCode` | 字符串代码 |
| :--- | :--- | :--- |
| schema 无效 | `InvalidSchema` | `CONFIG_INVALID_SCHEMA` |
| 文件读取失败 | `ReadFile` | `CONFIG_READ_FILE` |
| 扩展名不支持 | `UnsupportedFormat` | `CONFIG_UNSUPPORTED_FORMAT` |
| 文件超过 8 MiB | `FileTooLarge` | `CONFIG_FILE_TOO_LARGE` |
| 输入嵌套深度超过 128 层 | `MergeDepthExceeded` | `CONFIG_MERGE_DEPTH_EXCEEDED` |
| 文件解析失败 | `ParseFile` | `CONFIG_PARSE_FILE` |
| 校验失败 | `Validation` | `CONFIG_VALIDATION` |
| 环境变量映射失败 | `EnvMapping` | `CONFIG_ENV_MAPPING` |
| 环境变量前缀为空 | `EmptyEnvPrefix` | `CONFIG_EMPTY_ENV_PREFIX` |
| 反序列化失败 | `Deserialize` | `CONFIG_DESERIALIZE` |

`EnvMapping` 的 `EnvErrorCode` 进一步区分具体原因。下表仅列常用示例；完整 30 项见[契约 2.1 节](../../spec/rustex-core/config.md#21-稳定错误码分类fc-err-009)：

| 原因 | 字符串代码 |
| :--- | :--- |
| 去掉前缀后变量名为空 | `CONFIG_ENV_EMPTY_KEY` |
| 路径段为空 | `CONFIG_ENV_EMPTY_SEGMENT` |
| 路径段数超限 | `CONFIG_ENV_PATH_TOO_DEEP` |
| 未知属性 | `CONFIG_ENV_UNKNOWN_KEY` |
| 属性名歧义 | `CONFIG_ENV_AMBIGUOUS_KEY` |
| 路径重叠 | `CONFIG_ENV_PATH_CONFLICT` |
| 整数转换失败 | `CONFIG_ENV_INVALID_INTEGER` |
| 布尔转换失败 | `CONFIG_ENV_INVALID_BOOLEAN` |
| JSON 数字转换失败 | `CONFIG_ENV_INVALID_NUMBER` |
| 容器转换失败 | `CONFIG_ENV_INVALID_CONTAINER` |

```rust
use rustex_core::config::ConfigError;
use rustex_core::error::ErrorCodeProvider;

let error = ConfigError::EmptyEnvPrefix;
assert_eq!(error.code().as_str(), "CONFIG_EMPTY_ENV_PREFIX");
assert_eq!(error.error_code().as_str(), "CONFIG_EMPTY_ENV_PREFIX");
```

### `ConfigError::violations`

```rust
pub fn violations(&self) -> Option<&[ConfigViolation]>
```

- 若错误是 `Validation`，返回全部违规项。
- 其他错误返回 `None`。

### `#[non_exhaustive]`

由于枚举标注了 `#[non_exhaustive]`，外部 crate 的 `match` 必须包含兜底分支：

```rust
use rustex_core::config::{ConfigError, ConfigLoader, ConfigSchema};
use serde_json::json;

let schema = ConfigSchema::from_json_schema(json!({ "type": "object" }))?;
let result = ConfigLoader::new(schema)
    .env("APP_", [("APP_UNKNOWN", "1")])
    .load_value();

match result {
    Ok(value) => println!("ok: {value}"),
    Err(ConfigError::Validation { violations }) => {
        for violation in violations {
            eprintln!("{violation}");
        }
    }
    Err(ConfigError::EnvMapping { variable, code }) => {
        eprintln!("环境变量 {variable} 映射失败：{code}");
    }
    Err(other) => eprintln!("配置加载失败：{other}"),
}
```

### 错误信息与防泄漏

- `EnvMapping` 的消息只包含变量名、稳定错误码与原因，不包含变量原始值。
- `ConfigError` 的 `Debug` 输出同样不会包含环境变量原始值。
- `Validation` 的消息来自 JSON Schema 校验器，可能包含实例值；不要把敏感值直接放进会产生校验错误的字段，或在上层做脱敏。
- `ReadFile` / `ParseFile` 的 `Display` 包含根因摘要；所有含 `source` 的错误均可通过 `source()` 链式追踪。

### 错误匹配示例

```rust
use std::error::Error;

use rustex_core::config::{ConfigError, ConfigLoader, ConfigSchema};

fn load(schema: ConfigSchema) -> Result<serde_json::Value, ConfigError> {
    ConfigLoader::new(schema)
        .file("config.toml")
        .load_value()
}

fn describe(error: &ConfigError) -> String {
    match error {
        ConfigError::ReadFile { path, .. } => format!("读取失败：{}", path.display()),
        ConfigError::ParseFile { path, format, .. } => {
            format!("解析失败：{}（{format}）", path.display())
        }
        ConfigError::Validation { violations } => {
            format!("校验失败，共 {} 项", violations.len())
        }
        ConfigError::EnvMapping { variable, code } => {
            format!("环境变量 {variable}：{code}")
        }
        other => other.to_string(),
    }
}
```

---

## 5. 配置层与合并规则

### 5.1 层顺序

```rust
let config = ConfigLoader::new(schema)
    .layer(json!({ "a": 1, "b": { "x": 1 } })) // 第 1 层
    .file("overlay.toml")                      // 第 2 层
    .env("APP_", [("APP_A", "3")])             // 第 3 层
    .load_value()?;
```

优先级：

```text
第 1 层 < 第 2 层 < 第 3 层
```

后加入的层覆盖先加入的层。

### 5.2 深度合并示例

基础层：

```json
{
  "server": {
    "host": "localhost",
    "port": 8000
  },
  "tags": ["a", "b"]
}
```

覆盖层：

```json
{
  "server": {
    "port": 9000
  },
  "tags": ["c"]
}
```

结果：

```json
{
  "server": {
    "host": "localhost",
    "port": 9000
  },
  "tags": ["c"]
}
```

规则：

- `server` 是对象 + 对象 → 递归合并。
- `host` 未被覆盖 → 保留。
- `tags` 是数组 + 数组 → 整体替换，不保留 `"a"`、`"b"`。

### 5.3 `null` 语义

```json
// 基础层
{ "timeout": 30 }
```

```json
// 覆盖层
{ "timeout": null }
```

结果：

```json
{ "timeout": null }
```

`null` 是普通值，不是删除指令。若目标类型是 `Option<T>`，反序列化后得到 `None`。

### 5.4 非对象根值

```rust
let schema = ConfigSchema::from_json_schema(json!({}))?;

let value = ConfigLoader::new(schema)
    .layer(json!({ "a": 1 }))
    .layer(json!([1, 2, 3]))
    .load_value()?;

assert_eq!(value, json!([1, 2, 3]));
```

对象被数组整体替换；反过来数组也可以被对象整体替换。

### 5.5 同一路径跨层覆盖

```rust
use rustex_core::config::{ConfigLoader, ConfigSchema};
use serde_json::json;

let schema = ConfigSchema::from_json_schema(json!({
    "type": "object",
    "additionalProperties": false,
    "properties": { "value": { "type": "string" } }
}))?;

let value = ConfigLoader::new(schema)
    .env("APP_", [("APP_VALUE", "first")])
    .env("APP_", [("APP_VALUE", "second")])
    .load_value()?;

assert_eq!(value, json!({ "value": "second" }));
```

不同 `.env()` 层之间遵循层顺序；同一 `.env()` 层内重复路径才会被拒绝。

---

## 6. 环境变量映射规则

### 6.1 前缀

```text
APP_SERVER__PORT=8080
└─前缀─┘└──路径──┘
```

- 前缀必须非空，否则 `EmptyEnvPrefix`。
- 前缀匹配区分大小写：前缀 `APP_` 不会匹配 `app_PORT`。
- 只有匹配前缀的变量参与映射，其余变量静默忽略。
- 去掉前缀后必须还有内容，否则 `EnvMapping`。
- 建议前缀以 `_` 结尾，避免不同前缀互相误匹配。

### 6.2 路径分隔符

- 使用 `__`（两个下划线）表示层级。
- 单个 `_` 属于属性名的一部分。
- 路径段数上限为 64；超过上限返回 `EnvMapping`（整层不产生部分结果）。
- 分割后任何一段为空都会报错：

```text
APP_SERVER____PORT   # 中间出现空段 → EnvMapping
APP_                 # 去掉前缀后为空 → EnvMapping
```

### 6.3 属性名匹配

解析顺序：

1. **精确匹配**：环境变量路径段与 schema `properties` 名完全一致。
2. **归一化匹配**：忽略 ASCII 大小写与 `_` / `-` 后比较。
3. 若归一化命中多个属性 → `EnvMapping` 歧义错误。
4. 未命中且 schema 声明了 `properties`、又未显式允许 `additionalProperties` → 拒绝未知键。

示例：

| schema 属性 | 环境变量路径段 | 结果 |
| :--- | :--- | :--- |
| `log-level` | `LOG_LEVEL` | 匹配（归一化） |
| `log-level` | `log-level` | 精确匹配 |
| `db_url` | `DB_URL` | 若同时存在 `dburl` → 歧义错误 |
| `server` | `SERVER` | 匹配（ASCII 大小写） |
| `配置` | `配置` | 精确匹配（非 ASCII 不做大小写折叠） |

实际写入环境层的键使用 **schema 中的属性名**，不是原始环境变量段。例如 `APP_LOG_LEVEL` 会写入 `{"log-level": "..."}`。

### 6.4 `additionalProperties` 语义

| schema 声明 | 未知键处理 |
| :--- | :--- |
| 有 `properties`，无 `additionalProperties` | **拒绝**（比 JSON Schema 默认更严格，用于拦截拼写错误） |
| `additionalProperties: true` | 允许，值为 JSON 解析或字符串 |
| `additionalProperties: { ... }` | 允许，并按该子 schema 继续解析路径与类型 |
| `additionalProperties: false` | 拒绝 |
| 无 `properties`，无 `additionalProperties` | 允许任意键（`type: object` 视为开放对象） |

环境变量路径映射只读取 `properties`、`additionalProperties` 与同文档本地 `$ref`；
`patternProperties`、`if`/`then`/`else` 等关键字不参与展开（见 [11.3](#113-明确限制)）。

### 6.5 本地 `$ref`

支持同文档本地引用：

```json
{
  "type": "object",
  "properties": {
    "server": { "$ref": "#/$defs/Server" }
  },
  "$defs": {
    "Server": {
      "type": "object",
      "properties": {
        "port": { "type": "integer" }
      }
    }
  }
}
```

```text
APP_SERVER__PORT=8080
```

`$ref` 链会递归解析；纯循环引用会返回 `EnvMapping`（解析层数超限）。JSON Pointer 中的 `~1` / `~0` 转义也受支持。

### 6.6 可空对象与 `anyOf` / `oneOf`

`Option<Struct>` 通常生成：

```json
{
  "anyOf": [
    { "$ref": "#/$defs/Struct" },
    { "type": "null" }
  ]
}
```

本模块支持**仅含一个非 null 分支**的 `anyOf` / `oneOf`：

```text
APP_SERVER__HOST=db
APP_SERVER__PORT=5432
```

也支持：

```text
APP_SERVER=null                      # JSON null
APP_SERVER={"host":"db","port":5432} # JSON 文本
```

以下情况仍不支持路径展开，应在**上层属性**注入 JSON 文本：

- `allOf`
- 包含多个非 null 分支的 `anyOf` / `oneOf`

```text
APP_SERVER={"host":"db","port":5432}
```

### 6.7 数组

环境变量路径不支持数组下标：

```text
# 不支持
APP_ITEMS__0__NAME=first
```

应在数组属性上整体注入 JSON 文本：

```text
APP_ITEMS=[{"name":"first"},{"name":"second"}]
```

### 6.8 冲突检测

同一环境变量层内：

```text
APP_SERVER={"port":1}
APP_SERVER__PORT=2
```

父子路径同时赋值 → `EnvMapping`（重叠路径）。

```text
APP_SERVER__PORT=1
APP_server__port=2
```

归一化后同一路径 → `EnvMapping`（重叠路径）。

冲突检测在插入前统一进行，与变量顺序无关。不同 `.env()` 层之间不报冲突，按层顺序覆盖。

### 6.9 值转换

见[第 7 节](#7-类型转换规则)。

### 6.10 进程环境

```rust
let loader = ConfigLoader::new(schema).env_from_process("APP_");
```

- 调用时快照 `vars_os()`。
- 名称或值不是有效 Unicode 的变量跳过。
- 其余变量按 `env` 规则处理。
- 生产环境常用；测试建议显式 `env` 注入，避免受机器环境影响。

---

## 7. 类型转换规则

环境变量原始值都是字符串，`ConfigLoader` 根据叶子 schema 的 `type` 转换为 JSON 值。

### 7.1 显式类型

| schema `type` | 接受格式 | 示例 | 结果 |
| :--- | :--- | :--- | :--- |
| `string` | 任意原文，不做 trim | `"  原样  "` | `"  原样  "` |
| `boolean` | trim 后大小写不敏感 `true` / `false` | `" TrUe "` | `true` |
| `integer` | trim 后十进制整数，支持可选 `+`、前导零；i64/u64 | `" +0042 "` | `42` |
| `number` | trim 后合法 JSON 数字，支持指数、负数、`-0` | `"1e2"` | `100.0` |
| `array` | trim 后 JSON 数组文本 | `'[1,2]'` | `[1,2]` |
| `object` | trim 后 JSON 对象文本 | `'{"a":1}'` | `{"a":1}` |
| `null` | trim 后仅字面量 `null` | `" null "` | `null` |

### 7.2 整数边界

- 接受 `i64::MIN` 到 `u64::MAX` 的十进制整数。
- `u64::MAX` 可表示；`u64::MAX + 1` 返回 `EnvMapping`。
- `i64::MIN - 1` 同样返回 `EnvMapping`。
- 不接受小数、`NaN`、`Infinity`、十六进制等。
- 类型化反序列化时仍需目标类型能容纳该值（如 `u16` 超出范围会由 schema `maximum` 或 serde 报错）。

### 7.3 联合类型

schema：

```json
{ "type": ["integer", "string"] }
```

| 原始值 | 结果 | 原因 |
| :--- | :--- | :--- |
| `"12"` | `12`（number） | JSON 可解析且匹配 integer |
| `"twelve"` | `"twelve"`（string） | JSON 不可解析，回退 string |
| `"true"` | `"true"`（string） | JSON 解析为 boolean，但不在联合类型中，回退 string |

若联合类型不包含 `string` 且无法匹配任何可解析类型 → `EnvMapping`。

### 7.4 可空类型

```json
{ "type": ["integer", "null"] }
```

| 原始值 | 结果 |
| :--- | :--- |
| `"30"` | `30` |
| `"null"` | `null` |
| `" null "` | `null`（前后空白忽略） |

### 7.5 可空 `anyOf` / `oneOf`

```json
{
  "anyOf": [
    { "type": "string" },
    { "type": "null" }
  ]
}
```

| 原始值 | 结果 |
| :--- | :--- |
| `"42"` | `"42"`（按 string 分支，不转数字） |
| `"null"` | `null` |

仅含一个非 null 分支时按该分支类型转换。

### 7.6 无 `type`

| schema 形态 | 处理 |
| :--- | :--- |
| `const` 是字符串 | 保留原文 |
| `const` 是非字符串 | 先按 JSON 解析，失败保留原文 |
| `enum` 全部是字符串 | 保留原文 |
| `enum` 含非字符串 | 先按 JSON 解析，失败保留原文 |
| 无 `const` / `enum` | 先按 JSON 解析，失败保留原文 |

示例：

```json
{ "const": "007" }
```

```text
APP_CODE=007  →  "007"（string）
```

```json
{ "const": 7 }
```

```text
APP_COUNT=7  →  7（number）
```

### 7.7 转换失败

显式类型转换失败返回 `ConfigError::EnvMapping`，不会静默回退：

```text
APP_PORT=abc       → 期望 integer
APP_ENABLED=yes    → 期望 boolean
APP_TAGS=[1,       → 期望 array
APP_RATIO=NaN      → 期望 number
```

### 7.8 容器内容延迟校验

`array` / `object` 的环境变量只做“JSON 文本 → JSON 值”转换；内部元素类型由最终 schema 校验：

```json
{
  "tags": {
    "type": "array",
    "items": { "type": "integer" }
  }
}
```

```text
APP_TAGS=["1","2"]
```

转换成功得到字符串数组，随后校验失败，返回 `Validation`，实例路径为 `/tags/0`、`/tags/1`。

---

## 8. 嵌套配置指南

### 8.1 支持矩阵

| Rust / schema 形态 | 环境变量路径 | 说明 |
| :--- | :--- | :--- |
| 嵌套结构体 `Outer { inner: Inner }` | `APP_OUTER__INNER__FIELD` | 支持最多 64 层路径（超限返回 `EnvMapping`） |
| 深层 `$ref` 链 | 同上 | 自动解析 `$defs` |
| 根 schema 是本地 `$ref` | 同上 | 支持 |
| 根配置是 `Option<T>` | 同上 | 单非 null 分支展开 |
| `HashMap<String, Struct>` | `APP_MAP__KEY__FIELD` | 动态键原样保留，区分大小写 |
| `HashMap<String, HashMap<String, T>>` | `APP_MAP__A__B__FIELD` | 支持多层映射 |
| `Option<Struct>` | `APP_FIELD__SUB=...` | 支持路径与 `APP_FIELD=null` |
| `Option<HashMap<...>>` | `APP_FIELD__KEY__SUB=...` | 支持 |
| `Option<Enum>` | `APP_FIELD=variant` / `null` | 支持 |
| 递归 `Option<Box<T>>` | `APP_ROOT__CHILD__CHILD__VALUE=...` | 支持有限深度路径 |
| `Vec<Struct>` | `APP_ITEMS='[...]'` | 支持整体 JSON 文本；不支持 `__0__` |
| `Option<Vec<Struct>>` | `APP_ITEMS='[...]'` / `null` | 支持 |
| `Vec<Vec<T>>` | `APP_MATRIX='[[1,2],[3]]'` | 支持整体 JSON 文本 |
| `Vec<Option<Struct>>` | `APP_ITEMS='[{...},null]'` | 支持整体 JSON 文本 |
| `HashMap<String, Option<Struct>>` | `APP_MAP__KEY__FIELD` 或 `APP_MAP__KEY=null` | 路径与 JSON 文本都支持 |
| `#[serde(flatten)]` | 字段提升到外层：`APP_FIELD` | schemars 将字段内联 |
| `#[serde(rename_all = "kebab-case")]` | `APP_LOG_LEVEL` 可匹配 `log-level` | 归一化匹配 |
| `allOf` / 多非 null 分支 `anyOf`/`oneOf` | 不支持路径展开 | 在上层属性注入 JSON 文本 |

### 8.2 深层结构体

```rust
use rustex_core::config::{ConfigLoader, ConfigSchema};
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Deserialize, JsonSchema)]
struct AppConfig {
    region: Region,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct Region {
    name: String,
    cluster: Cluster,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct Cluster {
    endpoint: String,
    database: Database,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct Database {
    host: String,
    port: u16,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let schema = ConfigSchema::for_type::<AppConfig>()?;

    let config: AppConfig = ConfigLoader::new(schema)
        .env("APP_", [
            ("APP_REGION__NAME", "eu"),
            ("APP_REGION__CLUSTER__ENDPOINT", "https://eu.example"),
            ("APP_REGION__CLUSTER__DATABASE__HOST", "db"),
            ("APP_REGION__CLUSTER__DATABASE__PORT", "5432"),
        ])
        .load()?;

    assert_eq!(config.region.cluster.database.port, 5432);
    Ok(())
}
```

### 8.3 可空嵌套对象

```rust
#[derive(Debug, Deserialize, JsonSchema)]
struct AppConfig {
    backup: Option<Database>,
}
```

```text
APP_BACKUP__HOST=backup-db
APP_BACKUP__PORT=5432
```

或整体关闭：

```text
APP_BACKUP=null
```

或注入 JSON 文本：

```text
APP_BACKUP={"host":"backup-db","port":5432}
```

### 8.4 嵌套映射

```rust
use std::collections::HashMap;

#[derive(Debug, Deserialize, JsonSchema)]
struct AppConfig {
    services: HashMap<String, Service>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct Service {
    host: String,
    port: u16,
}
```

```text
APP_SERVICES__API__HOST=api.example
APP_SERVICES__API__PORT=8080
APP_SERVICES__Worker__HOST=worker.example
APP_SERVICES__Worker__PORT=9090
```

动态映射键 `API`、`Worker` 原样保留并区分大小写。

### 8.5 嵌套数组

```rust
#[derive(Debug, Deserialize, JsonSchema)]
struct AppConfig {
    replicas: Vec<Replica>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct Replica {
    host: String,
    weight: u16,
}
```

支持整体替换：

```text
APP_REPLICAS=[{"host":"r1","weight":1},{"host":"r2","weight":2}]
```

不支持：

```text
APP_REPLICAS__0__HOST=r1
```

### 8.6 `serde(flatten)`

```rust
use rustex_core::config::{ConfigLoader, ConfigSchema};
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Deserialize, JsonSchema)]
struct AppConfig {
    #[serde(flatten)]
    common: Common,
    extra: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct Common {
    name: String,
    port: u16,
}

let schema = ConfigSchema::for_type::<AppConfig>()?;
let config: AppConfig = ConfigLoader::new(schema)
    .env("APP_", [
        ("APP_NAME", "rustex"),
        ("APP_PORT", "8080"),
        ("APP_EXTRA", "extra"),
    ])
    .load()?;

assert_eq!(config.common.name, "rustex");
```

`flatten` 字段在 schema 中被内联，因此不需要额外层级。

### 8.7 递归结构

```rust
#[derive(Debug, Deserialize, JsonSchema)]
struct TreeNode {
    value: i32,
    #[serde(default)]
    child: Option<Box<TreeNode>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct AppConfig {
    root: TreeNode,
}
```

```text
APP_ROOT__VALUE=1
APP_ROOT__CHILD__VALUE=2
APP_ROOT__CHILD__CHILD__VALUE=3
```

路径深度上限为 64 层；数组属性仍应整体注入 JSON 文本。

### 8.8 嵌套验证错误路径

```json
{
  "region": {
    "cluster": {
      "database": {
        "port": "bad",
        "replicas": [
          { "weight": "bad" }
        ],
        "extra": 1
      }
    }
  }
}
```

违规实例路径示例：

```text
/region/cluster/database/port
/region/cluster/database/replicas/0/weight
/region/cluster/database/extra
```

`additionalProperties: false` 的额外字段会按字段展开，而不是只在父对象上报一条。

---

## 9. 文件格式与 TOML 转换

### 9.1 文件识别

- 扩展名 ASCII 大小写不敏感：`.json`、`.JSON`、`.Json`、`.toml`、`.ToMl` 均可。
- 无扩展名或未知扩展名 → `UnsupportedFormat`，不读取文件。
- 文件必须存在且可读、内容必须是有效 UTF-8。
- 文件在 `load` 时才读取。

### 9.2 JSON

- 使用 `serde_json` 解析。
- 支持对象、数组、标量根值。
- 空文件 → `ParseFile`。
- 重复键由 `serde_json` 处理（后者覆盖前者）。
- 数字范围受 `serde_json::Number` 限制；超出范围 → `ParseFile`。

### 9.3 TOML

| TOML 值 | 转换结果 |
| :--- | :--- |
| 字符串 | JSON string |
| 整数 | JSON number |
| 浮点数 | JSON number |
| 布尔 | JSON boolean |
| 数组 | JSON array |
| 表 | JSON object |
| 数组表 `[[items]]` | JSON array of objects |
| offset date-time | RFC 3339 字符串 |
| local date-time | TOML 原生文本字符串 |
| local date | TOML 原生文本字符串 |
| local time | TOML 原生文本字符串 |

拒绝的情况：

- `NaN`
- `+inf` / `inf`
- `-inf`

这些值无法表示为 JSON 数字，返回 `ParseFile`。

其他：

- 空 TOML 文件视为空对象 `{}`。
- TOML 重复键 → `ParseFile`。
- TOML 根始终是表，因此转换为 JSON 对象。

### 9.4 示例

`config.toml`：

```toml
name = "rustex"
port = 7000
tags = ["core"]

[server]
host = "localhost"
port = 8000

[[replicas]]
host = "r1"
weight = 1

[[replicas]]
host = "r2"
weight = 2
```

```rust
use rustex_core::config::{ConfigLoader, ConfigSchema};
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Deserialize, JsonSchema)]
struct AppConfig {
    name: String,
    port: u16,
    tags: Vec<String>,
    server: Server,
    replicas: Vec<Replica>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct Server {
    host: String,
    port: u16,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct Replica {
    host: String,
    weight: u16,
}

let schema = ConfigSchema::for_type::<AppConfig>()?;
let config: AppConfig = ConfigLoader::new(schema)
    .file("config.toml")
    .load()?;

assert_eq!(config.replicas.len(), 2);
```

### 9.5 YAML / 其他格式

本模块不解析 YAML。调用方可以自行解析后注入：

```rust
let yaml_value: serde_json::Value = serde_json::json!({
    "name": "rustex",
    "port": 8080
});

let config: AppConfig = ConfigLoader::new(schema)
    .layer(yaml_value)
    .load()?;
```

---

## 10. 校验与错误处理

### 10.1 校验时机

```text
所有层合并完成 → 校验 → 反序列化
```

这意味着：

- 必填字段可分散在不同层。
- 中间层可暂时缺失字段。
- 后面层可以修正前面层的错误值。
- 校验失败不会返回部分强类型配置。

### 10.2 收集全部违规

`ConfigSchema::validate` 和 `ConfigLoader::load_value` 都返回全部违规项，不 fail-fast。

```rust
let violations = schema
    .validate(&json!({ "name": 1, "port": "bad", "extra": true }))
    .expect_err("多个字段违规");

for violation in &violations {
    println!(
        "instance={} schema={} message={}",
        violation.instance_path(),
        violation.schema_path(),
        violation.message()
    );
}
```

### 10.3 额外字段

```json
{
  "type": "object",
  "additionalProperties": false,
  "properties": {
    "known": { "type": "integer" }
  }
}
```

值：

```json
{ "known": 1, "a/b": 2, "a~b": 3 }
```

违规实例路径：

```text
/a~1b
/a~0b
```

每个额外字段一条违规。

### 10.4 根路径

缺少根级必填字段时，实例路径为空字符串：

```rust
let violations = schema.validate(&json!({})).unwrap_err();
let root = violations.iter().find(|v| v.instance_path().is_empty()).unwrap();
assert!(root.to_string().starts_with("<root>:"));
```

### 10.5 错误处理建议

1. **启动阶段**：配置错误应直接终止启动并打印 `Display` 与 `source()` 链。
2. **不要把 `EnvMapping` 的 `code` 丢弃**：`code.as_str()` 是稳定错误码，`code.message()` 包含具体原因。
3. **校验失败**：遍历 `violations`，按 `instance_path` 输出字段级错误。
4. **反序列化失败**：检查 schema 与 Rust 类型是否一致，查看 serde 根因。
5. **敏感信息**：`Validation` 消息可能包含实例值，记录日志前做脱敏。

---

## 11. 安全、并发与限制

### 11.1 安全特性

- **离线**：schema 编译与校验不访问网络。
- **无 `unsafe`**：工作区 `unsafe_code = deny`。
- **无全局可变状态**：加载器与 schema 不依赖全局状态。
- **环境变量错误不泄漏原值**：`EnvMapping` 的 `Display` / `Debug` 只含变量名、错误码与原因。
- **外部输入边界**：文件、环境变量、内联值都经过 schema 校验后才反序列化。
- **资源管理**：文件读取使用 `std::fs`，无长期持有句柄。

### 11.2 并发

- `ConfigSchema: Send + Sync`，可在多线程间共享。
- `ConfigLoader: Send + Sync`，但加载器本身是一次性构建器；通常每个线程构建自己的加载器，共享 `ConfigSchema::clone()`。
- `ConfigSchema::clone()` 共享内部不可变结构，不重新编译。
- 并发加载相同文件/相同环境输入是安全的。

### 11.3 明确限制

| 限制 | 说明 | 替代方案 |
| :--- | :--- | :--- |
| 远程 `$ref` | 离线模式拒绝 | 将引用内联到同一文档 |
| 文件 `$ref` | 离线模式拒绝 | 将引用内联到同一文档 |
| `allOf` env 路径 | 不支持路径展开 | 在上层属性注入 JSON 文本 |
| 多非 null 分支 `anyOf`/`oneOf` env 路径 | 语义不唯一 | 在上层属性注入 JSON 文本 |
| 数组下标 env 路径 | 不支持 `ITEMS__0__X` | 在数组属性注入 JSON 文本 |
| 环境变量路径深度 | 最多 64 段，超限返回 `EnvMapping` | 减少层级或在上层属性注入 JSON 文本 |
| `patternProperties` / `if`/`then`/`else` | 不参与环境变量路径展开 | 在上层属性注入 JSON 文本 |
| `format` 断言 | Draft 2020-12/2019-09 默认按注解处理；Draft-07 及更早默认校验 | 需要统一行为时在业务层校验 |
| YAML | 不解析 | 自行解析后 `layer(value)` |
| 热更新 | 不支持 | 重新构建加载器/应用层监听 |
| 隐式删除 | `null` 是值，不删除键 | 显式覆盖或重建层 |
| 加密/密钥托管 | 不支持 | 外部密钥管理系统 + 环境变量注入 |

---

## 12. 完整生产示例

### 12.1 配置类型

```rust
use std::collections::HashMap;

use rustex_core::config::{ConfigLoader, ConfigSchema};
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct AppConfig {
    service: ServiceConfig,
    #[serde(default)]
    database: Option<DatabaseConfig>,
    #[serde(default)]
    features: HashMap<String, FeatureConfig>,
    #[serde(default)]
    replicas: Vec<ReplicaConfig>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct ServiceConfig {
    name: String,
    log_level: String,
    listen_port: u16,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct DatabaseConfig {
    host: String,
    port: u16,
    #[serde(default)]
    pool_size: Option<u16>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct FeatureConfig {
    enabled: bool,
    #[serde(default)]
    ratio: Option<f64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ReplicaConfig {
    host: String,
    weight: u16,
}
```

### 12.2 配置文件 `config.json`

```json
{
  "service": {
    "name": "rustex",
    "log-level": "info",
    "listen-port": 8080
  },
  "database": {
    "host": "localhost",
    "port": 5432
  },
  "features": {
    "beta": {
      "enabled": false
    }
  },
  "replicas": [
    { "host": "r1", "weight": 1 }
  ]
}
```

### 12.3 覆盖文件 `config.toml`

```toml
[service]
log-level = "debug"

[database]
port = 6432

[features.beta]
enabled = true

[[replicas]]
host = "r2"
weight = 2
```

### 12.4 环境变量覆盖

```text
APP_SERVICE__LISTEN_PORT=9000
APP_DATABASE__POOL_SIZE=20
APP_FEATURES__BETA__RATIO=0.25
APP_REPLICAS=[{"host":"r3","weight":3}]
```

### 12.5 加载

```rust
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let schema = ConfigSchema::for_type::<AppConfig>()?;

    let config: AppConfig = ConfigLoader::new(schema)
        .file("config.json")
        .file("config.toml")
        .env_from_process("APP_")
        .load()?;

    assert_eq!(config.service.listen_port, 9000);
    assert_eq!(config.database.as_ref().map(|db| db.pool_size), Some(Some(20)));
    assert_eq!(config.replicas.len(), 1);
    assert_eq!(config.replicas[0].host, "r3");
    Ok(())
}
```

最终结果要点：

- `service.name` 来自 JSON。
- `service.log-level` 被 TOML 覆盖为 `debug`。
- `service.listen-port` 被环境变量覆盖为 `9000`。
- `database.port` 被 TOML 覆盖为 `6432`。
- `database.pool_size` 来自环境变量 `20`。
- `features.beta.enabled` 被 TOML 覆盖为 `true`。
- `features.beta.ratio` 来自环境变量 `0.25`。
- `replicas` 数组被环境变量整体替换为单元素数组。

### 12.6 错误处理

```rust
use std::error::Error;

use rustex_core::config::{ConfigError, ConfigLoader, ConfigSchema};

fn load_config() -> Result<AppConfig, ConfigError> {
    let schema = ConfigSchema::for_type::<AppConfig>()?;
    ConfigLoader::new(schema)
        .file("config.json")
        .file("config.toml")
        .env_from_process("APP_")
        .load()
}

fn report(error: &ConfigError) {
    eprintln!("{error}");
    if let Some(violations) = error.violations() {
        for violation in violations {
            eprintln!("  {violation}");
        }
    }
    let mut source = Error::source(error);
    while let Some(cause) = source {
        eprintln!("  caused by: {cause}");
        source = cause.source();
    }
}
```

---

## 13. 常见问题

### Q1：为什么环境变量里的未知键会被拒绝？

当 schema 声明了 `properties` 且没有显式设置 `additionalProperties` 时，本模块故意比 JSON Schema 默认更严格，以拦截拼写错误。

如果确实需要允许未知键：

```json
{
  "type": "object",
  "properties": { "known": { "type": "string" } },
  "additionalProperties": true
}
```

或为未知键声明约束：

```json
{
  "type": "object",
  "properties": {},
  "additionalProperties": { "type": "integer" }
}
```

### Q2：为什么 `for_type` 生成的 schema 不拒绝多余字段？

JSON Schema 默认允许额外字段。请在类型上添加：

```rust
#[serde(deny_unknown_fields)]
```

这样 `schemars` 会生成 `additionalProperties: false`。

### Q3：为什么文件明明存在却报 `UnsupportedFormat`？

检查扩展名是否为 `.json` 或 `.toml`（大小写不敏感）。本模块不会根据内容探测格式。

### Q4：为什么修改了文件，加载结果没变？

文件在 `load` / `load_value` 时才读取。若在构建加载器后删除或修改文件，加载时会读取最新内容（或得到 `ReadFile`）。

### Q5：如何映射数组？

在数组属性上注入 JSON 文本：

```text
APP_ITEMS=[{"name":"a"},{"name":"b"}]
```

不支持 `APP_ITEMS__0__NAME`。

### Q6：`Option<Struct>` 能直接用嵌套环境变量吗？

可以：

```text
APP_SERVER__HOST=db
APP_SERVER__PORT=5432
APP_SERVER=null
```

也可整体注入 JSON 文本。

### Q7：`allOf` / 多分支 `anyOf` 怎么办？

在**上层属性**注入 JSON 文本：

```text
APP_SERVER={"host":"db","port":5432}
```

不要尝试 `APP_SERVER__HOST`。

### Q8：如何使用 YAML？

本模块不解析 YAML。用外部 YAML 解析器解析为 `serde_json::Value` 后：

```rust
let value: serde_json::Value = parse_yaml(text)?;
let config: AppConfig = ConfigLoader::new(schema).layer(value).load()?;
```

### Q9：多个环境变量层会冲突吗？

不会。每个 `.env()` 是独立层，后加入的层覆盖先加入的层。同一层内重复路径或父子路径才会报 `EnvMapping`。

### Q10：如何避免环境变量错误泄漏密钥？

`EnvMapping` 错误本身不会回显原始值。但请注意：

- 不要把敏感值放进会产生 `Validation` 错误的字段（校验器消息可能包含实例值）。
- 日志中记录 `ConfigError` 时，避免同时打印原始环境变量。
- 密钥建议通过环境变量注入，不要在配置文件中提交。

### Q11：`ConfigSchema` 可以跨线程共享吗？

可以。`ConfigSchema` 实现了 `Send + Sync`，`clone()` 共享内部不可变编译结果。

### Q12：为什么 `load` 返回 `Deserialize` 而不是 `Validation`？

Schema 只约束 JSON 结构，不一定能表达 Rust 类型的所有约束。典型原因：

- schema 与 Rust 字段类型不一致。
- 自定义 `Deserialize` 有额外校验。
- `serde` 属性与 schema 生成属性不同步。

查看 `source()` 中的 serde 根因即可定位字段。

### Q13：空加载器会怎样？

直接调用 `load_value` 会用 `{}` 校验：

- schema 是开放对象 `{}` / `{"type":"object"}` → 返回 `{}`。
- schema 有必填字段 → 返回 `Validation`。

### Q14：能否只校验、不加载文件？

可以。直接使用 `ConfigSchema::validate(&value)`，不经过 `ConfigLoader`。

### Q15：如何导出 schema 给编辑器？

```rust
let schema = ConfigSchema::for_type::<AppConfig>()?;
let document = schema.document();
std::fs::write(
    "config.schema.json",
    serde_json::to_string_pretty(document)?,
)?;
```

---

## 14. 测试与契约追溯

### 14.1 形式化契约

完整的前置/后置/不变量/错误约束见：

- [`docs/spec/rustex-core/config.md`](../../spec/rustex-core/config.md)
- [`docs/spec/README.md`](../../spec/README.md)

### 14.2 端到端测试套件

入口为 `crates/rustex-core/tests/config.rs`，配置域子模块、共享设施与夹具均位于
`crates/rustex-core/tests/config/` 下；后续其它业务模块可按同样结构新增
`tests/<module>.rs` 与 `tests/<module>/`，单文件套件（如 `tests/clock.rs`）可直接放在根目录。

| 套件 | 覆盖 |
| :--- | :--- |
| `tests/config/basic.rs` | 公共 API 基础端到端：TOML + 环境变量 + 类型化加载 |
| `tests/config/pipeline.rs` | 全链路分层、合并、校验时机、懒加载 |
| `tests/config/files.rs` | JSON/TOML、扩展名、日期时间、NaN/∞、文件系统错误 |
| `tests/config/env/mapping.rs` | `$ref`、`additionalProperties`、属性名归一化、未知键 |
| `tests/config/env/paths.rs` | 前缀、路径段、组合 schema、路径深度上限 |
| `tests/config/env/conflicts.rs` | 父子冲突、重复路径、防泄漏 |
| `tests/config/env/coercion.rs` | 标量、联合类型、可空分支、无 `type` 推断 |
| `tests/config/env/containers.rs` | 数组/对象容器转换、容器内容校验 |
| `tests/config/schema.rs` | schema 生成、draft、离线引用、布尔 schema、JSON Pointer |
| `tests/config/nested/env.rs` | 深层环境变量路径、可空嵌套对象、flatten、嵌套枚举 |
| `tests/config/nested/merge.rs` | 深层对象合并、数组替换、`null`/标量覆盖 |
| `tests/config/nested/pipeline.rs` | 深层 JSON/TOML/环境变量流水线、深层校验路径 |
| `tests/config/nested/deep.rs` | 映射套映射、递归树、深层 flatten、数组套数组、根 `$ref`/根可空 |
| `tests/config/errors.rs` | 错误 `Display`、`source` 链、`violations()` |
| `tests/config/robustness.rs` | 确定性、并发、随机合并性质、Unicode、进程环境 |
| `tests/config/properties.rs` | PBT：随机层序列对照参考合并模型、`i64`/`u64` 环境变量整数往返 |

### 14.3 本地验证命令

工具链由 `rust-toolchain.toml` 固定为 Rust 1.95.0，首次运行由 rustup 自动安装。Windows 若改用 GNU 目标，需确保 MinGW-w64 的 `dlltool` 等 binutils 在 `PATH` 中。

```bash
cargo test --workspace --all-targets
cargo test --workspace --doc
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo fmt --all --check
cargo build --workspace
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
```

---

## 附录 A：API 速查

| API | 签名摘要 |
| :--- | :--- |
| `ConfigFormat::from_path` | `fn(impl AsRef<Path>) -> Option<ConfigFormat>` |
| `ConfigFormat::as_str` | `fn(self) -> &'static str` |
| `ConfigSchema::from_json_schema` | `fn(Value) -> Result<ConfigSchema, ConfigError>` |
| `ConfigSchema::for_type::<T>` | `fn() -> Result<ConfigSchema, ConfigError>` |
| `ConfigSchema::from_json_file` | `fn(impl AsRef<Path>) -> Result<ConfigSchema, ConfigError>` |
| `ConfigSchema::document` | `fn(&self) -> &Value` |
| `ConfigSchema::validate` | `fn(&self, &Value) -> Result<(), Vec<ConfigViolation>>` |
| `ConfigLoader::new` | `fn(ConfigSchema) -> ConfigLoader` |
| `ConfigLoader::layer` | `fn(self, Value) -> ConfigLoader` |
| `ConfigLoader::file` | `fn(self, impl Into<PathBuf>) -> ConfigLoader` |
| `ConfigLoader::env` | `fn(self, prefix, vars) -> ConfigLoader` |
| `ConfigLoader::env_from_process` | `fn(self, prefix) -> ConfigLoader` |
| `ConfigLoader::load_value` | `fn(self) -> Result<Value, ConfigError>` |
| `ConfigLoader::load::<T>` | `fn(self) -> Result<T, ConfigError>` |
| `ConfigViolation::instance_path` | `fn(&self) -> &str` |
| `ConfigViolation::schema_path` | `fn(&self) -> &str` |
| `ConfigViolation::message` | `fn(&self) -> &str` |
| `ConfigError::violations` | `fn(&self) -> Option<&[ConfigViolation]>` |

## 附录 B：术语表

| 术语 | 含义 |
| :--- | :--- |
| 层（Layer） | 一次 `layer` / `file` / `env` / `env_from_process` 追加的配置来源 |
| 合并（Merge） | 按层顺序把后层覆盖到前层；对象递归、数组/标量替换 |
| schema | JSON Schema 文档；配置结构与约束的唯一事实来源 |
| 违规（Violation） | 单条 JSON Schema 校验失败记录 |
| 实例路径 | 违规在配置 JSON 值中的位置（RFC 6901） |
| schema 路径 | 违规对应的 schema 关键字位置（RFC 6901） |
| 可空包装 | `Option<T>` 生成的 `anyOf: [T, null]` 或 `type: [..., "null"]` |
| 动态键 | `HashMap<String, T>` 中由用户数据决定的键 |
| 离线模式 | schema 编译/校验不访问网络或外部文件 |
