//! 环境变量层：按 schema 解析键路径并转换值。
//!
//! 键路径使用 `__` 分割；属性匹配先精确比较，再忽略 ASCII 大小写与 `_`/`-`
//! 归一化比较。仅含一个非 `null` 分支的 `anyOf`/`oneOf`（典型为 `Option<Struct>`
//! 可空包装）会被展开后继续按路径解析。schema 声明了 `properties` 且未显式允许
//! `additionalProperties` 时，未知键会被拒绝，避免拼写错误被静默忽略。
//! 路径段数上限为 64，超限返回结构化错误码，避免超深路径耗尽调用栈。

mod coerce;
mod layer;

#[cfg(test)]
#[path = "tests/env_tests.rs"]
mod tests;

use serde_json::{Map, Value};

use crate::config::ConfigError;
use crate::config::error::{EnvErrorCode, EnvErrorKind};

use self::layer::{Mapping, insert_path, reject_conflicts};

/// 同文档 `$ref` 的最大解析层数，防御循环引用。
///
/// 取 32 层：正常 schema 的引用链远小于该值，超过即视为循环或病态结构；
/// 该上限同时被 `coerce` 的可空组合展开复用。
pub(super) const MAX_REF_DEPTH: usize = 32;
/// 环境变量路径的最大段数。
///
/// 超深路径会在递归合并与 schema 校验阶段耗尽调用栈；64 段已远超正常配置需求。
/// 该限制在构造环境层时立即生效，保证失败以 [`ConfigError::EnvMapping`] 返回。
const MAX_PATH_SEGMENTS: usize = 64;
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
            return Err(env_error(variable, EnvErrorKind::EmptyKey.into()));
        }

        let segments = remainder.split("__").collect::<Vec<_>>();
        validate_segments(variable, &segments)?;

        let (path, leaf_schema) = resolve_path(schema_document, variable, &segments)?;
        let value = coerce::coerce(schema_document, leaf_schema, raw_value)
            .map_err(|code| env_error(variable, code))?;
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
            .map_err(|code| env_error(mapping.variable, code))?;
    }
    Ok(layer)
}

/// 校验路径段：不得为空，且段数不得超过上限。
fn validate_segments(variable: &str, segments: &[&str]) -> Result<(), ConfigError> {
    if segments.iter().any(|segment| segment.is_empty()) {
        return Err(env_error(variable, EnvErrorKind::EmptySegment.into()));
    }
    if segments.len() > MAX_PATH_SEGMENTS {
        return Err(env_error(
            variable,
            EnvErrorKind::PathTooDeep {
                segments: segments.len(),
                max: MAX_PATH_SEGMENTS,
            }
            .into(),
        ));
    }
    Ok(())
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
            child_schema(root, current, segment).map_err(|code| env_error(variable, code))?;
        path.push(property);
        current = child;
    }

    let leaf = match current {
        Some(schema) => Some(resolve_ref(root, schema).map_err(|code| env_error(variable, code))?),
        None => None,
    };
    Ok((path, leaf))
}

/// 解析某个路径段对应的 schema 属性。
fn child_schema<'a>(
    root: &'a Value,
    schema: Option<&'a Value>,
    segment: &str,
) -> Result<(String, Option<&'a Value>), EnvErrorCode> {
    let Some(schema) = schema else {
        return Ok((segment.to_owned(), None));
    };
    let schema = resolve_object_schema(root, schema)?;

    if let Some(properties_value) = schema.get("properties") {
        let properties = properties_value
            .as_object()
            .ok_or_else(|| EnvErrorCode::new(EnvErrorKind::PropertiesNotObject))?;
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
        Additional::Forbidden => Err(EnvErrorCode::new(
            EnvErrorKind::UnknownKeyAdditionalPropertiesFalse {
                key: segment.to_owned(),
            },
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
fn resolve_object_schema<'a>(
    root: &'a Value,
    schema: &'a Value,
) -> Result<&'a Value, EnvErrorCode> {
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
            [] => return Err(EnvErrorCode::new(EnvErrorKind::CompositionNoBranch)),
            _ => {
                return Err(EnvErrorCode::new(EnvErrorKind::CompositionMultipleBranches));
            }
        }
    }
    Err(EnvErrorCode::new(EnvErrorKind::NullableDepthExceeded {
        max: MAX_REF_DEPTH,
    }))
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
///
/// 每个路径段会线性扫描 `properties`，最坏为 O(路径段数 × 属性数)；配置加载
/// 不是热路径，属性数量通常远小于性能敏感阈值，因此不做额外索引。
fn match_property<'a>(
    properties: &'a Map<String, Value>,
    segment: &str,
) -> Result<Option<(String, &'a Value)>, EnvErrorCode> {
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
        let candidates = properties
            .keys()
            .filter(|name| normalize(name) == target)
            .cloned()
            .collect::<Vec<_>>();
        return Err(EnvErrorCode::new(EnvErrorKind::AmbiguousKey {
            key: segment.to_owned(),
            candidates,
        }));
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
    has_properties: bool,
) -> Result<Additional<'a>, EnvErrorCode> {
    match schema.get("additionalProperties") {
        Some(Value::Bool(true)) => Ok(Additional::Any),
        Some(Value::Bool(false)) => Ok(Additional::Forbidden),
        Some(value @ Value::Object(_)) => Ok(Additional::Schema(value)),
        Some(_) => Err(EnvErrorCode::new(EnvErrorKind::AdditionalPropertiesInvalid)),
        None => {
            if has_properties {
                // JSON Schema 默认允许额外属性；环境变量层故意更严格，以拦截拼写错误。
                Ok(Additional::Forbidden)
            } else {
                Ok(Additional::Any)
            }
        }
    }
}

fn ensure_object_schema(schema: &Value) -> Result<(), EnvErrorCode> {
    let types = type_names(schema)?;
    if types.is_empty() || types.contains(&"object") {
        if has_composition(schema) {
            return Err(EnvErrorCode::new(EnvErrorKind::CompositionUnsupported));
        }
        return Ok(());
    }
    Err(EnvErrorCode::new(EnvErrorKind::NotObject {
        types: types.join("`/`"),
    }))
}

fn has_composition(schema: &Value) -> bool {
    schema.get("allOf").is_some() || schema.get("anyOf").is_some() || schema.get("oneOf").is_some()
}

fn unknown_key_error(properties: &Map<String, Value>, segment: &str) -> EnvErrorCode {
    EnvErrorCode::new(EnvErrorKind::UnknownKey {
        key: segment.to_owned(),
        known: properties.keys().cloned().collect(),
    })
}

fn normalize(name: &str) -> String {
    name.chars()
        .filter(|character| *character != '_' && *character != '-')
        .map(|character| character.to_ascii_lowercase())
        .collect()
}

/// 同文档本地 `$ref` 解析。
pub(super) fn resolve_ref<'a>(
    root: &'a Value,
    schema: &'a Value,
) -> Result<&'a Value, EnvErrorCode> {
    let mut current = schema;
    for _ in 0..=MAX_REF_DEPTH {
        let Some(reference) = current.get("$ref").and_then(Value::as_str) else {
            return Ok(current);
        };
        let pointer = reference.strip_prefix('#').ok_or_else(|| {
            EnvErrorCode::new(EnvErrorKind::RefNotLocal {
                reference: reference.to_owned(),
            })
        })?;
        current = root.pointer(pointer).ok_or_else(|| {
            EnvErrorCode::new(EnvErrorKind::RefUnresolved {
                reference: reference.to_owned(),
            })
        })?;
    }
    Err(EnvErrorCode::new(EnvErrorKind::RefDepthExceeded {
        max: MAX_REF_DEPTH,
    }))
}

/// 读取 schema 的 `type` 声明；未声明时返回空列表。
pub(super) fn type_names(schema: &Value) -> Result<Vec<&str>, EnvErrorCode> {
    match schema.get("type") {
        None => Ok(Vec::new()),
        Some(Value::String(name)) => Ok(vec![name.as_str()]),
        Some(Value::Array(names)) => names
            .iter()
            .map(|value| {
                value
                    .as_str()
                    .ok_or_else(|| EnvErrorCode::new(EnvErrorKind::TypeArrayNotString))
            })
            .collect(),
        Some(_) => Err(EnvErrorCode::new(EnvErrorKind::TypeInvalid)),
    }
}

fn env_error(variable: &str, code: EnvErrorCode) -> ConfigError {
    ConfigError::EnvMapping {
        variable: variable.to_owned(),
        code,
    }
}
