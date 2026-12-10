//! 环境变量层：按 schema 解析键路径并转换值。
//!
//! 键路径使用 `__` 分割；属性匹配先精确比较，再忽略 ASCII 大小写与 `_`/`-`
//! 归一化比较。仅含一个非 `null` 分支的 `anyOf`/`oneOf`（典型为 `Option<Struct>`
//! 可空包装）会被展开后继续按路径解析。schema 声明了 `properties` 且未显式允许
//! `additionalProperties` 时，未知键会被拒绝，避免拼写错误被静默忽略。

mod coerce;

#[cfg(test)]
mod tests;

use serde_json::{Map, Value};

use crate::config::ConfigError;

/// 同文档 `$ref` 的最大解析层数，防御循环引用。
pub(super) const MAX_REF_DEPTH: usize = 32;
/// 构造环境变量层。
pub(crate) fn build_layer(
    schema_document: &Value,
    prefix: &str,
    vars: &[(String, String)],
) -> Result<Value, ConfigError> {
    if prefix.is_empty() {
        return Err(ConfigError::EmptyEnvPrefix);
    }

    let mut mappings = Vec::new();
    for (variable, raw_value) in vars {
        let Some(remainder) = variable.strip_prefix(prefix) else {
            continue;
        };
        if remainder.is_empty() {
            return Err(env_error(variable, "去掉前缀后变量名为空"));
        }

        let segments = remainder.split("__").collect::<Vec<_>>();
        if segments.iter().any(|segment| segment.is_empty()) {
            return Err(env_error(variable, "路径段不能为空（层级分隔符为 `__`）"));
        }

        let (path, leaf_schema) = resolve_path(schema_document, variable, &segments)?;
        let value = coerce::coerce(schema_document, leaf_schema, raw_value)
            .map_err(|reason| env_error(variable, &reason))?;
        mappings.push(Mapping {
            variable,
            path,
            value,
        });
    }

    reject_conflicts(&mappings)?;

    let mut layer = Value::Object(Map::new());
    for mapping in mappings {
        insert_path(&mut layer, &mapping.path, mapping.value)
            .map_err(|reason| env_error(mapping.variable, &reason))?;
    }
    Ok(layer)
}

/// 单条环境变量映射结果。
struct Mapping<'a> {
    variable: &'a str,
    path: Vec<String>,
    value: Value,
}

/// 路径解析结果：schema 中的实际属性路径与叶子 schema。
type ResolvedPath<'a> = (Vec<String>, Option<&'a Value>);

fn resolve_path<'a>(
    root: &'a Value,
    variable: &str,
    segments: &[&str],
) -> Result<ResolvedPath<'a>, ConfigError> {
    let mut path = Vec::with_capacity(segments.len());
    let mut current = Some(root);

    for segment in segments {
        let (property, child) =
            child_schema(root, current, segment).map_err(|reason| env_error(variable, &reason))?;
        path.push(property);
        current = child;
    }

    let leaf = match current {
        Some(schema) => {
            Some(resolve_ref(root, schema).map_err(|reason| env_error(variable, &reason))?)
        }
        None => None,
    };
    Ok((path, leaf))
}

/// 解析某个路径段对应的 schema 属性。
fn child_schema<'a>(
    root: &'a Value,
    schema: Option<&'a Value>,
    segment: &str,
) -> Result<(String, Option<&'a Value>), String> {
    let Some(schema) = schema else {
        return Ok((segment.to_owned(), None));
    };
    let schema = resolve_object_schema(root, schema)?;

    if let Some(properties_value) = schema.get("properties") {
        let properties = properties_value
            .as_object()
            .ok_or_else(|| "schema 的 `properties` 必须是对象".to_owned())?;
        if let Some((property, child)) = match_property(properties, segment)? {
            return Ok((property, Some(child)));
        }
        return match additional_property(schema, true)? {
            Additional::Forbidden => Err(unknown_key_error(properties, segment)),
            Additional::Any => Ok((segment.to_owned(), None)),
            Additional::Schema(child) => Ok((segment.to_owned(), Some(child))),
        };
    }

    ensure_object_schema(schema)?;
    match additional_property(schema, false)? {
        Additional::Forbidden => Err(format!(
            "schema 未声明属性 `{segment}`，且 `additionalProperties` 为 false"
        )),
        Additional::Any => Ok((segment.to_owned(), None)),
        Additional::Schema(child) => Ok((segment.to_owned(), Some(child))),
    }
}

/// 解析用于继续向下映射的对象 schema。
///
/// `Option<Struct>` 会生成 `anyOf: [$ref, {"type":"null"}]`；这里展开仅含一个
/// 非 null 分支的可空 `anyOf`/`oneOf`，使嵌套环境变量仍可按路径映射。包含多个
/// 非 null 分支的组合 schema 语义不唯一，保持拒绝。
fn resolve_object_schema<'a>(root: &'a Value, schema: &'a Value) -> Result<&'a Value, String> {
    let mut current = resolve_ref(root, schema)?;
    for _ in 0..=MAX_REF_DEPTH {
        let Some(branches) = nullable_variant_branches(current) else {
            return Ok(current);
        };
        let mut non_null = Vec::with_capacity(branches.len());
        for branch in branches {
            let branch = resolve_ref(root, branch)?;
            if !is_null_only_schema(branch) {
                non_null.push(branch);
            }
        }
        match non_null.as_slice() {
            [only] => current = *only,
            [] => return Err("组合 schema 没有可映射的非 null 分支".to_owned()),
            _ => return Err("组合 schema 包含多个非 null 分支，无法按路径展开".to_owned()),
        }
    }
    Err("可空组合 schema 解析层数过深".to_owned())
}

/// 识别纯 `anyOf`/`oneOf` 包装；带 `type`/`properties`/`additionalProperties`/`allOf`
/// 的 schema 按普通对象处理，不在此展开。
pub(super) fn nullable_variant_branches(schema: &Value) -> Option<&Vec<Value>> {
    if schema.get("type").is_some()
        || schema.get("properties").is_some()
        || schema.get("additionalProperties").is_some()
        || schema.get("allOf").is_some()
    {
        return None;
    }
    schema
        .get("anyOf")
        .or_else(|| schema.get("oneOf"))
        .and_then(Value::as_array)
}

pub(super) fn is_null_only_schema(schema: &Value) -> bool {
    if matches!(schema.get("const"), Some(Value::Null)) {
        return true;
    }
    if let Some(Value::Array(values)) = schema.get("enum") {
        return values.len() == 1 && values[0].is_null();
    }
    match schema.get("type") {
        Some(Value::String(name)) => name == "null",
        Some(Value::Array(names)) => {
            !names.is_empty() && names.iter().all(|name| name.as_str() == Some("null"))
        }
        _ => false,
    }
}

/// 匹配属性名：精确优先，其次按归一化形式匹配。
fn match_property<'a>(
    properties: &'a Map<String, Value>,
    segment: &str,
) -> Result<Option<(String, &'a Value)>, String> {
    if let Some(schema) = properties.get(segment) {
        return Ok(Some((segment.to_owned(), schema)));
    }

    let target = normalize(segment);
    let mut candidates = properties
        .iter()
        .filter(|(name, _)| normalize(name) == target);

    let Some((name, schema)) = candidates.next() else {
        return Ok(None);
    };
    if candidates.next().is_some() {
        let names = properties
            .keys()
            .filter(|name| normalize(name) == target)
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join("`, `");
        return Err(format!(
            "路径段 `{segment}` 归一化后匹配到多个 schema 属性：`{names}`"
        ));
    }
    Ok(Some((name.clone(), schema)))
}

/// `additionalProperties` 的三种语义。
enum Additional<'a> {
    /// 显式禁止额外属性。
    Forbidden,
    /// 允许任意额外属性。
    Any,
    /// 额外属性由给定 schema 约束。
    Schema(&'a Value),
}

fn additional_property<'a>(
    schema: &'a Value,
    properties_declared: bool,
) -> Result<Additional<'a>, String> {
    match schema.get("additionalProperties") {
        Some(Value::Bool(true)) => Ok(Additional::Any),
        Some(Value::Bool(false)) => Ok(Additional::Forbidden),
        Some(value @ Value::Object(_)) => Ok(Additional::Schema(value)),
        Some(_) => Err("`additionalProperties` 必须是布尔值或对象".to_owned()),
        None => {
            if properties_declared {
                // JSON Schema 默认允许额外属性；环境变量层故意更严格，以拦截拼写错误。
                Ok(Additional::Forbidden)
            } else {
                Ok(Additional::Any)
            }
        }
    }
}

fn ensure_object_schema(schema: &Value) -> Result<(), String> {
    let types = type_names(schema)?;
    if types.is_empty() || types.contains(&"object") {
        if has_composition(schema) {
            return Err(
                "环境变量路径映射不支持 `allOf` 或未展开的 `anyOf`/`oneOf` 组合 schema".to_owned(),
            );
        }
        return Ok(());
    }
    Err(format!(
        "当前 schema 类型为 `{}`，无法映射嵌套环境变量",
        types.join("`/`")
    ))
}

fn has_composition(schema: &Value) -> bool {
    schema.get("allOf").is_some() || schema.get("anyOf").is_some() || schema.get("oneOf").is_some()
}

fn unknown_key_error(properties: &Map<String, Value>, segment: &str) -> String {
    let known = properties
        .keys()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join("`, `");
    if known.is_empty() {
        format!("schema 未声明属性 `{segment}`")
    } else {
        format!("schema 未声明属性 `{segment}`（已声明：`{known}`）")
    }
}

fn normalize(name: &str) -> String {
    name.chars()
        .filter(|character| *character != '_' && *character != '-')
        .map(|character| character.to_ascii_lowercase())
        .collect()
}

/// 同文档本地 `$ref` 解析。
pub(super) fn resolve_ref<'a>(root: &'a Value, schema: &'a Value) -> Result<&'a Value, String> {
    let mut current = schema;
    for _ in 0..=MAX_REF_DEPTH {
        let Some(reference) = current.get("$ref").and_then(Value::as_str) else {
            return Ok(current);
        };
        let pointer = reference
            .strip_prefix('#')
            .ok_or_else(|| format!("仅支持同文档本地 `$ref`，实际引用为 `{reference}`"))?;
        current = root
            .pointer(pointer)
            .ok_or_else(|| format!("无法解析 `$ref`：`{reference}`"))?;
    }
    Err(format!(
        "`$ref` 解析超过 {MAX_REF_DEPTH} 层，可能存在循环引用"
    ))
}

/// 读取 schema 的 `type` 声明；未声明时返回空列表。
pub(super) fn type_names(schema: &Value) -> Result<Vec<&str>, String> {
    match schema.get("type") {
        None => Ok(Vec::new()),
        Some(Value::String(name)) => Ok(vec![name.as_str()]),
        Some(Value::Array(names)) => names
            .iter()
            .map(|value| {
                value
                    .as_str()
                    .ok_or_else(|| "schema 的 `type` 数组只能包含字符串".to_owned())
            })
            .collect(),
        Some(_) => Err("schema 的 `type` 必须是字符串或字符串数组".to_owned()),
    }
}

fn reject_conflicts(mappings: &[Mapping<'_>]) -> Result<(), ConfigError> {
    // 环境变量数量受操作系统限制，通常只有几十个；O(n²) 检测换取稳定的重叠路径报告。
    for (index, left) in mappings.iter().enumerate() {
        for right in &mappings[index + 1..] {
            if is_prefix(&left.path, &right.path) || is_prefix(&right.path, &left.path) {
                let reason = format!(
                    "变量 `{}` 与 `{}` 映射到重叠路径（{} 与 {}）",
                    left.variable,
                    right.variable,
                    display_path(&left.path),
                    display_path(&right.path)
                );
                return Err(env_error(left.variable, &reason));
            }
        }
    }
    Ok(())
}

fn is_prefix(left: &[String], right: &[String]) -> bool {
    left.len() <= right.len() && left.iter().zip(right).all(|(a, b)| a == b)
}

fn display_path(path: &[String]) -> String {
    let mut joined = String::new();
    for segment in path {
        if !joined.is_empty() {
            joined.push('.');
        }
        joined.push_str(segment);
    }
    joined
}

/// 将一条映射插入环境层。
fn insert_path(root: &mut Value, path: &[String], value: Value) -> Result<(), String> {
    let Some((head, tail)) = path.split_first() else {
        return Err("环境变量映射路径为空".to_owned());
    };
    let map = root
        .as_object_mut()
        .ok_or_else(|| "环境变量层根节点必须是对象".to_owned())?;

    if tail.is_empty() {
        map.insert(head.clone(), value);
        return Ok(());
    }

    let child = map
        .entry(head.clone())
        .or_insert_with(|| Value::Object(Map::new()));
    if !child.is_object() {
        return Err(format!("路径 `{head}` 与已有非对象值冲突"));
    }
    insert_path(child, tail, value)
}

fn env_error(variable: &str, reason: &str) -> ConfigError {
    ConfigError::EnvMapping {
        variable: variable.to_owned(),
        reason: reason.to_owned(),
    }
}
