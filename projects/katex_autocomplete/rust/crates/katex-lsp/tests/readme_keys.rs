//! The settings table of the crate's README lists the keys the parser knows,
//! each once (design section 11).

/// The first cell of each table row under `## Settings`, without its backticks.
fn documented(readme: &str) -> Vec<&str> {
    readme
        .lines()
        .skip_while(|line| *line != "## Settings")
        .skip(1)
        .take_while(|line| !line.starts_with("## "))
        .filter_map(|line| line.strip_prefix("| `")?.split_once('`'))
        .map(|(key, _)| key)
        .collect()
}

#[test]
fn the_readme_lists_exactly_the_known_keys() {
    let mut listed = documented(include_str!("../README.md"));
    let mut known = katex_complete_lsp::KNOWN_KEYS.to_vec();
    listed.sort_unstable();
    known.sort_unstable();
    assert_eq!(listed, known);
}
