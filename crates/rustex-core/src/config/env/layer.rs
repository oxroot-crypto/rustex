//! 环境变量层的冲突检测与路径插入。

use serde_json::{Map, Value};

use crate::config::ConfigError;
use crate::config::error::{EnvErrorCode, EnvErrorKind};

/// 单条环境变量映射结果。
pub(super) struct Mapping<'a> {
    /// 环境变量名。
    pub(super) variable: &'a str,
    /// schema 中的实际属性路径。
    pub(super) path: Vec<String>,
    /// 转换后的 JSON 值。
    pub(super) value: Value,
}

/// 拒绝同一层内映射到重叠路径的环境变量。
pub(super) fn reject_conflicts(mappings: &[Mapping<'_>]) -> Result<(), ConfigError> {
    // 环境变量数量受操作系统限制，通常只有几十个；O(n²) 检测换取稳定的重叠路径报告。
    for (index, left) in mappings.iter().enumerate() {
        for right in &mappings[index + 1..] {
            if is_prefix(&left.path, &right.path) || is_prefix(&right.path, &left.path) {
                let code = EnvErrorCode::new(EnvErrorKind::PathConflict {
                    left_variable: left.variable.to_owned(),
                    right_variable: right.variable.to_owned(),
                    left_path: display_path(&left.path),
                    right_path: display_path(&right.path),
                });
                return Err(super::env_error(left.variable, code));
            }
        }
    }
    Ok(())
}

fn is_prefix(left: &[String], right: &[String]) -> bool {
    left.len() <= right.len() && left.iter().zip(right).all(|(a, b)| a == b)
}

fn display_path(path: &[String]) -> String {
    let capacity =
        path.iter().map(|segment| segment.len()).sum::<usize>() + path.len().saturating_sub(1);
    let mut joined = String::with_capacity(capacity);
    for segment in path {
        if !joined.is_empty() {
            joined.push('.');
        }
        joined.push_str(segment);
    }
    joined
}

/// 将一条映射插入环境层。
///
/// 冲突检测已保证路径两两不重叠，因此这里迭代下钻；仍对“父节点不是对象”做
/// 防御性检查，避免未来调用方绕过 [`reject_conflicts`] 时产生隐式覆盖。
pub(super) fn insert_path(
    root: &mut Value,
    path: &[String],
    value: Value,
) -> Result<(), EnvErrorCode> {
    let Some((leaf, parents)) = path.split_last() else {
        return Err(EnvErrorCode::new(EnvErrorKind::EmptyPath));
    };

    let mut current = root;
    for segment in parents {
        let map = current.as_object_mut().ok_or_else(|| {
            EnvErrorCode::new(EnvErrorKind::ParentNotObject {
                segment: segment.clone(),
            })
        })?;
        let child = map
            .entry(segment.clone())
            .or_insert_with(|| Value::Object(Map::new()));
        if !child.is_object() {
            return Err(EnvErrorCode::new(EnvErrorKind::NonObjectConflict {
                segment: segment.clone(),
            }));
        }
        current = child;
    }

    let map = current
        .as_object_mut()
        .ok_or_else(|| EnvErrorCode::new(EnvErrorKind::RootNotObject))?;
    map.insert(leaf.clone(), value);
    Ok(())
}

#[cfg(test)]
mod tests {
    // 测试代码允许 unwrap/expect/panic：失败时应直接暴露断言位置与上下文。
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::display_path;

    #[test]
    fn display_path_joins_segments_without_leading_or_trailing_separator() {
        let empty: [String; 0] = [];
        assert_eq!(display_path(&empty), "");
        assert_eq!(display_path(&["server".to_owned()]), "server");
        assert_eq!(
            display_path(&["server".to_owned(), "port".to_owned()]),
            "server.port"
        );
        assert_eq!(
            display_path(&["a".to_owned(), "b".to_owned(), "c".to_owned()]),
            "a.b.c"
        );
    }
}
