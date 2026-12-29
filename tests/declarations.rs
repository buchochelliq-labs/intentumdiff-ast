//! The declaration model against trees recorded from the pinned parser components.
//! `tests/fixtures/declarations/README.md` says where each fixture comes from.

mod common;

use common::Tree;
use intentumdiff_ast::declarations::{
    declarations, known_fields, CoreKind, Declaration, DeclarationError, DeclarationKind,
    Declarations, Field, Position, TypeRef, Visibility,
};
use intentumdiff_ast::normalize;
use std::fmt::Write;

const SAMPLES: &[(&str, &str, &str)] = &[
    ("python", "sample", "py"),
    ("java", "Sample", "java"),
    ("typescript", "sample", "ts"),
    ("rust", "sample", "rs"),
];

/// Every fixture with a checked listing.
const LISTED: &[(&str, &str)] = &[
    ("python", "sample.py"),
    ("java", "Sample.java"),
    ("java", "Names.java"),
    ("typescript", "sample.ts"),
    ("typescript", "exports.ts"),
    ("rust", "sample.rs"),
];

fn read(name: &str) -> String {
    common::read(&format!("declarations/{name}"))
}

fn tree(name: &str) -> Tree {
    common::tree(&format!("declarations/{name}"))
}

fn list(language: &str, tree_name: &str, source: &str) -> Declarations {
    declarations(&tree(tree_name), &read(source), language).unwrap()
}

fn sample(language: &str) -> Declarations {
    let (_, stem, extension) = SAMPLES.iter().find(|s| s.0 == language).unwrap();
    let source = format!("{stem}.{extension}");
    list(language, &format!("{source}.json"), &source)
}

/// Every declaration, with parameters and bound functions.
fn all(found: &Declarations) -> Vec<&Declaration> {
    let mut out = Vec::new();
    let mut stack: Vec<&Declaration> = found.items.iter().rev().collect();
    while let Some(d) = stack.pop() {
        out.push(d);
        stack.extend(d.function.as_deref());
        stack.extend(d.parameters.iter().rev());
    }
    out
}

fn render(d: &Declaration, indent: &str, out: &mut String) {
    use erased::Json;
    write!(out, "{indent}{}", d.kind.json()).unwrap();
    write!(out, " {}", d.name.as_deref().unwrap_or("-")).unwrap();
    if let Some(owner) = &d.owner {
        write!(out, " in {owner}").unwrap();
    }
    if d.knows(Field::Visibility) {
        write!(out, " [{}]", d.visibility.json()).unwrap();
    }
    for modifier in &d.modifiers {
        write!(out, " +{}", modifier.json()).unwrap();
    }
    for a in &d.annotations {
        match &a.arguments {
            Some(arguments) => write!(out, " @{}({arguments})", a.name).unwrap(),
            None => write!(out, " @{}", a.name).unwrap(),
        }
    }
    let types = |list: &[intentumdiff_ast::declarations::TypeRef]| {
        list.iter()
            .map(|t| t.text.as_str())
            .collect::<Vec<_>>()
            .join("; ")
    };
    if !d.type_parameters.is_empty() {
        write!(out, " <{}>", types(&d.type_parameters)).unwrap();
    }
    if let Some(ty) = &d.ty {
        write!(out, " : {}", ty.text).unwrap();
    }
    if !d.supertypes.is_empty() {
        write!(out, " extends {}", types(&d.supertypes)).unwrap();
    }
    if let Some(implements) = &d.implements {
        write!(out, " for {}", implements.text).unwrap();
    }
    if !d.throws.is_empty() {
        write!(out, " throws {}", types(&d.throws)).unwrap();
    }
    if d.body.is_some() {
        out.push_str(" {}");
    }
    out.push('\n');
    let deeper = format!("{indent}    ");
    for p in &d.parameters {
        render(p, &deeper, out);
    }
    if let Some(f) = &d.function {
        render(f, &format!("{indent}  = "), out);
    }
}

mod erased {
    /// The serialised name of an enum value, which is what consumers see.
    pub trait Json {
        fn json(&self) -> String;
    }
    impl<T: serde::Serialize> Json for T {
        fn json(&self) -> String {
            serde_json::to_string(self)
                .unwrap()
                .trim_matches('"')
                .to_owned()
        }
    }
}

#[test]
fn every_declaration_is_listed_with_its_owner_and_signature() {
    for (language, source) in LISTED {
        let mut listing = String::new();
        for d in &list(language, &format!("{source}.json"), source).items {
            render(d, "", &mut listing);
        }
        let expected = read(&format!("{source}.expected"));
        assert_eq!(listing, expected, "{source}:\n{listing}");
    }
}

#[test]
fn reformatting_gives_the_same_declarations() {
    for (language, stem, extension) in SAMPLES {
        let source = format!("{stem}_reformatted.{extension}");
        let before = sample(language);
        let after = list(language, &format!("{source}.json"), &source);
        assert_ne!(before, after, "{language}: the formatter moved nothing");
        assert_eq!(
            before.without_positions(),
            after.without_positions(),
            "{language}"
        );
    }
}

/// The Java component drops `int[]` as a whole, so its structure is not known from a pruned
/// tree. Its text is, and that is all this lets through: a type that is unknown in the pruned
/// tree is made unknown in the full one.
fn forget_dropped_structure(pruned: &mut Declarations, full: &mut Declarations) {
    fn types(found: &mut Declarations) -> Vec<&mut TypeRef> {
        fn collect<'d>(d: &'d mut Declaration, out: &mut Vec<&'d mut TypeRef>) {
            out.extend(
                d.ty.iter_mut()
                    .chain(&mut d.supertypes)
                    .chain(&mut d.throws),
            );
            d.parameters.iter_mut().for_each(|p| collect(p, out));
            if let Some(f) = &mut d.function {
                collect(f, out);
            }
        }
        let mut out = Vec::new();
        found.items.iter_mut().for_each(|d| collect(d, &mut out));
        out
    }
    fn align(pruned: &TypeRef, full: &mut TypeRef) {
        if pruned.core.kind == CoreKind::Unknown && pruned.text.ends_with("[]") {
            full.operators.clone_from(&pruned.operators);
            full.core = pruned.core.clone();
        }
        for (p, f) in pruned.core.arguments.iter().zip(&mut full.core.arguments) {
            align(p, f);
        }
    }
    for (p, f) in types(pruned).into_iter().zip(types(full)) {
        align(p, f);
    }
}

#[test]
fn a_pruned_tree_loses_nothing() {
    // The components drop keywords and many leaves. `*.full.json` is the whole tree of the
    // same grammar for the same source, anonymous nodes included.
    for (language, source) in LISTED {
        let mut pruned = list(language, &format!("{source}.json"), source);
        let mut full = list(language, &format!("{source}.full.json"), source);
        forget_dropped_structure(&mut pruned, &mut full);
        assert_eq!(pruned, full, "{source}");
    }
}

fn selected(source: &str, p: Position) -> &str {
    let offset = |line: u32, col: u32| {
        let start: usize = source
            .split_inclusive('\n')
            .take(line as usize)
            .map(str::len)
            .sum();
        start + col as usize
    };
    // Slicing panics inside a character, so a column counted in anything but bytes fails here.
    &source[offset(p.start_line, p.start_col)..offset(p.end_line, p.end_col)]
}

#[test]
fn every_position_selects_its_own_text() {
    for (language, stem, extension) in SAMPLES {
        let source = read(&format!("{stem}.{extension}"));
        let found = sample(language);
        let mut after_non_ascii = 0;
        for d in all(&found).into_iter().skip(1) {
            let text = selected(&source, d.position);
            assert_eq!(text, text.trim(), "{language}: {:?}", d.name);
            if let (Some(name), Some(position)) = (&d.name, d.name_position) {
                let written = selected(&source, position);
                assert_eq!(written.trim_matches(['"', '\'']), name, "{language}");
                assert!(text.contains(written), "{language}: {text:?} names {name}");
                let line = source.lines().nth(position.start_line as usize).unwrap();
                after_non_ascii += usize::from(!line[..position.start_col as usize].is_ascii());
            }
            if let Some(body) = d.body {
                assert!(
                    text.contains(selected(&source, body)),
                    "{language}: {:?}",
                    d.name
                );
            }
            for t in
                d.ty.iter()
                    .chain(&d.supertypes)
                    .chain(&d.throws)
                    .chain(&d.type_parameters)
            {
                let compact = |s: &str| s.replace(char::is_whitespace, "").replace(';', ",");
                let written = compact(selected(&source, t.position));
                // `int a[]` writes the brackets after the name.
                let expected = compact(&t.text);
                assert!(
                    written == expected || expected == format!("{written}[]"),
                    "{language}: {written} is not {expected}"
                );
            }
        }
        assert!(
            after_non_ascii > 0,
            "{language}: no name after a non-ASCII character"
        );
    }
}

#[test]
fn windows_line_endings_change_nothing() {
    for (language, source) in LISTED {
        let tree = tree(&format!("{source}.json"));
        let unix = read(source);
        let windows = unix.replace('\n', "\r\n");
        assert_eq!(
            declarations(&tree, &unix, language),
            declarations(&tree, &windows, language),
            "{source}"
        );
    }
}

#[test]
fn a_comment_after_a_body_is_not_part_of_it() {
    let source = read("sample.py");
    let found = sample("python");
    let mangled = found
        .items
        .iter()
        .find(|d| d.name.as_deref() == Some("__mangled"))
        .unwrap();
    assert_eq!(
        selected(&source, mangled.position),
        "def __mangled(self): ..."
    );
}

#[test]
fn one_name_out_of_several_selects_its_own_part() {
    for (language, source, names) in [
        (
            "java",
            "Sample.java",
            ["LIMIT = 3", "OTHERS[] = {1}", "boolean plain;"],
        ),
        (
            "typescript",
            "sample.ts",
            ["short = x => x", "count: number = 1", "var old;"],
        ),
    ] {
        let text = read(source);
        let found = sample(language);
        let positions: Vec<_> = found
            .items
            .iter()
            .map(|d| selected(&text, d.position))
            .collect();
        for name in names {
            assert!(positions.contains(&name), "{language}: {name}");
        }
    }
}

#[test]
fn a_regular_expression_is_not_mistaken_for_a_comment() {
    let source = read("exports.ts");
    let found = list("typescript", "exports.ts.json", "exports.ts");
    let text = |name: &str| {
        let d = found.items.iter().find(|d| d.name.as_deref() == Some(name));
        selected(
            &source,
            d.unwrap_or_else(|| panic!("{name} is missing")).position,
        )
    };
    assert_eq!(text("comment"), r"comment = /^\/\/ ?/");
    // The same grammar ends this one after the comment.
    assert_eq!(text("Loose"), r#"type Loose = "a" | "b""#);
}

#[test]
fn the_top_level_of_a_script_has_no_known_access() {
    let handler = &list("typescript", "broken.ts.json", "broken.ts").items[1];
    assert!(!handler.knows(Field::Visibility), "{handler:?}");
}

#[test]
fn members_point_at_their_container() {
    for (language, ..) in SAMPLES {
        let found = sample(language);
        for (i, d) in found.items.iter().enumerate().skip(1) {
            let parent = d.parent.expect("only the file has no container");
            // Except in Rust, where an `impl` block may come before the type.
            assert!(
                parent < i || *language == "rust",
                "{language}: {:?}",
                d.name
            );
            let outer = &found.items[parent];
            if let (Some(owner), Some(name)) = (&d.owner, &outer.name) {
                assert!(
                    owner.ends_with(name.as_str()),
                    "{language}: {owner} / {name}"
                );
            }
        }
    }
}

#[test]
fn a_member_of_an_impl_block_belongs_to_the_type() {
    let found = sample("rust");
    let container = |name: &str| {
        let member = found
            .items
            .iter()
            .find(|d| d.name.as_deref() == Some(name))
            .unwrap();
        &found.items[member.parent.unwrap()]
    };
    // The block comes before the struct.
    assert_eq!(container("new").kind, DeclarationKind::Class);
    assert_eq!(container("new").name.as_deref(), Some("Größe"));
    // `impl Visitor for &T` names nothing that is declared here.
    assert_eq!(container("Out").kind, DeclarationKind::Module);
}

#[test]
fn known_never_goes_beyond_the_language_and_is_explicit_about_gaps() {
    for (language, ..) in SAMPLES {
        for d in all(&sample(language)) {
            let possible = known_fields(language, d.kind).unwrap();
            assert!(
                d.known.iter().all(|f| possible.contains(f)),
                "{language}: {d:?}"
            );
            assert_eq!(
                d.knows(Field::Visibility),
                d.visibility != Visibility::Unknown
            );
            // A value without the claim that it is known would be a guess.
            for (field, filled) in [
                (Field::Modifiers, !d.modifiers.is_empty()),
                (Field::Annotations, !d.annotations.is_empty()),
                (Field::TypeParameters, !d.type_parameters.is_empty()),
                (Field::Parameters, !d.parameters.is_empty()),
                (Field::Type, d.ty.is_some()),
                (Field::Supertypes, !d.supertypes.is_empty()),
                (Field::Throws, !d.throws.is_empty()),
                (Field::Body, d.body.is_some()),
                (Field::Function, d.function.is_some()),
            ] {
                assert!(!filled || d.knows(field), "{language}: {field:?} of {d:?}");
            }
        }
    }
    // Python cannot declare what it raises; Java must.
    let method = DeclarationKind::Method;
    assert!(!known_fields("python", method)
        .unwrap()
        .contains(&Field::Throws));
    assert!(known_fields("java", method)
        .unwrap()
        .contains(&Field::Throws));
    // A compact constructor does not write its parameters.
    let java = sample("java");
    let compact = java
        .items
        .iter()
        .find(|d| d.kind == DeclarationKind::Constructor && d.name.as_deref() == Some("Point"));
    assert!(!compact.unwrap().knows(Field::Parameters));
}

#[test]
fn the_shared_tree_still_holds_no_names() {
    for (language, stem, extension) in SAMPLES {
        let source = format!("{stem}.{extension}");
        let uast = normalize(&tree(&format!("{source}.json")), language);
        let shared = serde_json::to_string(&uast).unwrap();
        for name in all(&sample(language))
            .iter()
            .filter_map(|d| d.name.as_deref())
        {
            // Short names are also parts of ordinary words.
            if name.len() > 3 && name.contains(|c: char| c.is_uppercase() || !c.is_ascii()) {
                assert!(
                    !shared.contains(name),
                    "{language}: the UAST contains {name}"
                );
            }
        }
    }
}

#[test]
fn what_the_parser_could_not_read_is_reported() {
    let found = list("typescript", "broken.ts.json", "broken.ts");
    assert!(!found.syntax_errors.is_empty());
    let knows = |name: &str| {
        let method = found.items.iter().find(|d| d.name.as_deref() == Some(name));
        method.unwrap().knows(Field::Annotations)
    };
    assert!(!knows("run") && !knows("stop"), "{found:?}");
    assert!(knows("start"));
    assert!(sample("typescript").syntax_errors.is_empty());
}

#[test]
fn a_type_written_on_a_pattern_is_not_the_type_of_a_name_in_it() {
    let found = list("typescript", "exports.ts.json", "exports.ts");
    let knows = |name: &str| {
        let d = found.items.iter().find(|d| d.name.as_deref() == Some(name));
        d.unwrap().knows(Field::Type)
    };
    assert!(
        !knows("c"),
        "`{{ c, d }}: Options` says nothing about `c` alone"
    );
    assert!(knows("a"), "`{{ a, b }}` has no type written at all");
}

#[test]
fn a_language_without_a_mapping_is_an_error_and_not_an_empty_list() {
    let tree = tree("sample.py.json");
    assert_eq!(
        declarations(&tree, &read("sample.py"), "cobol"),
        Err(DeclarationError::UnsupportedLanguage("cobol".into()))
    );
    assert_eq!(known_fields("cobol", DeclarationKind::Class), None);
}

#[test]
fn a_tree_of_other_text_is_an_error() {
    let result = declarations(&tree("sample.py.json"), "x = 1\n", "python");
    assert!(
        matches!(result, Err(DeclarationError::PositionOutsideSource(_))),
        "{result:?}"
    );

    // Inside the file, but past the end of its line.
    let source = "a = 1\nb = 2\n";
    let mut tree = tree("sample.py.json");
    tree.children.clear();
    tree.position = Position {
        start_line: 0,
        start_col: 7,
        end_line: 1,
        end_col: 5,
    };
    let result = declarations(&tree, source, "python");
    assert!(
        matches!(result, Err(DeclarationError::PositionOutsideSource(_))),
        "{result:?}"
    );
}
