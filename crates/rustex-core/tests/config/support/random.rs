//! 确定性随机数与合并参考模型，供 PBT 与健壮性测试复用。

use serde_json::{Map, Value, json};

/// 线性同余伪随机数生成器，保证测试可复现。
pub(crate) struct Lcg(pub(crate) u64);

impl Lcg {
    /// 生成下一个伪随机数。
    pub(crate) fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0
    }

    /// 生成 `[0, upper)` 范围内的伪随机数。
    pub(crate) fn below(&mut self, upper: u64) -> u64 {
        self.next() % upper
    }
}

/// 生成深度受限的随机 JSON 值。
pub(crate) fn random_value(rng: &mut Lcg, depth: u32) -> Value {
    let variants = if depth == 0 { 4 } else { 7 };
    match rng.below(variants) {
        0 => Value::Null,
        1 => Value::Bool(rng.below(2) == 0),
        2 => Value::Number((rng.below(200) as i64 - 100).into()),
        3 => Value::String(format!("s{}", rng.below(8))),
        4 => Value::Array(
            (0..rng.below(4))
                .map(|_| random_value(rng, depth - 1))
                .collect(),
        ),
        5 => {
            let mut object = Map::new();
            for key in ["a", "b", "c"] {
                if rng.below(2) == 0 {
                    object.insert(key.to_owned(), random_value(rng, depth - 1));
                }
            }
            Value::Object(object)
        }
        _ => Value::String(String::new()),
    }
}

/// 参考合并模型：对象递归合并，其余值整体替换。
pub(crate) fn reference_merge(base: &Value, overlay: &Value) -> Value {
    match (base, overlay) {
        (Value::Object(base_map), Value::Object(overlay_map)) => {
            let mut merged = base_map.clone();
            for (key, overlay_value) in overlay_map {
                match merged.get_mut(key) {
                    Some(slot) => *slot = reference_merge(slot, overlay_value),
                    None => {
                        merged.insert(key.clone(), overlay_value.clone());
                    }
                }
            }
            Value::Object(merged)
        }
        (_, overlay_value) => overlay_value.clone(),
    }
}

#[cfg(test)]
mod tests {
    // 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;

    #[test]
    fn reference_merge_handles_nested_objects() {
        let merged = reference_merge(
            &json!({ "server": { "host": "localhost", "port": 1 } }),
            &json!({ "server": { "port": 8080 } }),
        );

        assert_eq!(
            merged,
            json!({ "server": { "host": "localhost", "port": 8080 } })
        );
    }
}
