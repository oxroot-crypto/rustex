# 配置基础设施（config）形式化契约

> 状态：已生效
> 模块路径：`crates/rustex-core/src/config/`
> 最后更新：2026-12-11
> 风险等级：一般（判定依据：模块不涉及资金、安全关键逻辑、并发状态机或持久化；但位于外部输入边界，错误必须显式且结构化，因此错误语义与测试覆盖仍按强制项执行。当前已采用 PBT 与定向变异测试配置作为超出最低要求的保障）

## 1. 范围与职责

负责：

- 基于 JSON Schema 的配置模式（schema）构造、编译与离线校验。
- 由 `schemars` 从 Rust 类型生成 Draft 2020-12 JSON Schema。
- 分层配置装配：内联值、JSON/TOML 文件、环境变量；后加入的层覆盖先加入的层。
- 对象深度合并、数组/标量替换。
- 环境变量按 schema 映射与类型转换。
- 校验通过后反序列化为强类型 Rust 配置。

不负责：

- 远程 `$ref`、网络/文件引用解析（仅支持同文档本地 `$ref`）。
- `allOf` 以及包含多个非 null 分支的 `anyOf`/`oneOf` 的环境变量路径展开（可改为对上层属性注入 JSON 文本）。
- 配置文件监听与热更新。
- TOML/JSON 之外的格式（YAML 等由调用方自行解析后以 `layer` 注入）。
- 密钥托管与加密；错误信息不得回显环境变量原始值。

## 2. 形式化约束矩阵（FC-Matrix）

| 编号 | 类型 | 形式化描述 | 错误语义 / 边界 |
| :--- | :--- | :--- | :--- |
| `FC-PRE-001` | 前置约束 | 传给 `ConfigSchema` 的文档必须是 `jsonschema`（Draft 2020-12 及受支持草稿）可编译的有效 JSON Schema，且编译必须在离线模式下成功 | 编译失败返回 `ConfigError::InvalidSchema { detail, source }`；远程 `$ref` 不得触发网络访问 |
| `FC-PRE-002` | 前置约束 | 文件源扩展名必须为 `.json` 或 `.toml`（ASCII 大小写不敏感）；文件必须可读 | 未知扩展名返回 `ConfigError::UnsupportedFormat`；读取失败返回 `ConfigError::ReadFile { path, source }` |
| `FC-PRE-003` | 前置约束 | 文件内容必须可解析为 JSON 兼容值；TOML 日期时间转换为字符串（offset date-time 为 RFC 3339，local date-time/date/time 保留 TOML 原生文本），TOML `NaN`/`±inf` 无法表示为 JSON 数字，必须拒绝 | 解析/转换失败返回 `ConfigError::ParseFile { path, format, source }`，保留根因 |
| `FC-PRE-004` | 前置约束 | 环境变量前缀不得为空；仅处理名称以该前缀开头（逐字节区分大小写）的变量；去掉前缀后的键不得为空，以 `__` 分割后的每个路径段不得为空；`env_from_process` 对名称或值不是有效 Unicode 的变量按约定跳过（该边界行为在 API 文档中显式声明） | 违反返回 `ConfigError::EmptyEnvPrefix` 或 `ConfigError::EnvMapping { variable, code }`；`code` 为 `EnvErrorCode` |
| `FC-PRE-005` | 前置约束 | 环境变量路径必须能沿 schema 的 `properties` / `additionalProperties` / 同文档本地 `$ref` / 仅含一个非 null 分支的 `anyOf`/`oneOf`（典型为可空包装）解析：属性名先精确匹配，再按“忽略 ASCII 大小写与 `_`/`-`”归一化匹配，归一化命中多个属性视为歧义；schema 声明了 `properties` 且未显式允许 `additionalProperties` 时，未知键必须拒绝；`allOf` 与包含多个非 null 分支的 `anyOf`/`oneOf` 无法按路径展开 | 违反返回 `ConfigError::EnvMapping`，错误信息包含变量名、稳定错误码与原因，不包含原始值 |
| `FC-PRE-006` | 前置约束 | 环境变量值必须按 schema 声明的 JSON 类型转换：`string` 保持原文；`boolean` 接受大小写不敏感的 `true`/`false`；`integer` 接受十进制整数（`i64`/`u64`）；`number` 接受合法 JSON 数字；`array`/`object` 接受 JSON 文本；类型为联合时优先匹配可解析类型，否则回退到 `string`（若允许）；仅含一个非 null 分支的 `anyOf`/`oneOf` 按该分支类型转换；schema 允许 `null` 且 trim 后原文为 `null` 时转换为 JSON `null`（与 `boolean`/`integer`/`number` 的空白处理一致）；无 `type` 时，`enum` 全为字符串或 `const` 为字符串则保留原文，否则先按 JSON 解析、失败则保留原文 | 显式类型转换失败返回 `ConfigError::EnvMapping`，不得静默回退；整数 BVA 覆盖 `i64::MIN-1`、`i64::MIN`、`i64::MIN+1`、`u64::MAX-1`、`u64::MAX`、`u64::MAX+1` |
| `FC-PRE-007` | 前置约束 | 类型化加载目标 `T` 必须可由已校验的 JSON 值反序列化 | 失败返回 `ConfigError::Deserialize { source }`，保留 serde 根因 |
| `FC-PRE-008` | 前置约束 | 环境变量路径按 `__` 分割后的段数不得超过 64；该上限用于防止超深路径在递归合并/校验阶段耗尽调用栈 | 超限返回 `ConfigError::EnvMapping`，错误码 `CONFIG_ENV_PATH_TOO_DEEP`，原因包含深度上限；不得触发栈溢出或进程 abort；BVA 覆盖 63/64/65 |
| `FC-PRE-009` | 前置约束 | 单个配置文件不得超过 8 MiB；配置层输入（对象/数组）嵌套深度不得超过 128 层 | 超限返回 `ConfigError::FileTooLarge { path, max_bytes, actual_bytes }` 或 `ConfigError::MergeDepthExceeded { depth, max }`；不得因超大文件或超深嵌套耗尽内存/栈 |
| `FC-POST-001` | 后置约束 | 合并满足：`merge(base, overlay)` 对双方均为对象时递归合并；否则 overlay 整体替换 base；数组不逐项合并；源值不被原地修改 | 结果由 `load_value` 暴露；无隐式删除语义，`null` 作为普通值覆盖 |
| `FC-POST-002` | 后置约束 | 校验必须在所有层合并完成后、反序列化之前执行；校验失败必须收集全部违规项，且不得产出 `T` | 返回 `ConfigError::Validation { violations }`，每项含实例 JSON Pointer、schema JSON Pointer 与消息 |
| `FC-POST-003` | 后置约束 | `load_value` 返回通过校验的合并值；`load::<T>` 等价于先 `load_value` 再 `serde_json::from_value::<T>` | `load` 失败时不存在部分构造的配置对象 |
| `FC-POST-004` | 后置约束 | 每个环境变量只映射到一个路径；同一环境变量层内，同一路径重复映射、或父子路径同时被环境变量赋值（如 `SERVER` 与 `SERVER__PORT`）必须拒绝；不同环境变量层之间遵循层顺序覆盖（后加入的层优先） | 返回 `ConfigError::EnvMapping`，环境层不产生部分结果 |
| `FC-POST-005` | 后置约束 | `ConfigSchema::for_type::<T>()` 使用 `schemars` 生成 Draft 2020-12 schema，生成文档可直接用于编译与校验 | 生成 schema 无法编译时返回 `ConfigError::InvalidSchema` |
| `FC-INV-001` | 系统不变量 | 不存在静默失败：所有可预期失败均返回结构化 `ConfigError`，不吞掉 `Result` | 代码审计 + 错误路径测试 |
| `FC-INV-002` | 系统不变量 | 任何失败路径均不返回部分类型化配置 | `load` 仅在全部校验与反序列化成功后返回 `Ok` |
| `FC-INV-003` | 系统不变量 | 相同输入与相同层顺序必然得到相同的合并结果或相同错误；环境变量输入顺序不影响冲突判定 | 冲突在插入前统一检测；确定性测试 |
| `FC-INV-004` | 系统不变量 | schema 编译/校验全程离线，不访问网络；不使用 `unsafe`、不读写全局可变状态 | 远程 `$ref` 测试必须失败；`unsafe_code = deny` |
| `FC-ERR-001` | 异常与边界 | 无效 schema 的错误信息必须包含底层原因摘要；根因同时通过 `detail` 文本与 typed `source()` 保留，公共 API 不暴露具体依赖类型 | `ConfigError::InvalidSchema.detail` 非空，`source()` 返回底层编译错误 |
| `FC-ERR-002` | 异常与边界 | 文件错误必须包含路径；解析错误还必须包含格式与根因。`ReadFile` / `ParseFile` 的 `Display` 必须包含底层根因摘要，根因同时通过 `source()` 暴露 | `ReadFile` / `ParseFile` / `UnsupportedFormat` |
| `FC-ERR-003` | 异常与边界 | 每个校验违规必须携带实例路径与 schema 路径；根路径以空字符串存储、展示为 `<root>` | `ConfigViolation` 访问器与 `Display` |
| `FC-ERR-004` | 异常与边界 | 环境变量错误不得包含变量原始值（防泄漏）；必须包含变量名、稳定错误码与原因 | 错误 `Display` / `Debug` 审计测试 |
| `FC-ERR-005` | 异常与边界 | 反序列化错误必须保留 serde 根因 | `ConfigError::Deserialize.source` |
| `FC-ERR-006` | 异常与边界 | 当 schema 声明 `required` 时，空对象或缺少 `required` 字段必须校验失败；未声明 `required` 的空对象按 schema 正常判定 | `ConfigError::Validation`，违规消息包含字段名；开放 schema 的空对象不得误报 |
| `FC-ERR-007` | 异常与边界 | schema 通过 `additionalProperties: false` 禁止额外字段时，每个额外字段必须产生一条校验违规，实例路径按 RFC 6901 指向该字段（如 `/extra`、`/a~1b`） | `ConfigError::Validation`，`ConfigViolation.instance_path()` 指向额外字段，消息包含字段名 |
| `FC-ERR-008` | 异常与边界 | Unicode / Emoji 字符串必须原样保留，不因加载、合并、校验、反序列化而损坏 | 端到端字符串相等断言 |
| `FC-ERR-009` | 异常与边界 | 所有可预期错误必须提供稳定机器可读错误码：`ConfigError::code()` 返回 `ConfigErrorCode`，`ErrorCodeProvider::error_code()` 返回统一 `ErrorCode`；`EnvMapping` 的 `EnvErrorCode` 必须提供 `as_str()` 与 `message()`；禁止直接抛出裸字符串。全部稳定码及触发条件见 2.1 节 | 错误码为 `CONFIG_*` 形式；发布后不得随意变更 |
| `FC-STA-001` | 状态机 | 不适用：本模块无状态机、无生命周期流转 | — |

### 2.1 稳定错误码分类（FC-ERR-009）

#### `ConfigErrorCode`（错误类别）

| 错误码 | 触发条件 | 错误上下文 |
| :--- | :--- | :--- |
| `CONFIG_INVALID_SCHEMA` | JSON Schema 无法编译，或引用离线模式不可解析的资源 | `ConfigError::InvalidSchema.detail`、`source` |
| `CONFIG_READ_FILE` | 配置文件读取失败（不存在、权限、非 UTF-8 等） | `path`、`source` |
| `CONFIG_UNSUPPORTED_FORMAT` | 文件扩展名不是 `.json` / `.toml`（ASCII 大小写不敏感） | `path` |
| `CONFIG_FILE_TOO_LARGE` | 配置文件超过 8 MiB 上限 | `path`、`max_bytes`、`actual_bytes` |
| `CONFIG_MERGE_DEPTH_EXCEEDED` | 配置层输入嵌套深度超过 128 层 | `depth`、`max` |
| `CONFIG_PARSE_FILE` | JSON/TOML 解析失败，或 TOML 无法无损转换为 JSON | `path`、`format`、`source` |
| `CONFIG_VALIDATION` | 合并后的值未通过 schema 校验 | `violations`（实例路径、schema 路径、消息） |
| `CONFIG_ENV_MAPPING` | 环境变量无法映射到 schema 或无法按类型转换 | `variable`、`EnvErrorCode` |
| `CONFIG_EMPTY_ENV_PREFIX` | 环境变量前缀为空 | 无 |
| `CONFIG_DESERIALIZE` | 已通过校验的值无法反序列化为目标 `T` | `source`（serde 根因） |

#### `EnvErrorCode`（环境变量映射具体原因）

下表为 30 个稳定码的完整分类；所有错误上下文均只包含变量名、路径、类型等元数据，不包含环境变量原始值。

| 错误码 | 触发条件 | 错误上下文 |
| :--- | :--- | :--- |
| `CONFIG_ENV_EMPTY_KEY` | 去掉前缀后的变量名为空 | 变量名 |
| `CONFIG_ENV_EMPTY_SEGMENT` | `__` 分割后的路径段为空 | 变量名 |
| `CONFIG_ENV_PATH_TOO_DEEP` | 路径段数超过 64 | 变量名、实际段数、上限 |
| `CONFIG_ENV_PROPERTIES_NOT_OBJECT` | schema 的 `properties` 不是对象 | 变量名、schema 路径 |
| `CONFIG_ENV_UNKNOWN_KEY` | schema 声明了 `properties`，但键不在其中且未允许额外属性 | 变量名、未知键、已声明属性 |
| `CONFIG_ENV_UNKNOWN_KEY_ADDITIONAL_PROPERTIES_FALSE` | schema 未声明 `properties`，且 `additionalProperties: false` | 变量名、未知键 |
| `CONFIG_ENV_COMPOSITION_NO_BRANCH` | 可空组合 schema 没有可映射的非 null 分支 | 变量名、schema 路径 |
| `CONFIG_ENV_COMPOSITION_MULTIPLE_BRANCHES` | 组合 schema 包含多个非 null 分支，无法唯一展开 | 变量名、schema 路径 |
| `CONFIG_ENV_NULLABLE_DEPTH_EXCEEDED` | 可空组合展开层数超过 32 | 变量名、上限 |
| `CONFIG_ENV_AMBIGUOUS_KEY` | 归一化后匹配到多个 schema 属性 | 变量名、原始键、候选属性 |
| `CONFIG_ENV_ADDITIONAL_PROPERTIES_INVALID` | `additionalProperties` 不是布尔值或对象 | 变量名、schema 路径 |
| `CONFIG_ENV_COMPOSITION_UNSUPPORTED` | 路径映射不支持 `allOf` 或未展开的 `anyOf`/`oneOf` | 变量名、schema 路径 |
| `CONFIG_ENV_NOT_OBJECT` | 当前 schema 类型不是 `object`，无法继续嵌套映射 | 变量名、schema 类型 |
| `CONFIG_ENV_REF_NOT_LOCAL` | `$ref` 不是同文档本地引用 | 变量名、引用文本 |
| `CONFIG_ENV_REF_UNRESOLVED` | 同文档本地 `$ref` 指向的节点不存在 | 变量名、引用文本 |
| `CONFIG_ENV_REF_DEPTH_EXCEEDED` | `$ref` 解析层数超过 32，可能循环引用 | 变量名、上限 |
| `CONFIG_ENV_TYPE_ARRAY_NOT_STRING` | `type` 数组包含非字符串元素 | 变量名、schema 路径 |
| `CONFIG_ENV_TYPE_INVALID` | `type` 不是字符串或字符串数组 | 变量名、schema 路径 |
| `CONFIG_ENV_PATH_CONFLICT` | 同一环境层内多条变量映射到相同或父子路径 | 变量名、两侧路径 |
| `CONFIG_ENV_EMPTY_PATH` | 路径为空（防御性检查） | 变量名 |
| `CONFIG_ENV_PARENT_NOT_OBJECT` | 路径父节点不是对象（防御性检查） | 变量名、路径段 |
| `CONFIG_ENV_NON_OBJECT_CONFLICT` | 路径段与已有非对象值冲突（防御性检查） | 变量名、路径段 |
| `CONFIG_ENV_ROOT_NOT_OBJECT` | 环境变量层根节点不是对象（防御性检查） | 变量名 |
| `CONFIG_ENV_EXPECTED_NULL` | schema 期望 `null`，但值不是 `null` 字面量 | 变量名 |
| `CONFIG_ENV_UNION_MISMATCH` | 联合类型无法匹配任何可解析类型，且不允许字符串回退 | 变量名、期望类型 |
| `CONFIG_ENV_UNSUPPORTED_SCHEMA_TYPE` | schema 声明了不支持的类型名 | 变量名、类型名 |
| `CONFIG_ENV_INVALID_BOOLEAN` | 值不是合法布尔值 | 变量名 |
| `CONFIG_ENV_INVALID_INTEGER` | 值不是合法十进制 `i64`/`u64` 整数 | 变量名 |
| `CONFIG_ENV_INVALID_NUMBER` | 值不是合法 JSON 数字 | 变量名 |
| `CONFIG_ENV_INVALID_CONTAINER` | 值不是合法 JSON `array`/`object` | 变量名、容器类型 |

## 3. 状态机（如适用）

不适用。`ConfigSchema` 为不可变编译产物；`ConfigLoader` 无状态机，仅按顺序读取、合并与校验，不修改外部状态。

## 4. 追溯矩阵

| 约束编号 | 对应测试 | 验证状态 |
| :--- | :--- | :--- |
| `FC-PRE-001` | `invalid_schema_is_rejected`、`for_type_generates_valid_schema`、`remote_ref_schema_is_rejected_offline` | Passed |
| `FC-PRE-002` | `unsupported_file_extension_is_rejected`、`missing_file_reports_read_error` | Passed |
| `FC-PRE-003` | `json_file_is_loaded`、`toml_file_is_loaded`、`converts_toml_datetime_to_json_string`、`rejects_toml_nan_float`、`malformed_json_file_reports_parse_error`、`malformed_toml_file_reports_parse_error` | Passed |
| `FC-PRE-004` | `empty_env_prefix_is_rejected`、`env_key_without_name_is_rejected`、`env_key_with_empty_segment_is_rejected`、`non_matching_env_vars_are_ignored`、`env_from_process_ignores_unrelated_variables` | Passed |
| `FC-PRE-005` | `env_keys_match_schema_case_insensitively`、`unknown_env_key_is_rejected`、`ambiguous_env_key_is_rejected`、`additional_properties_env_keys_are_supported`、`derived_schema_refs_are_resolved_for_env` | Passed |
| `FC-PRE-006` | `env_integer_boolean_and_array_are_coerced`、`env_explicit_string_is_not_coerced`、`integer_boundary_neighbors_are_enforced`、`invalid_env_number_is_rejected`、`invalid_env_boolean_is_rejected`、`invalid_env_array_is_rejected`、`nullable_env_value_accepts_json_null`、`nullable_null_accepts_surrounding_whitespace`、`nullable_any_of_null_accepts_surrounding_whitespace` | Passed |
| `FC-PRE-007` | `deserialize_failure_reports_error` | Passed |
| `FC-PRE-008` | `env_path_depth_limit_is_enforced`、`env_path_depth_over_limit_is_rejected` | Passed |
| `FC-PRE-009` | `rejects_file_larger_than_limit`、`merge_depth_limit_is_enforced`、`merge_depth_exactly_at_limit_is_allowed`、`merge_depth_one_over_limit_is_rejected_with_exact_depth`、`recursive_merge_exactly_at_limit_is_allowed`、`recursive_merge_one_over_limit_is_rejected_with_exact_depth`、`value_depth_counts_arrays_exactly`、`file_too_large_display_includes_path_and_sizes`、`merge_depth_display_includes_depths` | Passed |
| `FC-POST-001` | `later_sources_override_earlier_scalars`、`objects_are_deep_merged`、`arrays_are_replaced_not_merged`、`null_overlay_replaces_value`、`merge_layers_match_reference_model` | Passed |
| `FC-POST-002` | `validation_runs_on_merged_value`、`all_validation_violations_are_collected`、`missing_required_property_is_rejected`、`extra_property_is_rejected_when_schema_disallows` | Passed |
| `FC-POST-003` | `load_equals_deserializing_load_value`、`load_value_is_validated` | Passed |
| `FC-POST-004` | `conflicting_env_paths_are_rejected`、`parent_child_env_conflict_is_rejected` | Passed |
| `FC-POST-005` | `for_type_generates_draft_2020_12_schema` | Passed |
| `FC-INV-001` | 全部错误路径测试 + 代码审计（生产代码无 `unwrap`/`expect`/`panic`） | Passed |
| `FC-INV-002` | `deserialize_failure_reports_error`、`validation_failure_returns_no_value` | Passed |
| `FC-INV-003` | `load_value_is_deterministic`、`conflict_detection_is_order_independent`、`merge_layers_match_reference_model` | Passed |
| `FC-INV-004` | `remote_ref_schema_is_rejected_offline`、`unsafe_code = deny` 编译期约束 | Passed |
| `FC-ERR-001` | `invalid_schema_error_contains_detail` | Passed |
| `FC-ERR-002` | `missing_file_reports_read_error`、`malformed_json_file_reports_parse_error`、`malformed_toml_file_reports_parse_error`、`rejects_toml_nan_float`、`unsupported_file_extension_is_rejected`、`read_file_display_includes_root_cause`、`parse_file_display_includes_root_cause` | Passed |
| `FC-ERR-003` | `validation_violation_contains_json_pointers`、`violation_display_marks_root` | Passed |
| `FC-ERR-004` | `env_error_does_not_echo_value` | Passed |
| `FC-ERR-005` | `deserialize_failure_reports_error` | Passed |
| `FC-ERR-006` | `missing_required_property_is_rejected`、`empty_loader_returns_empty_object_for_open_schema` | Passed |
| `FC-ERR-007` | `extra_property_is_rejected_when_schema_disallows`、`additional_properties_violations_point_to_each_extra_field`、`derived_schema_validates_nullable_and_rejects_unknown`、`validation_collects_all_violations` | Passed |
| `FC-ERR-008` | `unicode_values_are_preserved`、`special_characters_and_long_strings_are_preserved` | Passed |
| `FC-ERR-009` | `error_code_is_stable_for_each_category`、`codes_are_stable_upper_snake_case`、`code_and_message_are_stable`、`all_env_error_codes_are_stable_and_non_empty`、`env_mapping_display_includes_code_and_message` | Passed |
| `FC-STA-001` | 不适用（无状态机） | N/A |

### 4.1 端到端测试追溯（公共 API）

端到端入口为 `crates/rustex-core/tests/config.rs`，配置域自身的子模块、共享设施与夹具
全部收敛在 `crates/rustex-core/tests/config/` 下（其中 `env/`、`nested/` 为按主题划分的
子目录），配置域专用文件不再放置于 `tests/` 根目录。后续其它业务模块按
`tests/<module>.rs` + `tests/<module>/` 建立入口与域内目录；单文件套件（如
`tests/clock.rs`）可直接保留在根目录。
套件仅通过 `rustex_core::config` 公共 API 驱动，使用真实 JSON/TOML 文件与环境变量层，
覆盖「schema 构造 → 分层读取 → 合并 → 校验 → 强类型反序列化」全路径。
上表为模块内单元测试主追溯（单元测试集中在 `crates/rustex-core/src/config/tests/`）；下表补充公共 API 端到端覆盖。

| 套件 | 覆盖角度 |
| :--- | :--- |
| `config/basic.rs` | 公共 API 基础端到端：TOML 文件 + 环境变量层 + 类型化加载 |
| `config/pipeline.rs` | 全链路层叠、层顺序、深度合并、数组替换、`null` 覆盖、校验时机、懒加载文件 |
| `config/files.rs` | 扩展名识别、JSON/TOML 解析、TOML 日期时间/数组表/NaN/∞、UTF-8 与文件系统错误 |
| `config/env/mapping.rs` | `properties`/`additionalProperties`/本地 `$ref`、歧义、属性名归一化 |
| `config/env/paths.rs` | 前缀、路径段、组合 schema、路径深度上限 |
| `config/env/conflicts.rs` | 父子冲突、重复路径、防泄漏 |
| `config/env/coercion.rs` | 标量、联合类型、`null`、无 `type` 推断 |
| `config/env/containers.rs` | 数组/对象容器转换、容器内容校验 |
| `config/schema.rs` | `schemars` 生成、Draft 2020-12/2019-09/07、离线引用、布尔 schema、JSON Pointer 转义 |
| `config/nested/env.rs` | 深层环境变量路径、可空嵌套对象、`serde(flatten)`、嵌套枚举 |
| `config/nested/merge.rs` | 深层对象合并、数组替换、`null`/标量覆盖 |
| `config/nested/pipeline.rs` | 深层 JSON/TOML/环境变量流水线、深层校验路径、JSON Pointer 转义 |
| `config/nested/deep.rs` | 映射套映射、递归树、嵌套 `flatten`、深层 kebab-case、数组套数组、任意深层路径、深层冲突 |
| `config/errors.rs` | 错误 `Display`、`source` 链、`violations()` 访问器、公共 re-export |
| `config/robustness.rs` | 确定性、并发共享 schema、随机层序列对比参考合并、深嵌套、Unicode、进程环境与非 Unicode 跳过 |
| `config/properties.rs` | PBT：随机层序列对照参考合并模型、`i64`/`u64` 环境变量整数往返 |

| 约束编号 | 端到端测试 |
| :--- | :--- |
| `FC-PRE-001` | `derived_schema_has_draft_marker_required_and_additional_properties`、`generated_document_recompiles_and_validates`、`from_json_schema_supports_draft_07`、`from_json_schema_supports_draft_2019_09`、`invalid_schema_is_rejected_with_detail`、`remote_and_file_refs_are_rejected_offline`、`unresolved_local_ref_is_rejected`、`local_ref_schema_compiles_and_validates`、`boolean_schemas_are_supported`、`schema_from_json_file_loads_and_validates`、`deep_nested_schema_generates_defs_chain` |
| `FC-PRE-002` | `loads_json_with_uppercase_extension`、`loads_toml_with_mixed_case_extension`、`unsupported_or_missing_extension_is_rejected_before_reading`、`missing_file_reports_read_error`、`directory_path_reports_read_error`、`invalid_utf8_file_reports_read_error`、`config_format_extension_matrix` |
| `FC-PRE-003` | `toml_datetime_variants_become_strings`、`toml_array_of_tables_and_nested_tables_convert`、`toml_float_is_converted_to_json_number`、`rejects_toml_nan_and_infinities`、`toml_integer_boundaries_are_preserved`、`json_number_boundaries_are_preserved`、`empty_json_file_reports_parse_error`、`empty_toml_file_is_empty_object`、`toml_duplicate_key_reports_parse_error`、`json_root_array_is_rejected_by_object_schema` |
| `FC-PRE-004` | `empty_prefix_is_rejected_even_without_variables`、`prefix_matching_is_case_sensitive`、`empty_key_after_prefix_is_rejected`、`empty_path_segment_is_rejected`、`env_variables_without_prefix_are_ignored`、`env_from_process_reads_process_environment`、`env_from_process_skips_non_unicode_values` |
| `FC-PRE-005` | `derived_schema_maps_nested_kebab_case_properties`、`derived_map_schema_maps_dynamic_properties`、`local_ref_chain_resolves`、`local_ref_with_escaped_pointer_segment_resolves`、`cyclic_local_ref_reports_depth_limit`、`unknown_key_reports_known_properties`、`additional_properties_true_allows_unknown_key`、`additional_properties_schema_types_unknown_key`、`additional_properties_false_rejects_unknown_key`、`empty_properties_declaration_rejects_all_keys`、`ambiguous_normalized_property_is_rejected`、`exact_property_match_wins_over_normalization`、`nested_scalar_schema_is_rejected`、`composition_schemas_are_rejected`、`actual_property_name_is_used_in_layer`、`five_level_env_path_maps_to_typed_config`、`map_of_nested_structs_maps_from_env`、`nullable_nested_struct_maps_from_env`、`nullable_nested_map_maps_from_env`、`flattened_struct_properties_map_from_env`、`nested_enum_validates_and_maps_from_env`、`env_path_through_array_is_rejected`、`map_of_maps_maps_from_env_path`、`recursive_tree_maps_finite_deep_env_path`、`flatten_inside_nested_object_maps_from_env`、`deep_kebab_case_properties_map_from_env`、`deep_parent_child_env_conflict_is_rejected`、`deep_unknown_key_reports_known_properties`、`deep_arbitrary_env_path_builds_nested_object`、`root_ref_schema_maps_from_env`、`root_nullable_object_maps_from_env`、`map_of_nullable_structs_maps_deep_env_path` |
| `FC-PRE-006` | `integer_boolean_number_array_and_object_are_coerced`、`explicit_string_is_not_coerced`、`integer_boundaries_and_overflow`、`integer_accepts_whitespace_plus_sign_and_leading_zeros`、`number_accepts_exponent_and_rejects_overflow`、`boolean_is_case_insensitive_and_trims`、`string_preserves_raw_whitespace_and_numeric_looking_text`、`array_and_object_trim_surrounding_whitespace`、`union_prefers_parseable_json_then_falls_back_to_string`、`union_without_string_rejects_unparseable_text`、`nullable_union_accepts_null_and_value`、`only_null_type_accepts_literal_null_and_rejects_other`、`string_enum_infers_string_without_type`、`numeric_const_infers_json_number_without_type`、`numeric_enum_and_string_const_are_inferred_without_type`、`no_type_parses_json_then_keeps_string`、`invalid_container_types_are_rejected`、`container_contents_are_validated_after_coercion`、`nullable_nested_struct_accepts_null_and_json_text`、`nested_array_can_be_replaced_by_env_json_text`、`nested_arrays_of_arrays_load_from_env_json_text`、`optional_nested_array_accepts_json_text_and_null`、`array_of_nullable_structs_loads_from_env_json_text`、`map_of_nullable_structs_loads_from_env_json_text`、`nullable_any_of_string_is_coerced_as_string`、`optional_nested_enum_accepts_value_and_null`、`nullable_union_and_any_of_accept_padded_null`、`signed_integer_env_values_round_trip`、`unsigned_integer_env_values_round_trip` |
| `FC-PRE-007` | `full_pipeline_from_files_inline_env_to_typed_config`、`load_equals_load_value_then_deserialize`、`deserialize_error_exposes_serde_source`、`five_level_env_path_maps_to_typed_config`、`nested_object_and_array_pipeline_from_json_toml_inline_env`、`map_of_nested_structs_maps_from_env`、`nullable_nested_struct_maps_from_env`、`recursive_tree_maps_finite_deep_env_path`、`map_of_maps_maps_from_env_path`、`map_of_nullable_structs_maps_deep_env_path` |
| `FC-PRE-008` | `env_path_depth_over_limit_is_rejected` |
| `FC-POST-001` | `full_pipeline_from_files_inline_env_to_typed_config`、`env_json_object_deep_merges_with_file_layer`、`env_json_array_replaces_file_array`、`null_overlay_replaces_value_and_deserializes_to_none`、`last_added_source_wins_across_source_kinds`、`later_env_layers_override_earlier_env_layers`、`non_object_root_layers_follow_replace_semantics`、`layer_input_value_is_not_mutated`、`random_layer_sequences_match_reference_merge`、`merge_layers_match_reference_model`、`deeply_nested_objects_merge`、`large_flat_config_is_validated`、`nested_object_and_array_pipeline_from_json_toml_inline_env`、`nested_array_replacement_is_wholesale`、`nested_merge_preserves_siblings_and_replaces_arrays`、`nested_null_and_scalar_replacements_follow_merge_rules`、`nested_map_objects_deep_merge_across_layers` |
| `FC-POST-002` | `validation_runs_only_after_all_layers_are_merged`、`empty_loader_validates_empty_object`、`validation_collects_all_violations`、`violation_paths_escape_slash_tilde_and_unicode`、`missing_required_violation_uses_root_pointer`、`container_contents_are_validated_after_coercion`、`derived_schema_validates_nullable_and_rejects_unknown`、`nested_validation_reports_deep_paths`、`nested_missing_required_field_reports_parent_object` |
| `FC-POST-003` | `full_pipeline_merged_value_is_exact`、`load_equals_load_value_then_deserialize`、`empty_loader_validates_empty_object` |
| `FC-POST-004` | `parent_child_conflict_is_rejected`、`duplicate_normalized_paths_are_rejected_in_any_order`、`duplicate_variable_names_are_rejected`、`env_variable_order_does_not_affect_result`、`later_env_layers_override_earlier_env_layers`、`env_layers_follow_layer_precedence_without_cross_layer_conflict`、`deep_parent_child_env_conflict_is_rejected` |
| `FC-POST-005` | `derived_schema_has_draft_marker_required_and_additional_properties`、`generated_document_recompiles_and_validates`、`derived_enum_schema_round_trips_through_env`、`derived_map_schema_uses_additional_properties_schema`、`derived_schema_validates_nullable_and_rejects_unknown` |
| `FC-INV-001` | 全部错误路径端到端测试，以及 `env_mapping_errors_never_echo_values`、`read_file_error_exposes_path_and_source`、`parse_file_error_exposes_path_format_and_source`、`deserialize_error_exposes_serde_source` |
| `FC-INV-002` | `validation_runs_only_after_all_layers_are_merged`、`empty_loader_validates_empty_object`、`deserialize_error_exposes_serde_source` |
| `FC-INV-003` | `repeated_full_pipeline_loads_are_deterministic`、`repeated_validation_errors_are_deterministic`、`env_variable_order_does_not_affect_result`、`random_layer_sequences_match_reference_merge`、`merge_layers_match_reference_model`、`concurrent_loads_share_schema_safely` |
| `FC-INV-004` | `remote_and_file_refs_are_rejected_offline`、`concurrent_loads_share_schema_safely`、`errors_are_send_and_sync`；`unsafe_code = deny` 编译期约束 |
| `FC-ERR-001` | `invalid_schema_error_exposes_detail_and_source` |
| `FC-ERR-002` | `read_file_error_exposes_path_and_source`、`parse_file_error_exposes_path_format_and_source`、`unsupported_format_error_exposes_path`、`missing_file_reports_read_error`、`rejects_toml_nan_and_infinities` |
| `FC-ERR-003` | `violation_display_marks_root_and_nested_paths`、`violation_paths_escape_slash_tilde_and_unicode`、`missing_required_violation_uses_root_pointer`、`additional_properties_violations_point_to_each_extra_field`、`deep_pointer_escapes_slash_and_tilde` |
| `FC-ERR-004` | `env_mapping_error_exposes_variable_and_code_without_value`、`env_mapping_errors_never_echo_values` |
| `FC-ERR-005` | `deserialize_error_exposes_serde_source` |
| `FC-ERR-006` | `missing_required_violation_uses_root_pointer`、`empty_loader_validates_empty_object`、`nested_missing_required_field_reports_parent_object` |
| `FC-ERR-007` | `derived_schema_validates_nullable_and_rejects_unknown`、`validation_collects_all_violations`、`additional_properties_violations_point_to_each_extra_field`、`nested_validation_reports_deep_paths` |
| `FC-ERR-008` | `unicode_round_trips_through_all_source_kinds`、`unicode_file_name_and_contents_are_preserved`、`string_preserves_raw_whitespace_and_numeric_looking_text`、`special_characters_and_long_strings_are_preserved`、`violation_paths_escape_slash_tilde_and_unicode` |
| `FC-ERR-009` | `error_code_is_stable_for_each_category`、`codes_are_stable_upper_snake_case`、`code_and_message_are_stable`、`all_env_error_codes_are_stable_and_non_empty`、`code_exposes_shared_error_code`、`env_mapping_display_includes_code_and_message`、`errors_are_send_and_sync`、`config_error_codes_are_stable` |
| `FC-STA-001` | 不适用（无状态机） |

### 4.2 其他单元/集成测试追溯

下表补充主矩阵未逐项列出的测试；新增测试必须至少映射到一个 `FC-*` 编号。

| 约束编号 | 对应测试 |
| :--- | :--- |
| `FC-PRE-005` | `nullable_object_any_of_is_unwrapped_for_nested_paths`、`nullable_object_one_of_is_unwrapped_for_nested_paths`、`nested_nullable_wrappers_are_unwrapped`、`multi_branch_any_of_is_rejected`、`all_of_is_rejected_for_nested_paths` |
| `FC-PRE-001` / `FC-ERR-007` / `FC-INV-004` | `schema_from_json_file_is_loaded`、`schema_from_missing_file_reports_read_error`、`schema_is_send_and_sync`、`empty_unexpected_properties_fall_back_to_object_violation`、`additional_properties_are_expanded_per_field`、`document_returns_original_schema`、`schema_clone_remains_valid` |
| `FC-POST-002` / `FC-ERR-003` | `validation_error_lists_every_violation`、`non_validation_error_has_no_violations`、`validation_error_exposes_count_and_violations` |
| `FC-PRE-003` | `parses_valid_json`、`parses_valid_toml`、`reports_json_parse_error_with_path_and_format`、`reports_toml_parse_error_with_path_and_format` |
| `FC-POST-001` | `scalars_are_replaced`、`empty_overlay_keeps_base`、`non_object_overlay_replaces_object_base` |
| `FC-PRE-002` | `detects_supported_extensions_case_insensitively`、`rejects_unknown_or_missing_extensions`、`display_uses_uppercase_names` |
| `FC-POST-002` | `required_fields_can_be_split_across_layers` |
| `FC-PRE-002` | `file_source_is_read_lazily_at_load_time` |
| `FC-ERR-009` / `FC-INV-001` | `code_wraps_static_string_and_displays_it`、`codes_compare_by_value`、`try_new_accepts_valid_upper_snake_case_codes`、`try_new_rejects_invalid_codes` |

### 4.3 变异测试（cargo-mutants）

配置位于 `.cargo/mutants.toml`，只对生产代码生成变异；CI 由
`.github/workflows/mutation.yml` 驱动：Pull Request 与 `main` 推送执行
`--in-diff` 增量测试，每周一 03:00 UTC 与手动触发执行全量测试。

当前配置模块基线（2026-12-11，`--in-place`）；该表为配置模块历史快照，全局排除规则以 `.cargo/mutants.toml` 为准（当前 10 条规则，其中部分属于 error/log/security 模块）。本日 `read_text_file` 改为限长读取后，配置模块变异体集合发生变化，需在 CI 全量运行中刷新基线：

| 指标 | 数值 |
| :--- | :--- |
| 变异体总数 | 239 |
| 被测试杀死 | 211 |
| 不可编译（unviable） | 24 |
| 显式排除的等价/不可判定变异 | 4 |
| 存活（missed） | 0 |

排除项均在 `.cargo/mutants.toml` 中注明理由：循环计数器自乘导致的死循环、
`display_path` 仅影响预分配容量的等价算术、`merge_objects` 中被前置预检覆盖的
深度自增，以及 `value_has_type` 中被 f64 整数回退覆盖的冗余布尔分支。

## 5. 变更记录

| 日期 | 变更内容 | 兼容性 |
| :--- | :--- | :--- |
| 2026-12-10 | 初稿：定义 schema、分层合并、环境变量映射、校验与错误语义 | — |
| 2026-12-10 | 补充公共 API 端到端测试追溯矩阵；`additionalProperties` 违规按额外字段展开以严格落实 `FC-ERR-007`；修正环境对象层仍按对象深度合并的文档描述 | 错误类型不变；额外字段违规由对象级一条调整为按字段多条，实例路径更精确 |
| 2026-12-10 | 澄清契约：TOML 本地日期时间保留原生文本、无 `type` 时的 `enum`/`const` 推断规则、环境变量冲突按层检测 | 文档澄清，与现有实现一致 |
| 2026-12-10 | 环境变量路径解析支持仅含一个非 null 分支的可空 `anyOf`/`oneOf`（如 `Option<Struct>`）；补充深层对象/映射/数组/`flatten`/递归树嵌套端到端测试 | 非破坏性：原先返回 `EnvMapping` 的可空嵌套对象现可按路径映射 |
| 2026-12-11 | 新增 `FC-PRE-008`：环境变量路径深度上限 64，超限返回 `EnvMapping`，修复超深路径栈溢出；`FC-PRE-006` 明确 `null` 转换前 trim | 非破坏性：正常配置不受影响；超深路径由 abort 变为结构化错误 |
| 2026-12-11 | `ReadFile` / `ParseFile` 的 `Display` 增加根因摘要，落实 `FC-ERR-002`；补充对应测试 | 非破坏性：错误变体与 `source()` 链不变，仅展示更完整 |
| 2026-12-11 | 去除内联层加载时的不必要克隆（`Source::into_layer`）；`additionalProperties` 空集合防御；拆分超长测试模块 | 非破坏性：无公共 API 变化 |
| 2026-12-11 | 新增 crate 级 `error` 模块与稳定错误码：`ErrorCode`、`ErrorCodeProvider`、`ConfigErrorCode`、`EnvErrorCode`；`ConfigError::EnvMapping.reason` 改为 `code`，落实 `FC-ERR-009` | **破坏性**：`EnvMapping` 字段类型由 `String` 改为 `EnvErrorCode`；错误码字符串为新增稳定契约 |
| 2026-12-11 | 拆分 `env.rs` 的冲突检测/插入逻辑到 `env/layer.rs`；`env`、`loader`、`schema` 的测试统一迁移到 `config/tests/`；补充测试 lint 放行原因、导入分组、release profile 与依赖选型说明 | 非破坏性：行为不变 |
| 2026-12-11 | 补齐 `FC-ERR-009` 全量错误码分类表：10 个 `ConfigErrorCode` 与 30 个 `EnvErrorCode` 的触发条件、上下文与测试追溯；修正 `FC-ERR-006` 为“schema 声明 required 时”的空对象语义 | 非破坏性：文档补全与澄清，行为不变 |
| 2026-12-11 | 补充 BVA 三点测试（路径深度 63/64/65、整数 `i64::MIN-1`、`u64::MAX-1`）、PBT（随机层序列与整数 env 往返）、特殊字符/长字符串测试、全量错误码稳定性测试；新增 `.cargo/mutants.toml` 与手动变异测试 CI 入口 | 非破坏性：测试与 CI 增强，无公共 API 变化 |
| 2026-12-11 | 明确 `EnvMapping.reason` -> `code` 破坏性变更的版本策略：`0.1.0` 未发布，无弃用版本；迁移指引见 `docs/api/rustex-core/config.md` | 破坏性变更保持；补齐发布前兼容性记录 |
| 2026-12-11 | 新增 `FC-PRE-009`：单文件 8 MiB 上限与配置合并深度 128 上限，超限返回 `FileTooLarge` / `MergeDepthExceeded`；新增 `CONFIG_FILE_TOO_LARGE`、`CONFIG_MERGE_DEPTH_EXCEEDED` 两个稳定错误码 | 非破坏性：正常配置不受影响；超大文件/超深合并由未定义行为变为结构化错误 |
| 2026-12-11 | 配置端到端测试按模块重组：入口 `tests/config.rs`，子模块位于 `tests/config/`；后续业务模块按同样结构扩展 | 非破坏性：测试名称与语义不变，仅调整组织方式 |
| 2026-12-11 | 引入自动变异测试：239 个变异体中 211 个被杀死、24 个 unviable、4 个等价/不可判定变异显式排除、0 个存活；新增 PR/`main` 增量与每周全量 CI | 非破坏性：测试与 CI 增强，无公共 API 变化 |
| 2026-12-11 | 整理端到端测试目录：配置域共享设施与夹具从 `tests/` 根目录收敛到 `tests/config/support/`、`tests/config/fixtures/`；`env_*` / `nested_*` 子模块按主题归入 `config/env/`、`config/nested/` | 非破坏性：测试名称与语义不变，仅调整组织方式与夹具路径 |
| 2026-12-11 | 整理单元测试目录：`src/config/tests/` 按被测模块分为 `env/`、`loader/`，`schema.rs` 与 `error/env_code.rs` 统一收敛；测试名称与断言不变，`env_code` 测试改挂到 `error::env_code::tests` | 非破坏性：仅调整文件组织方式与测试模块挂载点 |
| 2026-12-11 | `ConfigError::InvalidSchema` 增加 typed `source()`；配置文件读取改为限长读取器，消除 metadata 与读取之间的 TOCTOU 窗口；`env` 测试拆分出 `schema.rs` | **破坏性**：`InvalidSchema` 新增 `source` 字段；行为不变 |
