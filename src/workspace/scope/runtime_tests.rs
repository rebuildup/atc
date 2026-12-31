use std::fs;

use super::*;

#[test]
fn runtime_suffix_is_an_explicit_persisted_request() {
    use crate::workspace::runtime::Runtime;
    let (_dir, root) = root_with(&[("abc350", &[("a", "abc350_a")])]);
    let src = root.root.join("abc350/src");
    fs::create_dir_all(&src).expect("mkdir src");
    fs::write(src.join("a.rs"), "fn main() {}\n").expect("a.rs");
    fs::write(src.join("a.py"), "print(1)\n").expect("a.py");
    let scope = resolve_scope(&root, &root.root).expect("scope");

    let selected = select_problems(&scope, Some("abc350/abc350_a@python")).expect("select");
    assert_eq!(selected[0].request.explicit, Some(Runtime::Python));
    // Selection alone never writes state: only a mutating command's
    // `persist_selection` records the choice (design doc §0.1
    // rule 1), so bulk and read-only paths cannot rewrite it.
    assert_eq!(
        crate::workspace::variant::selections::get(&root, "abc350/abc350_a"),
        None
    );
    persist_selection(&root, &selected[0]).expect("persist");
    assert_eq!(
        crate::workspace::variant::selections::get(&root, "abc350/abc350_a"),
        Some(Runtime::Python)
    );
    // And it resolves the ambiguous mixed-source problem.
    assert_eq!(
        selected[0]
            .request
            .resolve(&root, &selected[0].problem)
            .expect("resolve"),
        Runtime::Python
    );
}

#[test]
fn bulk_runtime_suffix_never_persists() {
    use crate::workspace::runtime::Runtime;
    let (_dir, root) = root_with(&[("abc350", &[("a", "abc350_a"), ("b", "abc350_b")])]);
    let src = root.root.join("abc350/src");
    fs::create_dir_all(&src).expect("mkdir src");
    for label in ["a", "b"] {
        fs::write(src.join(format!("{label}.rs")), "fn main() {}\n").expect("rs");
        fs::write(src.join(format!("{label}.py")), "print(1)\n").expect("py");
    }
    let scope = resolve_scope(&root, &root.root).expect("scope");

    // A contest-wide `@<runtime>` selector resolves every problem
    // but must not bulk-rewrite saved selections (design doc §0.3).
    let selected = select_problems(&scope, Some("abc350@rust")).expect("select");
    assert_eq!(selected.len(), 2);
    assert!(
        selected
            .iter()
            .all(|item| item.request.explicit == Some(Runtime::Rust))
    );
    for key in ["abc350/abc350_a", "abc350/abc350_b"] {
        assert_eq!(crate::workspace::variant::selections::get(&root, key), None);
    }
}

#[test]
fn restrict_runtime_pins_or_conflicts() {
    use crate::workspace::runtime::Runtime;
    let (_dir, root) = root_with(&[("abc350", &[("a", "abc350_a")])]);
    let scope = resolve_scope(&root, &root.root).expect("scope");
    let mut selected = select_problems(&scope, Some("abc350/abc350_a@rust")).expect("select");
    // Same runtime: no conflict, request unchanged.
    restrict_runtime(&mut selected, Runtime::Rust).expect("same");
    assert_eq!(selected[0].request.explicit, Some(Runtime::Rust));
    // A different `--runtime` conflicts with the selector's choice.
    let err = restrict_runtime(&mut selected, Runtime::Pypy).expect_err("conflict");
    assert!(err.to_string().contains("conflicts"), "{err}");
    // Without an explicit selector the flag simply pins the variant.
    let mut bare = select_problems(&scope, None).expect("bare");
    restrict_runtime(&mut bare, Runtime::Python).expect("pin");
    assert_eq!(bare[0].request.explicit, Some(Runtime::Python));
}
