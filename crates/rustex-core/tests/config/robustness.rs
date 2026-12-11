//! 配置加载的健壮性端到端测试：确定性、并发、随机合并性质、Unicode 与进程环境。

// 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::process::Command;

use rustex_core::config::{ConfigLoader, ConfigSchema};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::support::random::{Lcg, random_value, reference_merge};
use crate::support::{E2eConfig, E2eFeatures, E2eServer, TempFile};

const BASE_JSON: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/config/fixtures/e2e/base.json"
);
const OVERLAY_TOML: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/config/fixtures/e2e/overlay.toml"
);

/// 确定性测试的重复次数。
const REPEAT_COUNT: usize = 50;
/// 随机合并测试的种子数量。
const RANDOM_SEED_COUNT: u64 = 200;
/// 大对象测试的字段数量。
const LARGE_OBJECT_FIELDS: usize = 500;
/// 深层嵌套测试的层数。
const DEEP_NESTING_LEVELS: usize = 30;

fn full_loader() -> ConfigLoader {
    let schema = ConfigSchema::for_type::<E2eConfig>().unwrap();
    ConfigLoader::new(schema)
        .file(BASE_JSON)
        .file(OVERLAY_TOML)
        .layer(json!({ "server": { "host": "inline.example" } }))
        .env(
            "RUSTEX_",
            [
                ("RUSTEX_SERVER__HOST", "env.example"),
                ("RUSTEX_TAGS", r#"["env","overrides"]"#),
            ],
        )
}

fn expected_config() -> E2eConfig {
    E2eConfig {
        name: "rustex".to_owned(),
        port: 7100,
        tags: vec!["env".to_owned(), "overrides".to_owned()],
        server: E2eServer {
            host: "env.example".to_owned(),
            port: 8100,
        },
        description: Some("基础配置 🚀".to_owned()),
        features: E2eFeatures { beta_enabled: true },
    }
}

fn invalid_validation_loader() -> ConfigLoader {
    let schema = ConfigSchema::from_json_schema(json!({
        "type": "object",
        "required": ["name", "port"],
        "additionalProperties": false,
        "properties": {
            "name": { "type": "string" },
            "port": { "type": "integer", "minimum": 1 }
        }
    }))
    .unwrap();
    ConfigLoader::new(schema).layer(json!({ "name": 1, "port": 0, "extra": true }))
}

#[test]
fn repeated_full_pipeline_loads_are_deterministic() {
    let first = full_loader().load_value().unwrap();

    for _ in 0..REPEAT_COUNT {
        assert_eq!(full_loader().load_value().unwrap(), first);
    }
}

#[test]
fn repeated_validation_errors_are_deterministic() {
    let first = invalid_validation_loader()
        .load_value()
        .unwrap_err()
        .violations()
        .expect("应为校验错误")
        .to_vec();

    for _ in 0..REPEAT_COUNT {
        let error = invalid_validation_loader().load_value().unwrap_err();
        assert_eq!(error.violations().unwrap().to_vec(), first);
    }
}

#[test]
fn env_variable_order_does_not_affect_result() {
    let schema = ConfigSchema::from_json_schema(json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "alpha": { "type": "integer" },
            "beta": { "type": "string" }
        }
    }))
    .unwrap();

    let forward = ConfigLoader::new(schema.clone())
        .env("APP_", [("APP_ALPHA", "1"), ("APP_BETA", "two")])
        .load_value()
        .unwrap();
    let reverse = ConfigLoader::new(schema)
        .env("APP_", [("APP_BETA", "two"), ("APP_ALPHA", "1")])
        .load_value()
        .unwrap();

    assert_eq!(forward, reverse);
}

#[test]
fn concurrent_loads_share_schema_safely() {
    let schema = ConfigSchema::for_type::<E2eConfig>().unwrap();
    let expected = expected_config();

    std::thread::scope(|scope| {
        for _ in 0..8 {
            let schema = schema.clone();
            let expected = &expected;
            scope.spawn(move || {
                for _ in 0..10 {
                    let config: E2eConfig = ConfigLoader::new(schema.clone())
                        .file(BASE_JSON)
                        .file(OVERLAY_TOML)
                        .layer(json!({ "server": { "host": "inline.example" } }))
                        .env(
                            "RUSTEX_",
                            [
                                ("RUSTEX_SERVER__HOST", "env.example"),
                                ("RUSTEX_TAGS", r#"["env","overrides"]"#),
                            ],
                        )
                        .load()
                        .unwrap();
                    assert_eq!(&config, expected);
                }
            });
        }
    });
}

#[test]
fn random_layer_sequences_match_reference_merge() {
    let schema = ConfigSchema::from_json_schema(json!({})).unwrap();

    for seed in 0..RANDOM_SEED_COUNT {
        let mut rng = Lcg(seed);
        let layer_count = 1 + rng.below(5);
        let layers = (0..layer_count)
            .map(|_| random_value(&mut rng, 2))
            .collect::<Vec<_>>();

        let expected = layers
            .iter()
            .fold(json!({}), |base, overlay| reference_merge(&base, overlay));

        let mut loader = ConfigLoader::new(schema.clone());
        for layer in layers {
            loader = loader.layer(layer);
        }
        assert_eq!(loader.load_value().unwrap(), expected, "seed = {seed}");
    }
}

#[test]
fn large_flat_config_is_validated() {
    let schema = ConfigSchema::from_json_schema(json!({
        "type": "object",
        "additionalProperties": { "type": "integer" }
    }))
    .unwrap();
    let mut object = Map::new();
    for index in 0..LARGE_OBJECT_FIELDS {
        object.insert(format!("key_{index}"), json!(index));
    }

    let value = ConfigLoader::new(schema)
        .layer(Value::Object(object))
        .load_value()
        .unwrap();

    assert_eq!(value.as_object().unwrap().len(), LARGE_OBJECT_FIELDS);
    assert_eq!(
        value[format!("key_{}", LARGE_OBJECT_FIELDS - 1).as_str()],
        json!(LARGE_OBJECT_FIELDS - 1)
    );
}

#[test]
fn deeply_nested_objects_merge() {
    fn nested(depth: usize, leaf: i64) -> Value {
        let mut value = json!(leaf);
        for _ in 0..depth {
            value = json!({ "level": value });
        }
        value
    }

    let merged = ConfigLoader::new(ConfigSchema::from_json_schema(json!({})).unwrap())
        .layer(nested(DEEP_NESTING_LEVELS, 0))
        .layer(nested(DEEP_NESTING_LEVELS, 1))
        .load_value()
        .unwrap();

    let mut cursor = &merged;
    for _ in 0..DEEP_NESTING_LEVELS {
        cursor = &cursor["level"];
    }
    assert_eq!(cursor, 1);
}

#[derive(Debug, Deserialize, JsonSchema, PartialEq)]
struct UnicodeConfig {
    from_json: String,
    from_toml: String,
    from_inline: String,
    from_env: String,
}

#[test]
fn unicode_round_trips_through_all_source_kinds() {
    let json_file = TempFile::new("json", r#"{"from_json":"Rustex 🚀 配置"}"#);
    let toml_file = TempFile::new("toml", "from_toml = \"مرحبا بالعالم\"\n");
    let schema = ConfigSchema::for_type::<UnicodeConfig>().unwrap();

    let config: UnicodeConfig = ConfigLoader::new(schema)
        .file(json_file.path())
        .file(toml_file.path())
        .layer(json!({ "from_inline": "e\u{301} 组合字符" }))
        .env("APP_", [("APP_FROM_ENV", "零宽\u{200B}空格")])
        .load()
        .unwrap();

    assert_eq!(config.from_json, "Rustex 🚀 配置");
    assert_eq!(config.from_toml, "مرحبا بالعالم");
    assert_eq!(config.from_inline, "e\u{301} 组合字符");
    assert_eq!(config.from_env, "零宽\u{200B}空格");
}

#[test]
#[ignore = "由 env_from_process_reads_process_environment 以子进程方式调用"]
fn env_from_process_child() {
    if std::env::var_os("RUSTEX_E2E_CHILD").is_none() {
        return;
    }
    let schema = ConfigSchema::from_json_schema(json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "host": { "type": "string" },
            "port": { "type": "integer" }
        }
    }))
    .unwrap();

    let value = ConfigLoader::new(schema)
        .env_from_process("RUSTEX_E2E_PROCESS_")
        .load_value()
        .unwrap();

    assert_eq!(value, json!({ "host": "child", "port": 4321 }));
}

#[test]
fn env_from_process_reads_process_environment() {
    let output = Command::new(std::env::current_exe().unwrap())
        // 测试入口为 tests/config.rs，子进程中的完整测试名带 robustness:: 前缀。
        .args([
            "--exact",
            "robustness::env_from_process_child",
            "--ignored",
            "--test-threads=1",
        ])
        .env("RUSTEX_E2E_CHILD", "1")
        .env("RUSTEX_E2E_PROCESS_HOST", "child")
        .env("RUSTEX_E2E_PROCESS_PORT", "4321")
        .output()
        .unwrap();

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "子进程失败：\nstdout: {stdout}\nstderr: {stderr}"
    );
    assert!(
        stdout.contains("1 passed"),
        "子进程未运行目标测试：\n{stdout}"
    );
}

#[cfg(windows)]
#[test]
#[ignore = "由 env_from_process_skips_non_unicode_values 以子进程方式调用"]
fn env_from_process_non_unicode_child() {
    if std::env::var_os("RUSTEX_E2E_CHILD").is_none() {
        return;
    }
    let schema = ConfigSchema::from_json_schema(json!({ "type": "object" })).unwrap();

    let value = ConfigLoader::new(schema)
        .env_from_process("RUSTEX_E2E_PROCESS_")
        .load_value()
        .unwrap();

    assert_eq!(value, json!({ "PORT": 1 }));
}

#[cfg(windows)]
#[test]
fn env_from_process_skips_non_unicode_values() {
    use std::os::windows::ffi::OsStringExt;

    let invalid_value = std::ffi::OsString::from_wide(&[0xD800]);
    let invalid_name = std::ffi::OsString::from_wide(&[0xDC00]);
    let output = Command::new(std::env::current_exe().unwrap())
        // 测试入口为 tests/config.rs，子进程中的完整测试名带 robustness:: 前缀。
        .args([
            "--exact",
            "robustness::env_from_process_non_unicode_child",
            "--ignored",
            "--test-threads=1",
        ])
        .env("RUSTEX_E2E_CHILD", "1")
        .env("RUSTEX_E2E_PROCESS_PORT", "1")
        .env("RUSTEX_E2E_PROCESS_BAD", invalid_value)
        .env(invalid_name, "1")
        .output()
        .unwrap();

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "子进程失败：\nstdout: {stdout}\nstderr: {stderr}"
    );
    assert!(
        stdout.contains("1 passed"),
        "子进程未运行目标测试：\n{stdout}"
    );
}
