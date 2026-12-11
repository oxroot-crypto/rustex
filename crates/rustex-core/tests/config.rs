//! 配置模块的端到端测试入口。
//!
//! 该文件只负责组织配置域的子模块；后续其它业务模块可在 `tests/` 下建立
//! 同级入口（例如 `tests/auth.rs` + `tests/auth/`），避免测试文件按技术
//! 类型堆叠在 `tests/` 根目录。

mod support;

#[path = "config/basic.rs"]
mod basic;

#[path = "config/schema.rs"]
mod schema;

#[path = "config/files.rs"]
mod files;

#[path = "config/pipeline.rs"]
mod pipeline;

#[path = "config/env_mapping.rs"]
mod env_mapping;

#[path = "config/env_paths.rs"]
mod env_paths;

#[path = "config/env_conflicts.rs"]
mod env_conflicts;

#[path = "config/env_coercion.rs"]
mod env_coercion;

#[path = "config/env_containers.rs"]
mod env_containers;

#[path = "config/nested_env.rs"]
mod nested_env;

#[path = "config/nested_merge.rs"]
mod nested_merge;

#[path = "config/nested_pipeline.rs"]
mod nested_pipeline;

#[path = "config/nested_deep.rs"]
mod nested_deep;

#[path = "config/errors.rs"]
mod errors;

#[path = "config/properties.rs"]
mod properties;

#[path = "config/robustness.rs"]
mod robustness;
