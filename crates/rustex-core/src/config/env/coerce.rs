//! 环境变量字符串按 schema 声明的 JSON 类型转换。
//!
//! 仅含一个非 `null` 分支的可空 `anyOf`/`oneOf` 会按该分支类型转换，
//! trim 后原文为 `null` 时保留为 JSON `null`。

use serde_json::{Number, Value};

use crate::config::error::{EnvErrorCode, EnvErrorKind};

use super::{
    MAX_REF_DEPTH, is_null_only_schema, nullable_variant_branches, resolve_ref, type_names,
};

/// 将环境变量原始字符串按叶子 schema 转换为 JSON 值。
///
/// `None` 表示 schema 允许任意值：先尝试解析 JSON，失败则保留原文。
/// 返回的错误只描述期望类型，不回显原始值。
pub(super) fn coerce(
    root: &Value,
    schema: Option<&Value>,
    raw: &str,
) -> Result<Value, EnvErrorCode> {
    coerce_inner(root, schema, raw, 0)
}

fn coerce_inner(
    root: &Value,
    schema: Option<&Value>,
    raw: &str,
    depth: usize,
) -> Result<Value, EnvErrorCode> {
    if depth > MAX_REF_DEPTH {
        return Err(EnvErrorCode::new(EnvErrorKind::NullableDepthExceeded {
            max: MAX_REF_DEPTH,
        }));
    }
    let Some(schema) = schema else {
        return Ok(parse_json_or_string(raw));
    };
    let schema = resolve_ref(root, schema)?;

    if let Some(value) = coerce_nullable_variant(root, schema, raw, depth)? {
        return Ok(value);
    }

    coerce_typed(schema, raw)
}

/// 按 schema 的 `type` 声明进行具体类型转换。
fn coerce_typed(schema: &Value, raw: &str) -> Result<Value, EnvErrorCode> {
    let types = type_names(schema)?;
    if types.is_empty() {
        return Ok(infer_without_type(schema, raw));
    }

    if is_null_literal(raw) && types.contains(&"null") {
        return Ok(Value::Null);
    }

    let non_null = types
        .iter()
        .copied()
        .filter(|name| *name != "null")
        .collect::<Vec<_>>();

    if non_null.is_empty() {
        return if is_null_literal(raw) {
            Ok(Value::Null)
        } else {
            Err(EnvErrorCode::new(EnvErrorKind::ExpectedNull))
        };
    }

    if non_null.len() == 1 {
        return coerce_as(non_null[0], raw);
    }

    if let Ok(parsed) = serde_json::from_str::<Value>(raw)
        && non_null.iter().any(|name| value_has_type(&parsed, name))
    {
        return Ok(parsed);
    }
    if non_null.contains(&"string") {
        Ok(Value::String(raw.to_owned()))
    } else {
        Err(EnvErrorCode::new(EnvErrorKind::UnionMismatch {
            expected: non_null.join("`/`"),
        }))
    }
}

/// 处理仅含一个非 null 分支的可空 `anyOf`/`oneOf`。
///
/// 返回 `None` 表示不是可展开的单分支可空组合，交回原有类型转换逻辑。
fn coerce_nullable_variant(
    root: &Value,
    schema: &Value,
    raw: &str,
    depth: usize,
) -> Result<Option<Value>, EnvErrorCode> {
    let Some(branches) = nullable_variant_branches(schema) else {
        return Ok(None);
    };
    let mut non_null = Vec::with_capacity(branches.len());
    let mut has_null = false;
    for branch in branches {
        let branch = resolve_ref(root, branch)?;
        if is_null_only_schema(branch) {
            has_null = true;
        } else {
            non_null.push(branch);
        }
    }
    match non_null.as_slice() {
        [only] => {
            if is_null_literal(raw) && has_null {
                Ok(Some(Value::Null))
            } else {
                coerce_inner(root, Some(*only), raw, depth + 1).map(Some)
            }
        }
        [] => {
            if is_null_literal(raw) {
                Ok(Some(Value::Null))
            } else {
                Err(EnvErrorCode::new(EnvErrorKind::ExpectedNull))
            }
        }
        _ => Ok(None),
    }
}

fn infer_without_type(schema: &Value, raw: &str) -> Value {
    if let Some(constant) = schema.get("const") {
        return if constant.is_string() {
            Value::String(raw.to_owned())
        } else {
            parse_json_or_string(raw)
        };
    }
    if let Some(Value::Array(values)) = schema.get("enum")
        && !values.is_empty()
        && values.iter().all(Value::is_string)
    {
        return Value::String(raw.to_owned());
    }
    parse_json_or_string(raw)
}

/// 按非 `null` 类型转换值；`null` 由 [`coerce_typed`] 提前处理，不会传入本函数。
fn coerce_as(kind: &str, raw: &str) -> Result<Value, EnvErrorCode> {
    match kind {
        "string" => Ok(Value::String(raw.to_owned())),
        "boolean" => coerce_boolean(raw),
        "integer" => coerce_integer(raw),
        "number" => coerce_number(raw),
        "array" => coerce_container(raw, "array"),
        "object" => coerce_container(raw, "object"),
        other => Err(EnvErrorCode::new(EnvErrorKind::UnsupportedSchemaType {
            kind: other.to_owned(),
        })),
    }
}

/// `null` 字面量允许前后空白，与 boolean/integer/number 的空白处理保持一致。
fn is_null_literal(raw: &str) -> bool {
    raw.trim() == "null"
}

fn coerce_boolean(raw: &str) -> Result<Value, EnvErrorCode> {
    let value = raw.trim();
    if value.eq_ignore_ascii_case("true") {
        Ok(Value::Bool(true))
    } else if value.eq_ignore_ascii_case("false") {
        Ok(Value::Bool(false))
    } else {
        Err(EnvErrorCode::new(EnvErrorKind::InvalidBoolean))
    }
}

fn coerce_integer(raw: &str) -> Result<Value, EnvErrorCode> {
    let value = raw.trim();
    if let Ok(parsed) = value.parse::<i64>() {
        return Ok(Value::Number(Number::from(parsed)));
    }
    if let Ok(parsed) = value.parse::<u64>() {
        return Ok(Value::Number(Number::from(parsed)));
    }
    Err(EnvErrorCode::new(EnvErrorKind::InvalidInteger))
}

fn coerce_number(raw: &str) -> Result<Value, EnvErrorCode> {
    match serde_json::from_str::<Value>(raw.trim()) {
        Ok(value) if value.is_number() => Ok(value),
        _ => Err(EnvErrorCode::new(EnvErrorKind::InvalidNumber)),
    }
}

fn coerce_container(raw: &str, kind: &str) -> Result<Value, EnvErrorCode> {
    match serde_json::from_str::<Value>(raw.trim()) {
        Ok(value) if value_has_type(&value, kind) => Ok(value),
        _ => Err(EnvErrorCode::new(EnvErrorKind::InvalidContainer {
            kind: kind.to_owned(),
        })),
    }
}

fn value_has_type(value: &Value, kind: &str) -> bool {
    match kind {
        "null" => value.is_null(),
        "boolean" => value.is_boolean(),
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "number" => value.is_number(),
        "integer" => {
            value.is_i64()
                || value.is_u64()
                || value.as_f64().is_some_and(|number| number.fract() == 0.0)
        }
        _ => false,
    }
}

fn parse_json_or_string(raw: &str) -> Value {
    match serde_json::from_str(raw) {
        Ok(value) => value,
        Err(_) => Value::String(raw.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    // 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use serde_json::json;

    use super::*;

    fn nested_nullable(depth: usize) -> Value {
        let mut schema = json!({ "type": "string" });
        for _ in 0..depth {
            schema = json!({ "anyOf": [schema, { "type": "null" }] });
        }
        schema
    }

    #[test]
    fn nullable_variant_depth_limit_is_enforced_at_exact_boundary() {
        let at_limit = nested_nullable(MAX_REF_DEPTH);
        assert_eq!(
            coerce(&json!({}), Some(&at_limit), "value").unwrap(),
            json!("value")
        );

        let over_limit = nested_nullable(MAX_REF_DEPTH + 1);
        assert_eq!(
            coerce(&json!({}), Some(&over_limit), "value")
                .unwrap_err()
                .as_str(),
            "CONFIG_ENV_NULLABLE_DEPTH_EXCEEDED"
        );
    }

    #[test]
    fn nullable_variant_with_only_null_branches_rejects_non_null_text() {
        let schema = json!({
            "anyOf": [
                { "type": "null" },
                { "type": ["null"] }
            ]
        });

        assert_eq!(
            coerce(&json!({}), Some(&schema), "1").unwrap_err().as_str(),
            "CONFIG_ENV_EXPECTED_NULL"
        );
        assert_eq!(
            coerce(&json!({}), Some(&schema), "null").unwrap(),
            Value::Null
        );
    }

    #[test]
    fn number_coercion_rejects_non_number_json_values() {
        for raw in ["true", "null", "\"x\"", "[]", "{}"] {
            assert_eq!(
                coerce_number(raw).unwrap_err().as_str(),
                "CONFIG_ENV_INVALID_NUMBER",
                "{raw}"
            );
        }
    }

    #[test]
    fn value_has_type_matrix_is_exact() {
        assert!(value_has_type(&json!(null), "null"));
        assert!(!value_has_type(&json!(1), "null"));

        assert!(value_has_type(&json!(true), "boolean"));
        assert!(!value_has_type(&json!(1), "boolean"));

        assert!(value_has_type(&json!({}), "object"));
        assert!(!value_has_type(&json!([]), "object"));

        assert!(value_has_type(&json!([]), "array"));
        assert!(!value_has_type(&json!({}), "array"));

        assert!(value_has_type(&json!("x"), "string"));
        assert!(!value_has_type(&json!(1), "string"));

        assert!(value_has_type(&json!(1.5), "number"));
        assert!(value_has_type(&json!(1), "number"));
        assert!(!value_has_type(&json!("1"), "number"));

        assert!(value_has_type(&json!(1), "integer"));
        assert!(value_has_type(&json!(u64::MAX), "integer"));
        assert!(value_has_type(&json!(1.0), "integer"));
        assert!(!value_has_type(&json!(1.5), "integer"));
        assert!(!value_has_type(&json!("1"), "integer"));
        assert!(!value_has_type(&json!(true), "integer"));

        assert!(!value_has_type(&json!(1), "unknown"));
    }
}
