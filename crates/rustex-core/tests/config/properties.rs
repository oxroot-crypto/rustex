//! 配置加载的性质测试（PBT）：随机层序列合并与整数环境变量转换。

// 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use proptest::prelude::*;
use rustex_core::config::{ConfigLoader, ConfigSchema};
use serde_json::{Map, Value, json};

use crate::support::random::reference_merge;

fn arb_json(depth: u32) -> BoxedStrategy<Value> {
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::Bool),
        any::<i64>().prop_map(|number| Value::Number(number.into())),
        any::<String>().prop_map(Value::String),
    ];

    if depth == 0 {
        return leaf.boxed();
    }

    prop_oneof![
        leaf,
        prop::collection::vec(arb_json(depth - 1), 0..4).prop_map(Value::Array),
        prop::collection::btree_map("[a-c]".prop_map(String::from), arb_json(depth - 1), 0..4)
            .prop_map(|object| Value::Object(object.into_iter().collect::<Map<String, Value>>())),
    ]
    .boxed()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    #[test]
    fn merge_layers_match_reference_model(layers in prop::collection::vec(arb_json(2), 0..5)) {
        let schema = ConfigSchema::from_json_schema(json!({})).unwrap();
        let expected = layers
            .iter()
            .fold(json!({}), |base, overlay| reference_merge(&base, overlay));

        let mut loader = ConfigLoader::new(schema);
        for layer in &layers {
            loader = loader.layer(layer.clone());
        }

        let actual = loader.load_value().unwrap();
        prop_assert_eq!(actual, expected);
    }

    #[test]
    fn signed_integer_env_values_round_trip(value in any::<i64>()) {
        let schema = ConfigSchema::from_json_schema(json!({
            "type": "object",
            "additionalProperties": false,
            "properties": { "value": { "type": "integer" } }
        }))
        .unwrap();

        let loaded = ConfigLoader::new(schema)
            .env("APP_", [("APP_VALUE", value.to_string())])
            .load_value()
            .unwrap();

        prop_assert_eq!(&loaded["value"], &json!(value));
    }

    #[test]
    fn unsigned_integer_env_values_round_trip(value in any::<u64>()) {
        let schema = ConfigSchema::from_json_schema(json!({
            "type": "object",
            "additionalProperties": false,
            "properties": { "value": { "type": "integer" } }
        }))
        .unwrap();

        let loaded = ConfigLoader::new(schema)
            .env("APP_", [("APP_VALUE", value.to_string())])
            .load_value()
            .unwrap();

        prop_assert_eq!(&loaded["value"], &json!(value));
    }
}
