//! 配置层的深度合并。
//!
//! 合并规则：双方均为对象时递归合并；否则覆盖值整体替换基础值。
//! 数组不逐项合并，`null` 作为普通值参与覆盖。输入嵌套深度有上限，避免
//! 病态输入耗尽调用栈。

use serde_json::{Map, Value, map::Entry};

use crate::config::ConfigError;

/// 配置层合并的最大嵌套深度。
const MAX_MERGE_DEPTH: usize = 128;

/// 将 `overlay` 合并进 `base`。
///
/// # Arguments
/// * `base` - 被合并的基础值，会被原地修改。
/// * `overlay` - 覆盖层；所有权被消耗。
///
/// # Returns
/// 合并成功时返回 `Ok(())`；结果保留在 `base` 中。
///
/// # Errors
/// 当对象嵌套深度超过上限时返回 [`ConfigError::MergeDepthExceeded`]。
pub(crate) fn merge_into(base: &mut Value, overlay: Value) -> Result<(), ConfigError> {
    let depth = value_depth(&overlay);
    if depth > MAX_MERGE_DEPTH {
        return Err(ConfigError::MergeDepthExceeded {
            depth,
            max: MAX_MERGE_DEPTH,
        });
    }
    merge_into_at_depth(base, overlay, 0)
}

/// 迭代计算 JSON 值的最大嵌套深度，避免检查本身递归过深。
fn value_depth(value: &Value) -> usize {
    let mut stack = vec![(value, 0usize)];
    let mut max_depth = 0;
    while let Some((current, depth)) = stack.pop() {
        max_depth = max_depth.max(depth);
        match current {
            Value::Object(map) => stack.extend(map.values().map(|child| (child, depth + 1))),
            Value::Array(items) => stack.extend(items.iter().map(|child| (child, depth + 1))),
            _ => {}
        }
    }
    max_depth
}

fn merge_into_at_depth(base: &mut Value, overlay: Value, depth: usize) -> Result<(), ConfigError> {
    if depth > MAX_MERGE_DEPTH {
        return Err(ConfigError::MergeDepthExceeded {
            depth,
            max: MAX_MERGE_DEPTH,
        });
    }
    match (base, overlay) {
        (Value::Object(base_map), Value::Object(overlay_map)) => {
            merge_objects(base_map, overlay_map, depth)
        }
        (base_slot, overlay_value) => {
            *base_slot = overlay_value;
            Ok(())
        }
    }
}

fn merge_objects(
    base: &mut Map<String, Value>,
    overlay: Map<String, Value>,
    depth: usize,
) -> Result<(), ConfigError> {
    for (key, overlay_value) in overlay {
        match base.entry(key) {
            Entry::Occupied(mut entry) => {
                merge_into_at_depth(entry.get_mut(), overlay_value, depth + 1)?;
            }
            Entry::Vacant(entry) => {
                entry.insert(overlay_value);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    // 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use serde_json::json;

    use super::*;

    #[test]
    fn objects_are_deep_merged() {
        let mut base = json!({ "server": { "host": "localhost", "port": 1 } });
        let overlay = json!({ "server": { "port": 8080 } });

        merge_into(&mut base, overlay).expect("merge should succeed");

        assert_eq!(
            base,
            json!({ "server": { "host": "localhost", "port": 8080 } })
        );
    }

    #[test]
    fn arrays_are_replaced_not_merged() {
        let mut base = json!({ "tags": ["a", "b"] });

        merge_into(&mut base, json!({ "tags": ["c"] })).expect("merge should succeed");

        assert_eq!(base, json!({ "tags": ["c"] }));
    }

    #[test]
    fn scalars_are_replaced() {
        let mut base = json!({ "name": "old" });

        merge_into(&mut base, json!({ "name": "new" })).expect("merge should succeed");

        assert_eq!(base, json!({ "name": "new" }));
    }

    #[test]
    fn null_overlay_replaces_value() {
        let mut base = json!({ "name": "old" });

        merge_into(&mut base, json!({ "name": null })).expect("merge should succeed");

        assert_eq!(base, json!({ "name": null }));
    }

    #[test]
    fn empty_overlay_keeps_base() {
        let mut base = json!({ "name": "old" });

        merge_into(&mut base, json!({})).expect("merge should succeed");

        assert_eq!(base, json!({ "name": "old" }));
    }

    #[test]
    fn non_object_overlay_replaces_object_base() {
        let mut base = json!({ "server": { "port": 1 } });

        merge_into(&mut base, json!({ "server": "disabled" })).expect("merge should succeed");

        assert_eq!(base, json!({ "server": "disabled" }));
    }

    #[test]
    fn merge_depth_limit_is_enforced() {
        let mut base = json!({});
        let mut overlay = json!(1);
        for _ in 0..=MAX_MERGE_DEPTH {
            overlay = json!({ "level": overlay });
        }

        let error = merge_into(&mut base, overlay).expect_err("depth limit must be enforced");

        assert!(matches!(
            error,
            ConfigError::MergeDepthExceeded { max, .. } if max == MAX_MERGE_DEPTH
        ));
    }

    fn nested(depth: usize, leaf: Value) -> Value {
        let mut value = leaf;
        for _ in 0..depth {
            value = json!({ "level": value });
        }
        value
    }

    #[test]
    fn merge_depth_exactly_at_limit_is_allowed() {
        let mut base = json!(0);
        let overlay = nested(MAX_MERGE_DEPTH, json!(1));

        merge_into(&mut base, overlay.clone()).expect("depth == MAX_MERGE_DEPTH must be allowed");

        assert_eq!(base, overlay);
    }

    #[test]
    fn merge_depth_one_over_limit_is_rejected_with_exact_depth() {
        let mut base = json!(0);
        let overlay = nested(MAX_MERGE_DEPTH + 1, json!(1));

        let error = merge_into(&mut base, overlay).expect_err("depth > MAX_MERGE_DEPTH must fail");

        assert!(matches!(
            error,
            ConfigError::MergeDepthExceeded { depth, max }
                if depth == MAX_MERGE_DEPTH + 1 && max == MAX_MERGE_DEPTH
        ));
    }

    #[test]
    fn recursive_merge_exactly_at_limit_is_allowed() {
        let mut base = nested(MAX_MERGE_DEPTH, json!({ "leaf": 1 }));
        let overlay = nested(MAX_MERGE_DEPTH, json!({}));

        merge_into(&mut base, overlay).expect("recursion at exactly MAX_MERGE_DEPTH must succeed");

        let mut leaf = &base;
        for _ in 0..MAX_MERGE_DEPTH {
            leaf = &leaf["level"];
        }
        assert_eq!(leaf, &json!({ "leaf": 1 }));
    }

    #[test]
    fn recursive_merge_one_over_limit_is_rejected_with_exact_depth() {
        // 递归进入叶对象的标量字段时，实际调用深度达到 129。
        let mut base = nested(MAX_MERGE_DEPTH, json!({ "leaf": 1 }));
        let overlay = nested(MAX_MERGE_DEPTH, json!({ "extra": 2 }));

        let error = merge_into(&mut base, overlay).expect_err("depth > MAX_MERGE_DEPTH must fail");

        assert!(matches!(
            error,
            ConfigError::MergeDepthExceeded { depth, max }
                if depth == MAX_MERGE_DEPTH + 1 && max == MAX_MERGE_DEPTH
        ));
    }

    #[test]
    fn value_depth_counts_arrays_exactly() {
        let mut overlay = json!(1);
        for _ in 0..MAX_MERGE_DEPTH {
            overlay = json!([overlay]);
        }
        let mut base = json!(0);
        merge_into(&mut base, overlay.clone()).expect("array depth == MAX_MERGE_DEPTH is allowed");

        let mut too_deep = json!(1);
        for _ in 0..=MAX_MERGE_DEPTH {
            too_deep = json!([too_deep]);
        }
        let error = merge_into(&mut json!(0), too_deep).expect_err("array depth over limit fails");
        assert!(matches!(
            error,
            ConfigError::MergeDepthExceeded { depth, .. } if depth == MAX_MERGE_DEPTH + 1
        ));
    }
}
