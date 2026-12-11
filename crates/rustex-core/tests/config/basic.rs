//! 配置基础设施的公共 API 端到端集成测试。

// 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use rustex_core::config::{ConfigLoader, ConfigSchema};
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct AppConfig {
    name: String,
    port: u16,
    tags: Vec<String>,
}

#[test]
fn layers_toml_file_and_environment_variables() {
    let schema = ConfigSchema::for_type::<AppConfig>().unwrap();
    let fixture = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/config/fixtures/app.toml"
    );

    let config = ConfigLoader::new(schema)
        .file(fixture)
        .env("RUSTEX_", [("RUSTEX_PORT", "9000")])
        .load::<AppConfig>()
        .unwrap();

    assert_eq!(
        config,
        AppConfig {
            name: "rustex".to_owned(),
            port: 9000,
            tags: vec!["core".to_owned()],
        }
    );
}
