//! 配置层的深度合并。
//!
//! 合并规则：双方均为对象时递归合并；否则覆盖值整体替换基础值。
//! 数组不逐项合并，`null` 作为普通值参与覆盖。

use serde_json::{Map, Value, map::Entry};

/// 将 `overlay` 合并进 `base`。
///
/// # Arguments
/// * `base` - 被合并的基础值，会被原地修改。
/// * `overlay` - 覆盖层；所有权被消耗。
///
/// # Returns
/// 无返回值；结果保留在 `base` 中。
pub(crate) fn merge_into(base: &mut Value, overlay: Value) {
    match (base, overlay) {
        (Value::Object(base_map), Value::Object(overlay_map)) => {
            merge_objects(base_map, overlay_map);
        }
        (base_slot, overlay_value) => *base_slot = overlay_value,
    }
}

fn merge_objects(base: &mut Map<String, Value>, overlay: Map<String, Value>) {
    for (key, overlay_value) in overlay {
        match base.entry(key) {
            Entry::Occupied(mut entry) => merge_into(entry.get_mut(), overlay_value),
            Entry::Vacant(entry) => {
                entry.insert(overlay_value);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn objects_are_deep_merged() {
        let mut base = json!({ "server": { "host": "localhost", "port": 1 } });
        let overlay = json!({ "server": { "port": 8080 } });

        merge_into(&mut base, overlay);

        assert_eq!(
            base,
            json!({ "server": { "host": "localhost", "port": 8080 } })
        );
    }

    #[test]
    fn arrays_are_replaced_not_merged() {
        let mut base = json!({ "tags": ["a", "b"] });

        merge_into(&mut base, json!({ "tags": ["c"] }));

        assert_eq!(base, json!({ "tags": ["c"] }));
    }

    #[test]
    fn scalars_are_replaced() {
        let mut base = json!({ "name": "old" });

        merge_into(&mut base, json!({ "name": "new" }));

        assert_eq!(base, json!({ "name": "new" }));
    }

    #[test]
    fn null_overlay_replaces_value() {
        let mut base = json!({ "name": "old" });

        merge_into(&mut base, json!({ "name": null }));

        assert_eq!(base, json!({ "name": null }));
    }

    #[test]
    fn empty_overlay_keeps_base() {
        let mut base = json!({ "name": "old" });

        merge_into(&mut base, json!({}));

        assert_eq!(base, json!({ "name": "old" }));
    }

    #[test]
    fn non_object_overlay_replaces_object_base() {
        let mut base = json!({ "server": { "port": 1 } });

        merge_into(&mut base, json!({ "server": "disabled" }));

        assert_eq!(base, json!({ "server": "disabled" }));
    }
}
