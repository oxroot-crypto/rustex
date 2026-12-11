//! crate 版本元数据。

/// 核心库的 crate 版本（来自 `Cargo.toml`）。
///
/// # Returns
/// 与 `CARGO_PKG_VERSION` 一致的编译期版本字符串。
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::VERSION;

    #[test]
    fn version_matches_package_manifest() {
        assert_eq!(VERSION, env!("CARGO_PKG_VERSION"));
    }
}
