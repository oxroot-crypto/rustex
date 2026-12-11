# 统一错误码基础设施（error）形式化契约

> 状态：已生效
> 模块路径：`crates/rustex-core/src/error.rs`
> 最后更新：2026-12-11
> 风险等级：一般（判定依据：无业务状态机、无 IO、无并发与持久化，仅提供错误码 newtype 与 trait；作为公开接口，错误码格式、稳定性和错误语义按强制项执行。若后续作为对外 SDK 发布，再按“对外契约类模块”复核 PBT 与变异测试要求）

## 1. 范围与职责

负责：

- `ErrorCode` newtype：包装 `&'static str`，提供稳定码的构造、校验、展示与比较。
- `ErrorCodeProvider`：业务错误类型暴露统一错误码的接口。
- `CodedError`：`std::error::Error + ErrorCodeProvider` 的标记 trait 与 blanket impl。
- `InvalidErrorCode`：错误码格式非法时的结构化错误，携带被拒绝的错误码原文。

不负责：

- 业务错误分类（由 `ConfigErrorCode`、`EnvErrorCode` 等模块级枚举定义）。
- 日志、监控、告警与错误消息模板。
- 动态分配的错误码；错误码必须是编译期静态字符串。

## 2. 形式化约束矩阵（FC-Matrix）

| 编号 | 类型 | 形式化描述 | 错误语义 / 边界 |
| :--- | :--- | :--- | :--- |
| `FC-PRE-001` | 前置约束 | `ErrorCode::new` / `ErrorCode::try_new` 的 `code` 必须非空，匹配 `^[A-Z][A-Z0-9]*(_[A-Z0-9]+)+$`：首字符为大写 ASCII 字母，至少包含一个 `_`，只允许大写 ASCII 字母、数字与 `_`，且不得以 `_` 结尾 | `try_new` 返回 `InvalidErrorCode`，其中携带被拒绝的 `code`；`new` 对非法静态码 panic；合法码不得被拒绝 |
| `FC-PRE-002` | 前置约束 | `ErrorCodeProvider` 实现者返回的错误码必须来自模块契约中定义的稳定码表；新增或修改码必须先更新对应模块契约 | 代码审计 + 模块错误码表 |
| `FC-POST-001` | 后置约束 | `ErrorCode::as_str()` 与 `Display` 必须逐字节返回构造时的 `code` | 字符串相等断言 |
| `FC-POST-002` | 后置约束 | `CodedError` 对所有满足 `std::error::Error + ErrorCodeProvider` 的类型自动实现，不引入额外状态或运行时开销 | 编译期 trait 约束测试 |
| `FC-INV-001` | 系统不变量 | 错误码在发布后保持稳定；不得包含密钥、密码、令牌等敏感原始值；不读写全局可变状态 | 代码审计 + 错误码/消息测试 |
| `FC-INV-002` | 系统不变量 | 模块不使用 `unsafe`、不依赖网络/文件/环境变量 | `unsafe_code = deny` 编译期约束 |
| `FC-STA-001` | 状态机 | 不适用：本模块无状态机、无生命周期流转 | — |
| `FC-ERR-001` | 异常与边界 | 非法错误码格式必须显式拒绝，不得静默接受：`try_new` 返回携带 `code` 的 `InvalidErrorCode`，`new` panic | `InvalidErrorCode::code()`；`new` 的 `# Panics` 文档 |
| `FC-ERR-002` | 异常与边界 | 空字符串、小写字母、无 `_`、以 `_` 结尾、连续 `__`、包含 `-`/空格/其他非法字符的码必须被拒绝，并保留被拒绝的原文 | `InvalidErrorCode`；格式与 `Display` 测试 |

## 3. 状态机（如适用）

不适用。`ErrorCode` 为不可变 newtype；`ErrorCodeProvider` 与 `CodedError` 为无状态 trait。

## 4. 追溯矩阵

| 约束编号 | 对应测试 | 验证状态 |
| :--- | :--- | :--- |
| `FC-PRE-001` | `try_new_accepts_valid_upper_snake_case_codes`、`try_new_rejects_invalid_codes`、`new_rejects_invalid_code` | Passed |
| `FC-PRE-002` | `crates/rustex-core/src/config/error/error_code.rs::codes_are_stable_upper_snake_case`、`crates/rustex-core/src/config/tests/error/env_code.rs::all_env_error_codes_are_stable_and_non_empty`（跨模块审计） | Passed |
| `FC-POST-001` | `code_wraps_static_string_and_displays_it`、`codes_compare_by_value` | Passed |
| `FC-POST-002` | `coded_error_blanket_impl_accepts_error_code_provider` | Passed |
| `FC-INV-001` | 错误码表测试 + 代码审计；`errors_are_send_and_sync`（`ConfigError` 实现 `CodedError`） | Passed |
| `FC-INV-002` | `unsafe_code = deny` 编译期约束；本模块无 IO/网络/环境访问 | Passed |
| `FC-STA-001` | 不适用（无状态机） | N/A |
| `FC-ERR-001` | `try_new_rejects_invalid_codes`、`new_rejects_invalid_code`、`invalid_error_code_display_is_stable` | Passed |
| `FC-ERR-002` | `try_new_rejects_invalid_codes`、`error_code_validation_rejects_non_digit_punctuation_at_boundaries` | Passed |

### 4.1 变异测试

`error.rs` 与 CLI 入口的变异测试由 `.github/workflows/mutation.yml` 自动执行。
2026-12-11 基线共 45 个变异体：43 个被杀死、1 个 unviable、1 个显式排除、
0 个存活。`is_valid_error_code` 的循环计数器 `index *= 1` 死循环变异因只能以
timeout 暴露，已在 `.cargo/mutants.toml` 中显式排除。

## 5. 变更记录

| 日期 | 变更内容 | 兼容性 |
| :--- | :--- | :--- |
| 2026-12-11 | 初稿：定义 `ErrorCode`、`ErrorCodeProvider`、`CodedError` 与 `InvalidErrorCode` 的 Pre / Post / Invariant / Error 契约 | — |
| 2026-12-11 | `ErrorCode::new` 增加格式断言，新增 `ErrorCode::try_new` 与 `InvalidErrorCode`；非法码在构造时显式失败 | 非破坏性：合法静态码行为不变；非法码原先被静默接受，现按契约显式失败 |
| 2026-12-11 | `InvalidErrorCode` 携带被拒绝的错误码原文，新增只读访问器 `code()`；错误消息包含具体非法码 | **破坏性**：`InvalidErrorCode` 由 unit struct 变为带字段 struct；需要错误上下文的调用方可读取 `code()` |
| 2026-12-11 | `EnvErrorCode` 稳定性测试文件迁移至 `src/config/tests/error/env_code.rs`，同步更新追溯矩阵路径 | 非破坏性：测试名称与断言不变 |
| 2026-12-11 | 补充错误码字符边界测试与变异测试基线：共享 error/CLI 44 个变异体 0 存活；死循环变异显式排除 | 非破坏性：测试与 CI 增强 |
