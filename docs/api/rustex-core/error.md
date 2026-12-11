# `rustex-core::error` 统一错误码

> 形式化契约：[`docs/spec/rustex-core/error.md`](../../spec/rustex-core/error.md)

本模块是 crate 级错误处理基础设施，不隶属于任何业务模块。所有业务模块的错误类型都应通过稳定错误码暴露失败原因，禁止在业务路径中拼接裸字符串后直接抛出。

## 类型

### `ErrorCode`

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ErrorCode(&'static str);

impl ErrorCode {
    pub const fn new(code: &'static str) -> Self;
    pub const fn try_new(code: &'static str) -> Result<Self, InvalidErrorCode>;
    pub const fn as_str(self) -> &'static str;
}
```

跨模块统一的错误码 newtype。`Display` 输出字符串代码。`new` 用于静态、受审计的
常量；若 `code` 不符合 `MODULE_REASON` 格式（非空、首字符大写、至少一个 `_`、
只含大写 ASCII 字母/数字/`_`、不以 `_` 结尾且不包含连续 `__`）会在构造时 panic。
需要对运行时输入做可恢复校验时使用 `try_new`。

### `InvalidErrorCode`

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("错误码 `{0}` 必须为 MODULE_REASON 形式的大写下划线字符串")]
pub struct InvalidErrorCode(&'static str);

impl InvalidErrorCode {
    pub const fn code(&self) -> &'static str;
}
```

`ErrorCode::try_new` 在格式非法时返回该错误，并通过 `code()` 暴露被拒绝的错误码
原文；错误消息同样包含该码。错误码本身不是敏感数据，保留原文可缩短定位时间。

### `ErrorCodeProvider`

```rust
pub trait ErrorCodeProvider {
    fn error_code(&self) -> ErrorCode;
}
```

业务错误类型实现该 trait 后，调用方无需匹配具体错误变体即可记录稳定错误码。

### `CodedError`

```rust
pub trait CodedError: std::error::Error + ErrorCodeProvider {}
```

`std::error::Error + ErrorCodeProvider` 的标记 trait，自动为所有满足条件的类型实现。

## 模块接入方式

每个业务模块定义自己的错误码枚举与错误类型：

```rust
use std::fmt;

use rustex_core::error::{ErrorCode, ErrorCodeProvider};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FooErrorCode {
    NotFound,
    InvalidInput,
}

impl FooErrorCode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NotFound => "FOO_NOT_FOUND",
            Self::InvalidInput => "FOO_INVALID_INPUT",
        }
    }
}

impl fmt::Display for FooErrorCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl From<FooErrorCode> for ErrorCode {
    fn from(code: FooErrorCode) -> Self {
        Self::new(code.as_str())
    }
}

#[derive(Debug, thiserror::Error)]
pub enum FooError {
    #[error("未找到 `{name}`：{code}")]
    NotFound {
        name: String,
        code: FooErrorCode,
    },
}

impl ErrorCodeProvider for FooError {
    fn error_code(&self) -> ErrorCode {
        match self {
            Self::NotFound { code, .. } => (*code).into(),
        }
    }
}
```

## 约束

- 错误码使用 `MODULE_REASON` 形式的大写下划线字符串，发布后不得随意变更。
- 静态错误码优先使用 `ErrorCode::new`；来自运行时输入的错误码使用
  `ErrorCode::try_new` 并显式处理 `InvalidErrorCode`，不得静默忽略格式错误。
- 人类可读消息由错误类型或错误码的 `Display` 统一生成，业务路径不得直接返回 `String` 错误。
- 错误码与消息不得包含密钥、密码等敏感原始值；需要定位时只携带变量名、路径、类型等元数据。
- 新增业务模块时，必须同时补充该模块的错误码文档、契约与测试。
