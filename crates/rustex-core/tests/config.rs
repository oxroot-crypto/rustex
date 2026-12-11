//! 配置模块的端到端测试入口。
//!
//! 该文件只负责组织配置域的子模块；配置域专用的共享设施与夹具均位于
//! `tests/config/support/` 与 `tests/config/fixtures/`，不再占用 `tests/`
//! 根目录。后续其它业务模块按 `tests/<module>.rs` + `tests/<module>/` 的
//! 结构组织，域内可按主题继续划分子目录（例如 `env/`、`nested/`）。

#[path = "config/support/mod.rs"]
mod support;

#[path = "config/basic.rs"]
mod basic;

#[path = "config/schema.rs"]
mod schema;

#[path = "config/files.rs"]
mod files;

#[path = "config/pipeline.rs"]
mod pipeline;

#[path = "config/env/mapping.rs"]
mod env_mapping;

#[path = "config/env/paths.rs"]
mod env_paths;

#[path = "config/env/conflicts.rs"]
mod env_conflicts;

#[path = "config/env/coercion.rs"]
mod env_coercion;

#[path = "config/env/containers.rs"]
mod env_containers;

#[path = "config/nested/env.rs"]
mod nested_env;

#[path = "config/nested/merge.rs"]
mod nested_merge;

#[path = "config/nested/pipeline.rs"]
mod nested_pipeline;

#[path = "config/nested/deep.rs"]
mod nested_deep;

#[path = "config/errors.rs"]
mod errors;

#[path = "config/properties.rs"]
mod properties;

#[path = "config/robustness.rs"]
mod robustness;
