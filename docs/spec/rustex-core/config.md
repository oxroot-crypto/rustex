# 配置基础设施（config）形式化契约

> 状态：已生效
> 模块路径：`crates/rustex-core/src/config/`
> 最后更新：2026-12-10
> 风险等级：一般（判定依据：模块不涉及资金、安全关键逻辑、并发状态机或持久化；但位于外部输入边界，错误必须显式且结构化，因此错误语义与测试覆盖仍按强制项执行）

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
| `FC-PRE-001` | 前置约束 | 传给 `ConfigSchema` 的文档必须是 `jsonschema`（Draft 2020-12 及受支持草稿）可编译的有效 JSON Schema，且编译必须在离线模式下成功 | 编译失败返回 `ConfigError::InvalidSchema { detail }`；远程 `$ref` 不得触发网络访问 |
| `FC-PRE-002` | 前置约束 | 文件源扩展名必须为 `.json` 或 `.toml`（ASCII 大小写不敏感）；文件必须可读 | 未知扩展名返回 `ConfigError::UnsupportedFormat`；读取失败返回 `ConfigError::ReadFile { path, source }` |
| `FC-PRE-003` | 前置约束 | 文件内容必须可解析为 JSON 兼容值；TOML 日期时间转换为字符串（offset date-time 为 RFC 3339，local date-time/date/time 保留 TOML 原生文本），TOML `NaN`/`±inf` 无法表示为 JSON 数字，必须拒绝 | 解析/转换失败返回 `ConfigError::ParseFile { path, format, source }`，保留根因 |
| `FC-PRE-004` | 前置约束 | 环境变量前缀不得为空；仅处理名称以该前缀开头（逐字节区分大小写）的变量；去掉前缀后的键不得为空，以 `__` 分割后的每个路径段不得为空；`env_from_process` 对名称或值不是有效 Unicode 的变量按约定跳过（该边界行为在 API 文档中显式声明） | 违反返回 `ConfigError::EmptyEnvPrefix` 或 `ConfigError::EnvMapping { variable, reason }` |
| `FC-PRE-005` | 前置约束 | 环境变量路径必须能沿 schema 的 `properties` / `additionalProperties` / 同文档本地 `$ref` / 仅含一个非 null 分支的 `anyOf`/`oneOf`（典型为可空包装）解析：属性名先精确匹配，再按“忽略 ASCII 大小写与 `_`/`-`”归一化匹配，归一化命中多个属性视为歧义；schema 声明了 `properties` 且未显式允许 `additionalProperties` 时，未知键必须拒绝；`allOf` 与包含多个非 null 分支的 `anyOf`/`oneOf` 无法按路径展开 | 违反返回 `ConfigError::EnvMapping`，错误信息包含变量名与原因，不包含原始值 |
| `FC-PRE-006` | 前置约束 | 环境变量值必须按 schema 声明的 JSON 类型转换：`string` 保持原文；`boolean` 接受大小写不敏感的 `true`/`false`；`integer` 接受十进制整数（`i64`/`u64`）；`number` 接受合法 JSON 数字；`array`/`object` 接受 JSON 文本；类型为联合时优先匹配可解析类型，否则回退到 `string`（若允许）；仅含一个非 null 分支的 `anyOf`/`oneOf` 按该分支类型转换；schema 允许 `null` 且原文为 `null` 时转换为 JSON `null`；无 `type` 时，`enum` 全为字符串或 `const` 为字符串则保留原文，否则先按 JSON 解析、失败则保留原文 | 显式类型转换失败返回 `ConfigError::EnvMapping`，不得静默回退 |
| `FC-PRE-007` | 前置约束 | 类型化加载目标 `T` 必须可由已校验的 JSON 值反序列化 | 失败返回 `ConfigError::Deserialize { source }`，保留 serde 根因 |
| `FC-POST-001` | 后置约束 | 合并满足：`merge(base, overlay)` 对双方均为对象时递归合并；否则 overlay 整体替换 base；数组不逐项合并；源值不被原地修改 | 结果由 `load_value` 暴露；无隐式删除语义，`null` 作为普通值覆盖 |
| `FC-POST-002` | 后置约束 | 校验必须在所有层合并完成后、反序列化之前执行；校验失败必须收集全部违规项，且不得产出 `T` | 返回 `ConfigError::Validation { violations }`，每项含实例 JSON Pointer、schema JSON Pointer 与消息 |
| `FC-POST-003` | 后置约束 | `load_value` 返回通过校验的合并值；`load::<T>` 等价于先 `load_value` 再 `serde_json::from_value::<T>` | `load` 失败时不存在部分构造的配置对象 |
| `FC-POST-004` | 后置约束 | 每个环境变量只映射到一个路径；同一环境变量层内，同一路径重复映射、或父子路径同时被环境变量赋值（如 `SERVER` 与 `SERVER__PORT`）必须拒绝；不同环境变量层之间遵循层顺序覆盖（后加入的层优先） | 返回 `ConfigError::EnvMapping`，环境层不产生部分结果 |
| `FC-POST-005` | 后置约束 | `ConfigSchema::for_type::<T>()` 使用 `schemars` 生成 Draft 2020-12 schema，生成文档可直接用于编译与校验 | 生成 schema 无法编译时返回 `ConfigError::InvalidSchema` |
| `FC-INV-001` | 系统不变量 | 不存在静默失败：所有可预期失败均返回结构化 `ConfigError`，不吞掉 `Result` | 代码审计 + 错误路径测试 |
| `FC-INV-002` | 系统不变量 | 任何失败路径均不返回部分类型化配置 | `load` 仅在全部校验与反序列化成功后返回 `Ok` |
| `FC-INV-003` | 系统不变量 | 相同输入与相同层顺序必然得到相同的合并结果或相同错误；环境变量输入顺序不影响冲突判定 | 冲突在插入前统一检测；确定性测试 |
| `FC-INV-004` | 系统不变量 | schema 编译/校验全程离线，不访问网络；不使用 `unsafe`、不读写全局可变状态 | 远程 `$ref` 测试必须失败；`unsafe_code = deny` |
| `FC-ERR-001` | 异常与边界 | 无效 schema 的错误信息必须包含底层原因摘要 | `ConfigError::InvalidSchema.detail` 非空 |
| `FC-ERR-002` | 异常与边界 | 文件错误必须包含路径；解析错误还必须包含格式与根因 | `ReadFile` / `ParseFile` / `UnsupportedFormat` |
| `FC-ERR-003` | 异常与边界 | 每个校验违规必须携带实例路径与 schema 路径；根路径以空字符串存储、展示为 `<root>` | `ConfigViolation` 访问器与 `Display` |
| `FC-ERR-004` | 异常与边界 | 环境变量错误不得包含变量原始值（防泄漏）；必须包含变量名与原因 | 错误 `Display` 审计测试 |
| `FC-ERR-005` | 异常与边界 | 反序列化错误必须保留 serde 根因 | `ConfigError::Deserialize.source` |
| `FC-ERR-006` | 异常与边界 | 空对象或缺少 schema `required` 字段必须校验失败 | `ConfigError::Validation`，违规消息包含字段名 |
| `FC-ERR-007` | 异常与边界 | schema 通过 `additionalProperties: false` 禁止额外字段时，每个额外字段必须产生一条校验违规，实例路径按 RFC 6901 指向该字段（如 `/extra`、`/a~1b`） | `ConfigError::Validation`，`ConfigViolation.instance_path()` 指向额外字段，消息包含字段名 |
| `FC-ERR-008` | 异常与边界 | Unicode / Emoji 字符串必须原样保留，不因加载、合并、校验、反序列化而损坏 | 端到端字符串相等断言 |
| `FC-STA-001` | 状态机 | 不适用：本模块无状态机、无生命周期流转 | — |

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
| `FC-PRE-006` | `env_integer_boolean_and_array_are_coerced`、`env_explicit_string_is_not_coerced`、`invalid_env_number_is_rejected`、`invalid_env_boolean_is_rejected`、`invalid_env_array_is_rejected`、`nullable_env_value_accepts_json_null` | Passed |
| `FC-PRE-007` | `deserialize_failure_reports_error` | Passed |
| `FC-POST-001` | `later_sources_override_earlier_scalars`、`objects_are_deep_merged`、`arrays_are_replaced_not_merged`、`null_overlay_replaces_value` | Passed |
| `FC-POST-002` | `validation_runs_on_merged_value`、`all_validation_violations_are_collected`、`missing_required_property_is_rejected`、`extra_property_is_rejected_when_schema_disallows` | Passed |
| `FC-POST-003` | `load_equals_deserializing_load_value`、`load_value_is_validated` | Passed |
| `FC-POST-004` | `conflicting_env_paths_are_rejected`、`parent_child_env_conflict_is_rejected` | Passed |
| `FC-POST-005` | `for_type_generates_draft_2020_12_schema` | Passed |
| `FC-INV-001` | 全部错误路径测试 + 代码审计（生产代码无 `unwrap`/`expect`/`panic`） | Passed |
| `FC-INV-002` | `deserialize_failure_reports_error`、`validation_failure_returns_no_value` | Passed |
| `FC-INV-003` | `load_value_is_deterministic`、`conflict_detection_is_order_independent` | Passed |
| `FC-INV-004` | `remote_ref_schema_is_rejected_offline`、`unsafe_code = deny` 编译期约束 | Passed |
| `FC-ERR-001` | `invalid_schema_error_contains_detail` | Passed |
| `FC-ERR-002` | `missing_file_reports_read_error`、`malformed_json_file_reports_parse_error`、`malformed_toml_file_reports_parse_error`、`rejects_toml_nan_float`、`unsupported_file_extension_is_rejected` | Passed |
| `FC-ERR-003` | `validation_violation_contains_json_pointers`、`violation_display_marks_root` | Passed |
| `FC-ERR-004` | `env_error_does_not_echo_value` | Passed |
| `FC-ERR-005` | `deserialize_failure_reports_error` | Passed |
| `FC-ERR-006` | `missing_required_property_is_rejected` | Passed |
| `FC-ERR-007` | `extra_property_is_rejected_when_schema_disallows`、`additional_properties_violations_point_to_each_extra_field`、`derived_schema_validates_nullable_and_rejects_unknown`、`validation_collects_all_violations` | Passed |
| `FC-ERR-008` | `unicode_values_are_preserved` | Passed |
| `FC-STA-001` | 不适用（无状态机） | N/A |

### 4.1 端到端测试追溯（公共 API）

端到端套件位于 `crates/rustex-core/tests/`，仅通过 `rustex_core::config` 公共 API 驱动，
使用真实 JSON/TOML 文件与环境变量层，覆盖「schema 构造 → 分层读取 → 合并 → 校验 → 强类型反序列化」全路径。
上表为模块内单元测试主追溯（个别行同时包含端到端用例）；下表补充公共 API 端到端覆盖。

| 套件 | 覆盖角度 |
| :--- | :--- |
| `config_e2e_pipeline.rs` | 全链路层叠、层顺序、深度合并、数组替换、`null` 覆盖、校验时机、懒加载文件 |
| `config_e2e_files.rs` | 扩展名识别、JSON/TOML 解析、TOML 日期时间/数组表/NaN/∞、UTF-8 与文件系统错误 |
| `config_e2e_env_mapping.rs` | 前缀、路径段、`properties`/`additionalProperties`/本地 `$ref`、歧义、父子冲突、防泄漏 |
| `config_e2e_env_coercion.rs` | 类型转换、整数/浮点边界、联合类型、`null`、无 `type` 推断、容器内容校验 |
| `config_e2e_schema.rs` | `schemars` 生成、Draft 2020-12/2019-09/07、离线引用、布尔 schema、JSON Pointer 转义 |
| `config_e2e_nested.rs` | 深层对象/映射/数组、可空嵌套对象、`serde(flatten)`、嵌套枚举、深层合并与深层 JSON Pointer |
| `config_e2e_nested_deep.rs` | 映射套映射、递归树、嵌套 `flatten`、深层 kebab-case、数组套数组、任意深层路径、深层冲突 |
| `config_e2e_errors.rs` | 错误 `Display`、`source` 链、`violations()` 访问器、公共 re-export |
| `config_e2e_robustness.rs` | 确定性、并发共享 schema、随机层序列对比参考合并、深嵌套、Unicode、进程环境与非 Unicode 跳过 |

| 约束编号 | 端到端测试 |
| :--- | :--- |
| `FC-PRE-001` | `derived_schema_has_draft_marker_required_and_additional_properties`、`generated_document_recompiles_and_validates`、`from_json_schema_supports_draft_07`、`from_json_schema_supports_draft_2019_09`、`invalid_schema_is_rejected_with_detail`、`remote_and_file_refs_are_rejected_offline`、`unresolved_local_ref_is_rejected`、`local_ref_schema_compiles_and_validates`、`boolean_schemas_are_supported`、`schema_from_json_file_loads_and_validates`、`deep_nested_schema_generates_defs_chain` |
| `FC-PRE-002` | `loads_json_with_uppercase_extension`、`loads_toml_with_mixed_case_extension`、`unsupported_or_missing_extension_is_rejected_before_reading`、`missing_file_reports_read_error`、`directory_path_reports_read_error`、`invalid_utf8_file_reports_read_error`、`config_format_extension_matrix` |
| `FC-PRE-003` | `toml_datetime_variants_become_strings`、`toml_array_of_tables_and_nested_tables_convert`、`toml_float_is_converted_to_json_number`、`rejects_toml_nan_and_infinities`、`toml_integer_boundaries_are_preserved`、`json_number_boundaries_are_preserved`、`empty_json_file_reports_parse_error`、`empty_toml_file_is_empty_object`、`toml_duplicate_key_reports_parse_error`、`json_root_array_is_rejected_by_object_schema` |
| `FC-PRE-004` | `empty_prefix_is_rejected_even_without_variables`、`prefix_matching_is_case_sensitive`、`empty_key_after_prefix_is_rejected`、`empty_path_segment_is_rejected`、`env_variables_without_prefix_are_ignored`、`env_from_process_reads_process_environment`、`env_from_process_skips_non_unicode_values` |
| `FC-PRE-005` | `derived_schema_maps_nested_kebab_case_properties`、`derived_map_schema_maps_dynamic_properties`、`local_ref_chain_resolves`、`local_ref_with_escaped_pointer_segment_resolves`、`cyclic_local_ref_reports_depth_limit`、`unknown_key_reports_known_properties`、`additional_properties_true_allows_unknown_key`、`additional_properties_schema_types_unknown_key`、`additional_properties_false_rejects_unknown_key`、`empty_properties_declaration_rejects_all_keys`、`ambiguous_normalized_property_is_rejected`、`exact_property_match_wins_over_normalization`、`nested_scalar_schema_is_rejected`、`composition_schemas_are_rejected`、`actual_property_name_is_used_in_layer`、`five_level_env_path_maps_to_typed_config`、`map_of_nested_structs_maps_from_env`、`nullable_nested_struct_maps_from_env`、`nullable_nested_map_maps_from_env`、`flattened_struct_properties_map_from_env`、`nested_enum_validates_and_maps_from_env`、`env_path_through_array_is_rejected`、`map_of_maps_maps_from_env_path`、`recursive_tree_maps_finite_deep_env_path`、`flatten_inside_nested_object_maps_from_env`、`deep_kebab_case_properties_map_from_env`、`deep_parent_child_env_conflict_is_rejected`、`deep_unknown_key_reports_known_properties`、`deep_arbitrary_env_path_builds_nested_object`、`root_ref_schema_maps_from_env`、`root_nullable_object_maps_from_env`、`map_of_nullable_structs_maps_deep_env_path` |
| `FC-PRE-006` | `integer_boolean_number_array_and_object_are_coerced`、`explicit_string_is_not_coerced`、`integer_boundaries_and_overflow`、`integer_accepts_whitespace_plus_sign_and_leading_zeros`、`number_accepts_exponent_and_rejects_overflow`、`boolean_is_case_insensitive_and_trims`、`string_preserves_raw_whitespace_and_numeric_looking_text`、`array_and_object_trim_surrounding_whitespace`、`union_prefers_parseable_json_then_falls_back_to_string`、`union_without_string_rejects_unparseable_text`、`nullable_union_accepts_null_and_value`、`only_null_type_accepts_literal_null_and_rejects_other`、`string_enum_infers_string_without_type`、`numeric_const_infers_json_number_without_type`、`numeric_enum_and_string_const_are_inferred_without_type`、`no_type_parses_json_then_keeps_string`、`invalid_container_types_are_rejected`、`container_contents_are_validated_after_coercion`、`nullable_nested_struct_accepts_null_and_json_text`、`nested_array_can_be_replaced_by_env_json_text`、`nested_arrays_of_arrays_load_from_env_json_text`、`optional_nested_array_accepts_json_text_and_null`、`array_of_nullable_structs_loads_from_env_json_text`、`map_of_nullable_structs_loads_from_env_json_text`、`nullable_any_of_string_is_coerced_as_string`、`optional_nested_enum_accepts_value_and_null` |
| `FC-PRE-007` | `full_pipeline_from_files_inline_env_to_typed_config`、`load_equals_load_value_then_deserialize`、`deserialize_error_exposes_serde_source`、`five_level_env_path_maps_to_typed_config`、`nested_object_and_array_pipeline_from_json_toml_inline_env`、`map_of_nested_structs_maps_from_env`、`nullable_nested_struct_maps_from_env`、`recursive_tree_maps_finite_deep_env_path`、`map_of_maps_maps_from_env_path`、`map_of_nullable_structs_maps_deep_env_path` |
| `FC-POST-001` | `full_pipeline_from_files_inline_env_to_typed_config`、`env_json_object_deep_merges_with_file_layer`、`env_json_array_replaces_file_array`、`null_overlay_replaces_value_and_deserializes_to_none`、`last_added_source_wins_across_source_kinds`、`later_env_layers_override_earlier_env_layers`、`non_object_root_layers_follow_replace_semantics`、`layer_input_value_is_not_mutated`、`random_layer_sequences_match_reference_merge`、`deeply_nested_objects_merge`、`large_flat_config_is_validated`、`nested_object_and_array_pipeline_from_json_toml_inline_env`、`nested_array_replacement_is_wholesale`、`nested_merge_preserves_siblings_and_replaces_arrays`、`nested_null_and_scalar_replacements_follow_merge_rules`、`nested_map_objects_deep_merge_across_layers` |
| `FC-POST-002` | `validation_runs_only_after_all_layers_are_merged`、`empty_loader_validates_empty_object`、`validation_collects_all_violations`、`violation_paths_escape_slash_tilde_and_unicode`、`missing_required_violation_uses_root_pointer`、`container_contents_are_validated_after_coercion`、`derived_schema_validates_nullable_and_rejects_unknown`、`nested_validation_reports_deep_paths`、`nested_missing_required_field_reports_parent_object` |
| `FC-POST-003` | `full_pipeline_merged_value_is_exact`、`load_equals_load_value_then_deserialize`、`empty_loader_validates_empty_object` |
| `FC-POST-004` | `parent_child_conflict_is_rejected`、`duplicate_normalized_paths_are_rejected_in_any_order`、`duplicate_variable_names_are_rejected`、`env_variable_order_does_not_affect_result`、`later_env_layers_override_earlier_env_layers`、`env_layers_follow_layer_precedence_without_cross_layer_conflict`、`deep_parent_child_env_conflict_is_rejected` |
| `FC-POST-005` | `derived_schema_has_draft_marker_required_and_additional_properties`、`generated_document_recompiles_and_validates`、`derived_enum_schema_round_trips_through_env`、`derived_map_schema_uses_additional_properties_schema`、`derived_schema_validates_nullable_and_rejects_unknown` |
| `FC-INV-001` | 全部错误路径端到端测试，以及 `env_mapping_errors_never_echo_values`、`read_file_error_exposes_path_and_source`、`parse_file_error_exposes_path_format_and_source`、`deserialize_error_exposes_serde_source` |
| `FC-INV-002` | `validation_runs_only_after_all_layers_are_merged`、`empty_loader_validates_empty_object`、`deserialize_error_exposes_serde_source` |
| `FC-INV-003` | `repeated_full_pipeline_loads_are_deterministic`、`repeated_validation_errors_are_deterministic`、`env_variable_order_does_not_affect_result`、`random_layer_sequences_match_reference_merge`、`concurrent_loads_share_schema_safely` |
| `FC-INV-004` | `remote_and_file_refs_are_rejected_offline`、`concurrent_loads_share_schema_safely`、`errors_are_send_and_sync`；`unsafe_code = deny` 编译期约束 |
| `FC-ERR-001` | `invalid_schema_error_exposes_detail_and_has_no_source` |
| `FC-ERR-002` | `read_file_error_exposes_path_and_source`、`parse_file_error_exposes_path_format_and_source`、`unsupported_format_error_exposes_path`、`missing_file_reports_read_error`、`rejects_toml_nan_and_infinities` |
| `FC-ERR-003` | `violation_display_marks_root_and_nested_paths`、`violation_paths_escape_slash_tilde_and_unicode`、`missing_required_violation_uses_root_pointer`、`additional_properties_violations_point_to_each_extra_field`、`deep_pointer_escapes_slash_and_tilde` |
| `FC-ERR-004` | `env_mapping_error_exposes_variable_and_reason_without_value`、`env_mapping_errors_never_echo_values` |
| `FC-ERR-005` | `deserialize_error_exposes_serde_source` |
| `FC-ERR-006` | `missing_required_violation_uses_root_pointer`、`empty_loader_validates_empty_object`、`nested_missing_required_field_reports_parent_object` |
| `FC-ERR-007` | `derived_schema_validates_nullable_and_rejects_unknown`、`validation_collects_all_violations`、`additional_properties_violations_point_to_each_extra_field`、`nested_validation_reports_deep_paths` |
| `FC-ERR-008` | `unicode_round_trips_through_all_source_kinds`、`unicode_file_name_and_contents_are_preserved`、`string_preserves_raw_whitespace_and_numeric_looking_text`、`violation_paths_escape_slash_tilde_and_unicode` |
| `FC-STA-001` | 不适用（无状态机） |

## 5. 变更记录

| 日期 | 变更内容 | 兼容性 |
| :--- | :--- | :--- |
| 2026-12-10 | 初稿：定义 schema、分层合并、环境变量映射、校验与错误语义 | — |
| 2026-12-10 | 补充公共 API 端到端测试追溯矩阵；`additionalProperties` 违规按额外字段展开以严格落实 `FC-ERR-007`；修正环境对象层仍按对象深度合并的文档描述 | 错误类型不变；额外字段违规由对象级一条调整为按字段多条，实例路径更精确 |
| 2026-12-10 | 澄清契约：TOML 本地日期时间保留原生文本、无 `type` 时的 `enum`/`const` 推断规则、环境变量冲突按层检测 | 文档澄清，与现有实现一致 |
| 2026-12-10 | 环境变量路径解析支持仅含一个非 null 分支的可空 `anyOf`/`oneOf`（如 `Option<Struct>`）；补充深层对象/映射/数组/`flatten`/递归树嵌套端到端测试 | 非破坏性：原先返回 `EnvMapping` 的可空嵌套对象现可按路径映射 |
