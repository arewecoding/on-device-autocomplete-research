//! Tables of the commands, symbols, macros and environments that a pinned
//! KaTeX version accepts.
//!
//! The tables are generated from KaTeX's own source (milestone M1 of
//! `docs/rust-engine-plan.md`). Until then this crate only records which KaTeX
//! version the Rust engine targets.

/// The KaTeX version the catalog is generated from. Every grammar decision in
/// the engine is checked against this version.
pub const KATEX_VERSION: &str = "0.17.0";

#[cfg(test)]
mod tests {
    use super::KATEX_VERSION;
    use std::path::Path;

    /// The Rust catalog and the TypeScript profile must target the same KaTeX.
    #[test]
    fn katex_version_matches_the_generated_catalog() {
        let catalog_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../packages/katex-language-profile/data/katex-catalog.json");
        let catalog = std::fs::read_to_string(&catalog_path)
            .unwrap_or_else(|error| panic!("read {}: {error}", catalog_path.display()));
        let expected = format!("\"katexVersion\": \"{KATEX_VERSION}\"");
        assert!(
            catalog.contains(&expected),
            "katex-catalog.json does not target KaTeX {KATEX_VERSION}"
        );
    }
}
