//! What `normalize` makes of trees the released parsers really emit.
//!
//! See `fixtures/README.md` for where the trees come from.

use intentumdiff_ast::{
    normalize, normalize_with, Category, Role, SourceTree, Span, TokenPolicy, UastNode,
};
use serde::Deserialize;

#[derive(Deserialize)]
struct Tree {
    t: String,
    #[serde(default)]
    s: String,
    #[serde(default)]
    r: u32,
    #[serde(default)]
    c: Vec<Tree>,
}

impl SourceTree for Tree {
    fn node_type(&self) -> &str {
        &self.t
    }
    fn span(&self) -> Span {
        Span {
            start_row: self.r,
            ..Span::default()
        }
    }
    fn children(&self) -> Vec<&Self> {
        self.c.iter().collect()
    }
    fn token(&self) -> Option<&str> {
        (!self.s.is_empty()).then_some(self.s.as_str())
    }
}

#[derive(Deserialize)]
struct Fixture {
    name: String,
    file: String,
    lang: String,
    source: String,
    tree: Tree,
}

fn fixtures() -> Vec<Fixture> {
    include_str!("fixtures/real_trees.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).expect("a fixture per line"))
        .collect()
}

fn uast(name: &str, file: &str) -> UastNode {
    let all = fixtures();
    let fixture = all
        .iter()
        .find(|f| f.name == name && f.file == file)
        .unwrap_or_else(|| panic!("no fixture {name}/{file}"));
    normalize(&fixture.tree, &fixture.lang)
}

fn walk(node: &UastNode) -> Vec<&UastNode> {
    std::iter::once(node).chain(node.descendants()).collect()
}

/// Categories with their nesting, and nothing else.
fn shape(node: &UastNode) -> String {
    let children: Vec<String> = node.children.iter().map(shape).collect();
    if children.is_empty() {
        format!("{:?}", node.category)
    } else {
        format!("{:?}({})", node.category, children.join(" "))
    }
}

/// The category of the first node with this native type.
fn category_of(root: &UastNode, native: &str) -> Category {
    walk(root)
        .into_iter()
        .find(|n| n.native_type == native)
        .unwrap_or_else(|| panic!("no {native} in {}", root.language))
        .category
}

// ── Early exits (issue 10) ──────────────────────────────────────────────────

#[test]
fn a_return_is_early_only_when_it_skips_something_in_its_own_function() {
    // One answer per `return`, in source order, judged by reading the source. Each file has
    // sibling functions, a nested function or lambda, a guard, a return inside a loop, and
    // branches that end the function. Several add a method in a local class.
    let expected: &[(&str, &[u8])] = &[
        ("p.py", &[0, 0, 0, 1, 1, 0, 0, 0]),
        ("p.js", &[0, 0, 0, 0, 1, 1, 0, 0, 0]),
        ("p.ts", &[0, 0, 0, 0, 1, 1, 0, 0, 0]),
        ("p.go", &[0, 0, 1, 1, 0, 0]),
        ("P.java", &[0, 0, 0, 1, 1, 0, 0, 0]),
        ("p.rs", &[0, 0, 0, 1, 1, 0, 0]),
        ("p.rb", &[0, 1, 0, 0, 0, 0]),
        ("p.c", &[0, 1, 1, 0, 0, 0, 0]),
        ("P.cs", &[0, 0, 0, 1, 1, 0, 0]),
        ("p.php", &[0, 0, 1, 1, 0, 0]),
        ("p.lua", &[0, 0, 1, 1, 0, 0]),
        // This parser lists the statements after the `if` beside the function, not in it.
        ("p.kt", &[1, 0]),
    ];
    let mut wrong = Vec::new();
    for (file, want) in expected {
        let root = uast("returns", file);
        let got: Vec<u8> = walk(&root)
            .into_iter()
            .filter(|n| n.category == Category::Return)
            .map(|n| u8::from(n.has_role(Role::EarlyExit)))
            .collect();
        if got != *want {
            wrong.push(format!("{file}: got {got:?}, want {want:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// ── Data, markup and documents (issue 5) ────────────────────────────────────

#[test]
fn the_same_document_in_json_and_yaml_has_one_shape() {
    let json = shape(&uast("document", "d.json"));
    assert_eq!(json, shape(&uast("document", "d.yaml")), "block style");
    assert_eq!(json, shape(&uast("document", "flow.yaml")), "flow style");
    // `hosts` is a sequence of mappings, not a sequence of sequences.
    assert!(
        json.contains("Sequence(Mapping(KeyValuePair(Literal Literal)) Mapping("),
        "{json}"
    );
}

#[test]
fn an_empty_yaml_entry_is_a_null_and_keeps_its_place() {
    // `[null, {"a": 1}]` and `-` followed by `- a: 1`. The entry has no value node, and
    // collapsing it moved the second entry into its place.
    let yaml = shape(&uast("nulls", "n.yaml"));
    assert_eq!(yaml, shape(&uast("nulls", "n.json")));
    assert_eq!(
        yaml,
        "File(Sequence(Literal Mapping(KeyValuePair(Literal Literal))))"
    );
}

#[test]
fn a_toml_table_is_a_mapping_as_an_ini_section_is() {
    let toml = uast("document", "d.toml");
    assert_eq!(category_of(&toml, "table"), Category::Mapping);
    // One `[[hosts]]` is one entry of the array, and an entry is a table.
    assert_eq!(category_of(&toml, "table_array_element"), Category::Mapping);
    assert_eq!(category_of(&toml, "local_date"), Category::Literal);
    let ini = uast("document", "d.ini");
    assert_eq!(category_of(&ini, "section"), Category::Mapping);
}

#[test]
fn markdown_sections_hold_one_heading_each_and_no_layout() {
    assert_eq!(
        shape(&uast("document", "d.md")),
        "File(Section(Heading Paragraph Section(Heading \
         Sequence(ListItem(Paragraph) ListItem(Paragraph)) Paragraph(Paragraph) CodeBlock)))"
    );
}

#[test]
fn every_data_and_document_node_is_named() {
    for file in ["d.json", "d.yaml", "flow.yaml", "d.toml", "d.ini", "d.md"] {
        let root = uast("document", file);
        assert_eq!(root.category, Category::File, "{file}");
        assert_eq!(root.count(Category::Unknown), 0, "{file}: {}", shape(&root));
    }
}

#[test]
fn an_element_owns_its_attributes_in_every_markup_grammar() {
    let xml = shape(&uast("markup", "d.xml"));
    assert_eq!(xml, "File(Element(Attribute Element(Attribute) Element))");
    assert_eq!(xml, shape(&uast("markup", "d.html")));
    // Self-closing and raw-text elements are elements once, not twice.
    assert_eq!(
        shape(&uast("markup", "void.html")),
        "File(Element(Element(Attribute) Element))"
    );
    let tsx = uast("markup", "d.tsx");
    assert_eq!(tsx.count(Category::Element), 3);
    assert_eq!(tsx.count(Category::Attribute), 2);
    assert_eq!(tsx.count(Category::Text), 2, "`a` and `b`");
}

// ── Names that mean something else in one grammar ───────────────────────────

#[test]
fn a_shared_name_is_read_in_its_own_language() {
    use Category::*;
    for (file, native, want) in [
        // `os.name` is not a markup attribute; `with` and `del` are not SQL.
        ("m.py", "attribute", MemberAccess),
        ("m.py", "with_clause", Unknown),
        ("m.py", "delete_statement", Unknown),
        // `#[derive]` annotates; `?` handles nothing; `where T: Bound` filters nothing.
        ("m.rs", "attribute", Annotation),
        ("m.rs", "try_expression", Unknown),
        ("m.rs", "where_clause", Unknown),
        ("m.go", "select_statement", Switch),
        ("m.go", "literal_value", Unknown),
        // One arm in C, the whole statement in bash.
        ("m.c", "case_statement", Unknown),
        ("m.sh", "case_statement", Switch),
        // `do … end` in Lua does not repeat.
        ("m.lua", "do_statement", Unknown),
        ("m.rb", "module", ClassDeclaration),
        ("m.rb", "begin", TryBlock),
        ("m.rb", "ensure", FinallyClause),
        ("m.tf", "block", ResourceBlock),
        ("m.sql", "statement", Query),
    ] {
        let root = uast("meaning", file);
        assert_eq!(category_of(&root, native), want, "{file} {native}");
    }
    // The clause roles must not follow the name into a language where it is not a clause.
    let rust = uast("meaning", "m.rs");
    assert!(!walk(&rust).iter().any(|n| n.has_role(Role::Filtering)));
    let sql = uast("meaning", "m.sql");
    assert!(walk(&sql)
        .iter()
        .any(|n| n.native_type == "where" && n.has_role(Role::Filtering)));
}

#[test]
fn a_haskell_function_type_is_not_a_function() {
    let root = uast("meaning", "m.hs");
    assert_eq!(root.count(Category::FunctionDeclaration), 1);
    // `add :: Int -> Int -> Int` is two nested arrows.
    let arrows = walk(&root)
        .into_iter()
        .filter(|n| n.native_type == "function" && n.category == Category::TypeReference)
        .count();
    assert_eq!(arrows, 2);
}

#[test]
fn a_go_type_with_members_is_a_class_and_a_renamed_type_is_not() {
    let root = uast("meaning", "m.go");
    let specs: Vec<Category> = walk(&root)
        .into_iter()
        .filter(|n| n.native_type == "type_spec")
        .map(|n| n.category)
        .collect();
    assert_eq!(specs, [Category::ClassDeclaration, Category::Unknown]);
}

#[test]
fn powershell_precedence_levels_are_not_operations() {
    // `$x = 1; if ($x -eq 2) { … }` compares once and computes nothing.
    let root = uast("meaning", "m.ps1");
    assert_eq!(root.count(Category::Comparison), 1);
    for none in [
        Category::BinaryOperation,
        Category::UnaryOperation,
        Category::LogicalOperation,
    ] {
        assert_eq!(root.count(none), 0, "{none:?}: {}", shape(&root));
    }
}

#[test]
fn a_lisp_form_is_what_its_first_word_says() {
    let clojure = uast("meaning", "m.clj");
    // `defn area` and the `size` method; `(area 1)` is quoted data, not a call.
    assert_eq!(clojure.count(Category::FunctionDeclaration), 2);
    assert_eq!(clojure.count(Category::ClassDeclaration), 1);
    assert_eq!(clojure.count(Category::Conditional), 1);
    assert_eq!(clojure.count(Category::Call), 3, "pos?, *, area");

    // `'(outer (defn inner))` and `(quote (outer (if x)))` run nothing at any depth.
    let quoted = uast("quoted", "q.clj");
    for none in [
        Category::Call,
        Category::FunctionDeclaration,
        Category::Conditional,
    ] {
        assert_eq!(quoted.count(none), 0, "{none:?}: {}", shape(&quoted));
    }
    assert!(quoted.count(Category::Sequence) >= 4);

    let elixir = uast("meaning", "m.ex");
    assert_eq!(elixir.count(Category::ClassDeclaration), 1);
    assert_eq!(elixir.count(Category::FunctionDeclaration), 1);
}

#[test]
fn collapsing_a_statement_never_deletes_it() {
    // The Vue parser does not look inside `return {`. Collapsing that childless statement
    // removed it, so a file with it and a file without it normalised the same.
    let root = uast("meaning", "m.vue");
    assert_eq!(category_of(&root, "statement"), Category::Unknown);
}

// ── Tokens (issue 3) ────────────────────────────────────────────────────────

fn tokens(root: &UastNode) -> Vec<&str> {
    walk(root)
        .into_iter()
        .filter_map(|n| n.token.as_deref())
        .collect()
}

#[test]
fn no_real_tree_carries_source_text_by_default() {
    for f in fixtures() {
        let root = normalize(&f.tree, &f.lang);
        assert!(tokens(&root).is_empty(), "{} {}", f.lang, f.file);
    }
}

#[test]
fn a_policy_changes_tokens_and_nothing_else_on_real_trees() {
    fn strip(node: &mut UastNode) {
        node.token = None;
        node.children.iter_mut().for_each(strip);
    }
    for f in fixtures() {
        let bare = normalize(&f.tree, &f.lang);
        for policy in [
            TokenPolicy::all(),
            TokenPolicy::signatures(),
            TokenPolicy::all().deny(Category::Literal),
        ] {
            let mut full = normalize_with(&f.tree, &f.lang, &policy);
            strip(&mut full);
            assert_eq!(bare, full, "{} {}", f.lang, f.file);
        }
    }
}

#[test]
fn a_string_does_not_leak_through_the_nodes_around_or_inside_it() {
    // Every source here has a secret in a string. Perl's parser gives the whole assignment
    // as one label and puts the string's text in a child node, so denying the string alone
    // would have let both through.
    let mut checked = 0;
    for f in fixtures().iter().filter(|f| f.name == "strings") {
        assert!(f.source.contains("SECRET"));
        for policy in [
            TokenPolicy::all().deny(Category::Literal),
            TokenPolicy::signatures(),
            TokenPolicy::none().allow(Category::Assignment),
        ] {
            let root = normalize_with(&f.tree, &f.lang, &policy);
            for token in tokens(&root) {
                assert!(!token.contains("SECRET"), "{}: leaked {token:?}", f.lang);
            }
        }
        let names = normalize_with(&f.tree, &f.lang, &TokenPolicy::signatures());
        checked += tokens(&names).len();
    }
    assert!(checked > 0, "signatures must still carry the names");
}
