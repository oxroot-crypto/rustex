//! 支持的配置文件格式及其扩展名识别。

use std::{fmt, path::Path};

/// 配置文件格式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConfigFormat {
    /// JSON 格式。
    Json,
    /// TOML 格式。
    Toml,
}

impl ConfigFormat {
    /// 根据文件扩展名推断格式；扩展名匹配为 ASCII 大小写不敏感。
    ///
    /// # Arguments
    /// * `path` - 待识别的文件路径。
    ///
    /// # Returns
    /// 扩展名为 `.json` 时返回 [`ConfigFormat::Json`]，为 `.toml` 时返回
    /// [`ConfigFormat::Toml`]；其他扩展名或没有扩展名时返回 `None`。
    ///
    /// # Examples
    /// ```
    /// use rustex_core::config::ConfigFormat;
    ///
    /// assert_eq!(ConfigFormat::from_path("config.JSON"), Some(ConfigFormat::Json));
    /// assert_eq!(ConfigFormat::from_path("config.yaml"), None);
    /// ```
    pub fn from_path(path: impl AsRef<Path>) -> Option<Self> {
        let extension = path.as_ref().extension()?.to_str()?;
        if extension.eq_ignore_ascii_case("json") {
            Some(Self::Json)
        } else if extension.eq_ignore_ascii_case("toml") {
            Some(Self::Toml)
        } else {
            None
        }
    }

    /// 返回格式的展示名称。
    ///
    /// # Returns
    /// 稳定的全大写名称：`"JSON"` 或 `"TOML"`。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Json => "JSON",
            Self::Toml => "TOML",
        }
    }
}

impl fmt::Display for ConfigFormat {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_supported_extensions_case_insensitively() {
        assert_eq!(ConfigFormat::from_path("a.json"), Some(ConfigFormat::Json));
        assert_eq!(ConfigFormat::from_path("a.JSON"), Some(ConfigFormat::Json));
        assert_eq!(ConfigFormat::from_path("a.toml"), Some(ConfigFormat::Toml));
        assert_eq!(ConfigFormat::from_path("a.Toml"), Some(ConfigFormat::Toml));
    }

    #[test]
    fn rejects_unknown_or_missing_extensions() {
        assert_eq!(ConfigFormat::from_path("a.yaml"), None);
        assert_eq!(ConfigFormat::from_path("config"), None);
        assert_eq!(ConfigFormat::from_path(""), None);
    }

    #[test]
    fn display_uses_uppercase_names() {
        assert_eq!(ConfigFormat::Json.to_string(), "JSON");
        assert_eq!(ConfigFormat::Toml.to_string(), "TOML");
    }
}
