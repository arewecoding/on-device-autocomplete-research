//! The popularity and environment order lists (design sections 6.2 and 9).

use std::sync::LazyLock;

/// Command names, without the `\`, most popular first.
#[rustfmt::skip]
pub(super) const POPULAR: &[&str] = &[
    "frac", "sqrt", "left", "sum", "int", "text", "alpha", "beta", "mathbf",
    "mathbb", "mathcal", "mathrm", "partial", "cdot", "times", "in", "infty",
    "lim", "leq", "geq", "neq", "to", "sin", "cos", "log", "ln", "exp",
    "gamma", "delta", "theta", "lambda", "mu", "pi", "sigma", "epsilon", "phi",
    "nabla", "pm", "exists", "forall", "prod", "right", "cdots", "ldots",
    "quad", "langle", "rangle", "varepsilon", "vec", "hat", "overline",
    "binom", "mid", "min", "max", "rightarrow", "Rightarrow", "approx",
    "equiv", "subset", "cup", "cap", "operatorname", "middle", "hline",
    "vdots", "ddots", "omega", "tau", "rho", "varphi", "bar", "dot", "circ",
];

/// Environment names, in the order they are offered. Those of the core tier,
/// in this order, are also the order of the `\beg` templates.
#[rustfmt::skip]
pub(super) const ENV_ORDER: &[&str] = &[
    "aligned", "pmatrix", "cases", "bmatrix", "matrix", "align", "vmatrix",
    "gathered", "array", "equation",
];

/// The delimiters that are listed first. The rest follow in catalog order.
pub(super) const DELIMITER_ORDER: &[&str] = &[
    "(", "[", "\\{", "|", "\\langle", "\\lVert", "\\lfloor", "\\lceil", ".",
];

/// `(N - i) / N` for the name at index `i` of `list`, which has `N`, else 0.
// The lists are far shorter than `u16::MAX`.
fn weight(list: &[&str], name: &str) -> f32 {
    let length = |n: usize| f32::from(u16::try_from(n).unwrap_or(u16::MAX));
    list.iter()
        .position(|&entry| entry == name)
        .map_or(0.0, |i| length(list.len() - i) / length(list.len()))
}

/// The `pop` of a command or macro, whose `name` has its `\`.
pub(super) fn popularity(name: &str) -> f32 {
    name.strip_prefix('\\').map_or(0.0, |bare| {
        // Asked of every name of the catalog, so the list is searched sorted.
        let found = BY_NAME.binary_search_by_key(&bare, |&(name, _)| name);
        found.map_or(0.0, |index| BY_NAME[index].1)
    })
}

/// [`POPULAR`] with its weights, sorted by name.
static BY_NAME: LazyLock<Vec<(&str, f32)>> = LazyLock::new(|| {
    let mut list: Vec<_> = POPULAR
        .iter()
        .map(|&name| (name, weight(POPULAR, name)))
        .collect();
    list.sort_unstable_by_key(|&(name, _)| name);
    list
});

/// The `pop` of an environment.
pub(super) fn environment_popularity(name: &str) -> f32 {
    weight(ENV_ORDER, name)
}

#[cfg(test)]
mod tests {
    use super::{DELIMITER_ORDER, ENV_ORDER, POPULAR, environment_popularity, popularity};

    #[test]
    fn every_entry_exists_in_the_catalog_and_occurs_once() {
        for (i, name) in POPULAR.iter().enumerate() {
            let full = format!("\\{name}");
            assert!(katex_catalog::command(&full).is_some(), "{full}");
            assert!(!POPULAR[..i].contains(name), "{name}");
        }
        for name in ENV_ORDER {
            assert!(katex_catalog::environment(name).is_some(), "{name}");
        }
        for name in DELIMITER_ORDER {
            assert!(katex_catalog::is_delimiter(name), "{name}");
        }
    }

    #[test]
    fn weights_fall_from_one() {
        let n = f32::from(u16::try_from(POPULAR.len()).unwrap_or(0));
        assert!((popularity("\\frac") - 1.0).abs() < 1e-6);
        assert!((popularity("\\circ") - 1.0 / n).abs() < 1e-6);
        assert!(popularity("\\alef").abs() < 1e-6);
        assert!(popularity("frac").abs() < 1e-6);
        assert!((environment_popularity("aligned") - 1.0).abs() < 1e-6);
        assert!((environment_popularity("equation") - 0.1).abs() < 1e-6);
        assert!(environment_popularity("CD").abs() < 1e-6);
    }
}
