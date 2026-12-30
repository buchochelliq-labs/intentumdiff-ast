//! Types as structure, against trees recorded from the pinned parser components.
//!
//! `tests/fixtures/type_edits` holds two versions of one file per language. Row `i` of
//! `*.edits` says what was done to the type of field `f<i>` and to the parameter and the result
//! of function `g<i>`.

mod common;

use common::{read, tree};
use intentumdiff_ast::declarations::{
    declarations, Core, CoreKind, Declaration, DeclarationKind, Declarations, Operator, TypeChange,
    TypeRef,
};

const EDITED: &[(&str, &str)] = &[
    ("python", "py"),
    ("java", "java"),
    ("typescript", "ts"),
    ("rust", "rs"),
];

fn version(language: &str, extension: &str, which: &str) -> Declarations {
    let source = format!("type_edits/{which}.{extension}");
    declarations(&tree(&format!("{source}.json")), &read(&source), language).unwrap()
}

fn edits(extension: &str) -> Vec<(Option<String>, Option<String>, String)> {
    read(&format!("type_edits/{extension}.edits"))
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn named<'d>(found: &'d Declarations, name: &str) -> &'d Declaration {
    found
        .items
        .iter()
        .find(|d| d.name.as_deref() == Some(name))
        .unwrap_or_else(|| panic!("{name} is missing"))
}

/// The type of a field, a parameter and a result, for edit `i`.
fn places(found: &Declarations, i: usize) -> [(&'static str, Option<&TypeRef>); 3] {
    let function = named(found, &format!("g{i}"));
    [
        ("field", named(found, &format!("f{i}")).ty.as_ref()),
        ("parameter", function.parameters[0].ty.as_ref()),
        ("result", function.ty.as_ref()),
    ]
}

#[test]
fn each_type_edit_is_one_change_that_names_both_types() {
    for (language, extension) in EDITED {
        let (old, new) = (
            version(language, extension, "old"),
            version(language, extension, "new"),
        );
        let edits = edits(extension);
        assert!(edits.len() >= 20, "{language} has {} edits", edits.len());
        for (i, (before, after, expected)) in edits.iter().enumerate() {
            for ((place, a), (_, b)) in places(&old, i).into_iter().zip(places(&new, i)) {
                let what = format!("{language} {place}: {before:?} to {after:?}");
                assert_eq!(a.is_some(), before.is_some(), "{what}");
                assert_eq!(b.is_some(), after.is_some(), "{what}");
                let change = TypeChange::between(a, b);
                let found = match &change {
                    None => "same",
                    Some(c) if c.core && c.operators => "core + operators",
                    Some(c) if c.core => "core",
                    Some(_) => "operators",
                };
                assert_eq!(found, expected, "{what}: {a:?} {b:?}");
                if let Some(change) = change {
                    assert_eq!(change.old.as_ref(), a.map(|t| &t.text), "{what}");
                    assert_eq!(change.new.as_ref(), b.map(|t| &t.text), "{what}");
                    assert_ne!(change.old, change.new, "{what}");
                }
            }
        }
    }
}

#[test]
fn a_type_is_the_same_as_itself_and_a_change_has_no_direction() {
    for (language, extension) in EDITED {
        let (old, new) = (
            version(language, extension, "old"),
            version(language, extension, "new"),
        );
        for i in 0..edits(extension).len() {
            for ((_, a), (_, b)) in places(&old, i).into_iter().zip(places(&new, i)) {
                assert_eq!(TypeChange::between(a, a), None, "{language} {a:?}");
                assert_eq!(
                    TypeChange::between(a, b).is_some(),
                    TypeChange::between(b, a).is_some(),
                    "{language} {a:?} {b:?}"
                );
            }
        }
    }
}

/// Structure in one line: operators, then the core.
fn show(t: &TypeRef) -> String {
    let list = |types: &[TypeRef]| types.iter().map(show).collect::<Vec<_>>().join(", ");
    let Core {
        kind,
        name,
        arguments,
        result,
    } = &t.core;
    let name = name.as_deref().unwrap_or_default();
    let core = match kind {
        CoreKind::Named if arguments.is_empty() => name.to_owned(),
        CoreKind::Named => format!("{name}<{}>", list(arguments)),
        CoreKind::Tuple => format!("tuple({})", list(arguments)),
        CoreKind::Function => {
            let result = result.as_deref().map(show).unwrap_or_default();
            let name = if name.is_empty() { "fn" } else { name };
            format!("{name}({}) -> {result}", list(arguments))
        }
        CoreKind::Union => format!("union({})", list(arguments)),
        CoreKind::Intersection => format!("intersection({})", list(arguments)),
        CoreKind::Literal => format!("literal {name}"),
        _ => format!("unknown {}", t.text),
    };
    t.operators.iter().rev().fold(core, |inner, operator| {
        let operator = match operator {
            Operator::Nullable => "nullable",
            Operator::Reference => "reference",
            Operator::Pointer => "pointer",
            Operator::Mutable => "mutable",
            Operator::Const => "const",
            Operator::Lifetime(name) => name,
            Operator::Length(length) => length,
            Operator::Dynamic => "dynamic",
            Operator::Opaque => "opaque",
            Operator::Optional => "optional",
            Operator::Readonly => "readonly",
            Operator::Array => "array",
            Operator::Variadic => "variadic",
            other => panic!("name {other:?} here"),
        };
        format!("{operator} {inner}")
    })
}

#[test]
fn types_have_the_expected_structure() {
    for (language, extension) in EDITED {
        let expected = read(&format!("type_edits/{extension}.structure"));
        let found = version(language, extension, "old");
        let mut listing = String::new();
        for d in &found.items {
            if let (DeclarationKind::Field, Some(t)) = (d.kind, &d.ty) {
                listing += &format!("{} => {}\n", t.text, show(t));
            }
        }
        assert_eq!(listing, expected, "{language}:\n{listing}");
    }
}

#[test]
fn brackets_after_the_name_make_the_same_type() {
    // The full tree keeps `int` and `int[]`; the pinned component drops both.
    for (recorded, dropped) in [("arrays.java.json", true), ("arrays.java.full.json", false)] {
        let tree = tree(&format!("type_edits/{recorded}"));
        let found = declarations(&tree, &read("type_edits/arrays.java"), "java").unwrap();
        let ty = |name: &str| named(&found, name).ty.as_ref().unwrap();
        for (before, after) in [("a", "b"), ("c", "d"), ("e", "f")] {
            assert_eq!(
                TypeChange::between(Some(ty(before)), Some(ty(after))),
                None,
                "{recorded}: {before} and {after}"
            );
        }
        let expected = if dropped {
            ["unknown int[]", "unknown int[][]", "array String"]
        } else {
            ["array int", "array array int", "array String"]
        };
        assert_eq!([ty("a"), ty("c"), ty("e")].map(show), expected);
        assert!(!ty("a").is_same_type(ty("c")));
        // Nothing in the model can hold the annotation, so this is not simply `String[]`.
        assert_eq!(ty("g").core.kind, CoreKind::Unknown);
    }
}
