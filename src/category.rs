//! The canonical vocabulary. See SPEC.md for the full 47-category schema and tiers.
//!
//! Tier 1 and most of tiers 2 and 3 are implemented; the rest are tracked as issues. Adding a category is
//! additive by design — `Unknown` is a legitimate answer, so a partial vocabulary is
//! honest rather than broken.

use serde::{Deserialize, Serialize};

/// A normalised node category. `Unknown` is not a failure: it means no category applies,
/// and the node keeps its native type so nothing is silently mis-labelled.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[non_exhaustive]
pub enum Category {
    // ── Tier 1 ──────────────────────────────────────────────────────────────
    FunctionDeclaration,
    ClassDeclaration,
    Conditional,
    Loop,
    Return,
    TryBlock,
    Call,
    Assignment,
    // ── Data (JSON/YAML/TOML/INI) ───────────────────────────────────────────
    Mapping,
    Sequence,
    KeyValuePair,
    Literal,
    // ── Markup + document (XML/HTML/Markdown) ───────────────────────────────
    Element,
    Attribute,
    Section,
    Paragraph,
    ListItem,
    CodeBlock,
    // ── Query (SQL) ─────────────────────────────────────────────────────────
    // SQL is neither code nor data in the shapes above. A SELECT is a declarative
    // composition of CLAUSES: not a Mapping (nothing is keyed), not a Sequence (order is
    // fixed by the grammar, not chosen by the author), and not a Call. It needs its own
    // pair, and the clause KIND rides on a role so six clause types do not become six
    // categories.
    Query,
    Clause,
    /// The root of a parsed file.
    ///
    /// Root wrapper types (`document`, `source_file`, `program`, …) collapse when they
    /// appear as CHILDREN, but the root itself is kept: it is the only node representing
    /// the file as a whole, and leaving it `Unknown` made every tree contain one
    /// meaningless node.
    File,
    // ── References ──────────────────────────────────────────────────────────
    Identifier,
    TypeReference,
    Import,
    // ── Tier 2 (SPEC.md) ────────────────────────────────────────────────────
    /// One formal parameter. The list that holds them stays `Unknown`.
    ParameterDeclaration,
    /// switch, match, case, when.
    Switch,
    /// throw, raise.
    Throw,
    /// not, negate, dereference.
    UnaryOperation,
    /// Arithmetic, concatenation, and any binary form whose grammar does not say which
    /// kind it is. Most grammars emit one `binary_expression` for `+` and `==` alike, so
    /// this is the honest answer for them; `Comparison` and `LogicalOperation` are used
    /// only where the node type itself names the kind.
    BinaryOperation,
    /// ==, !=, <, >, where the grammar gives comparisons their own node type.
    Comparison,
    /// and, or, where the grammar gives them their own node type.
    LogicalOperation,
    /// catch, except, rescue.
    CatchClause,
    /// finally, ensure.
    FinallyClause,
    Break,
    Continue,
    Yield,
    Await,
    /// assert.
    Assertion,
    /// `a.b`, `a->b`.
    MemberAccess,
    /// `a[i]`, a slice.
    IndexAccess,
    /// A type conversion.
    Cast,
    /// A decorator, an attribute on a declaration, an annotation.
    Annotation,
    Comment,
    /// A declarative block that describes a thing to exist (Terraform, Puppet).
    ResourceBlock,
    /// The title line of a document section. The [`Category::Section`] is what it heads.
    Heading,
    /// A run of text between tags or commands (JSX, Vue, Svelte, Astro, LaTeX). It may be a word
    /// or many lines, so it is not a [`Category::Paragraph`].
    Text,
    /// No category applies. Carries `native_type` so a consumer can still reason about it.
    Unknown,
}

impl Category {
    /// Every category, for policies that need to enumerate.
    pub const ALL: [Category; 47] = [
        Category::FunctionDeclaration,
        Category::ClassDeclaration,
        Category::Conditional,
        Category::Loop,
        Category::Return,
        Category::TryBlock,
        Category::Call,
        Category::Assignment,
        Category::Mapping,
        Category::Sequence,
        Category::KeyValuePair,
        Category::Literal,
        Category::Element,
        Category::Attribute,
        Category::Section,
        Category::Paragraph,
        Category::ListItem,
        Category::CodeBlock,
        Category::Query,
        Category::Clause,
        Category::File,
        Category::Identifier,
        Category::TypeReference,
        Category::Import,
        Category::ParameterDeclaration,
        Category::Switch,
        Category::Throw,
        Category::UnaryOperation,
        Category::BinaryOperation,
        Category::Comparison,
        Category::LogicalOperation,
        Category::CatchClause,
        Category::FinallyClause,
        Category::Break,
        Category::Continue,
        Category::Yield,
        Category::Await,
        Category::Assertion,
        Category::MemberAccess,
        Category::IndexAccess,
        Category::Cast,
        Category::Annotation,
        Category::Comment,
        Category::ResourceBlock,
        Category::Heading,
        Category::Text,
        Category::Unknown,
    ];

    /// True when the category is grammar scaffolding whose children should splice into the
    /// parent. Nothing is scaffolding yet — wrapper collapse is decided by
    /// [`is_wrapper_type`], which works on the NATIVE type, since scaffolding by definition
    /// has no category.
    pub fn is_structural(self) -> bool {
        matches!(self, Category::Unknown)
    }
}

/// Grammar scaffolding: nodes that exist for parsing, not for meaning.
///
/// Collapsing these is what makes the same code produce the same UAST across grammars —
/// Python wraps a call in `expression_statement`, other grammars do not, and that
/// difference must not survive into the canonical form.
pub fn is_wrapper_type(native: &str) -> bool {
    matches!(
        native,
        "block"
            | "body"
            | "statement_block"
            | "compound_statement"
            | "expression_statement"
            | "declaration_list"
            | "source_file"
            | "module"
            | "program"
            | "document"
            | "config_file"
            | "suite"
            // PL/SQL BEGIN … END and the statement wrapper carry no meaning of their own.
            | "plsql_block"
            | "begin_statement"
            | "end_statement"
            | "statement"
            // Bodies under other names. Go puts a `statement_list` inside every `block`.
            | "statement_list"
            | "indented_block"
            | "body_statement"
            | "block_body"
            | "do_group"
            | "then"
            | "function_body"
            | "function_expression_body"
            | "constructor_body"
            | "class_body"
            | "interface_body"
            | "enum_body"
            | "message_body"
            | "switch_body"
            | "switch_block"
            | "match_block"
            | "case_block"
            | "script_block_body"
            // YAML wraps every value in one of these, and every list entry in an item. JSON
            // has neither, and the same document must normalise the same way.
            | "flow_node"
            | "block_node"
            | "block_sequence_item"
            | "flow_sequence_item"
            // An HTML or JSX tag is the outline of an element. The element owns its
            // attributes, as it does in XML.
            | "start_tag"
            | "self_closing_tag"
            | "jsx_opening_element"
            | "jsx_closing_element"
            // The text of a string, a paragraph or a code block, inside the node that is one.
            | "string_fragment"
            | "string_content"
            | "inline"
            | "code_fence_content"
            | "block_continuation"
    )
}

/// Map a native node type onto a canonical category, in the context of its language.
///
/// The `language` parameter is load-bearing, not decoration. Node types are **grammar
/// scoped**, so the same name can mean different things: INI emits `section` for a
/// `[section]` block (a [`Category::Mapping`]) while Markdown emits `section` for a
/// document section (a [`Category::Section`]). A global table silently mis-categorises one
/// of them, which is precisely the "wrong category is worse than an honest gap" failure.
///
/// Most types are unambiguous, so the common path is a single global table with a small
/// per-language override in front of it.
pub fn categorize(native: &str, language: &str) -> Category {
    if let Some(specific) = categorize_for_language(native, language) {
        return specific;
    }
    categorize_global(native)
}

/// Categorise a node whose meaning depends on the word it starts with, not on its type.
///
/// Some grammars have no declaration syntax of their own. In Elixir `def add(a, b) do ... end`
/// parses as a `call` to the macro `def`, exactly like `add(1, 2)`, so the node type alone
/// can only ever say [`Category::Call`]. `head` is the word the node starts with (the call's
/// target). Where the language gives that word a fixed meaning the answer is the construct it
/// declares; otherwise this is [`categorize`].
///
/// Only a language's own special forms are listed. A user-defined macro is a call, and stays
/// one.
pub fn categorize_with_head(native: &str, language: &str, head: &str) -> Category {
    match (language, native, head) {
        (
            "elixir",
            "call",
            "def" | "defp" | "defmacro" | "defmacrop" | "defguard" | "defguardp",
        ) => Category::FunctionDeclaration,
        ("elixir", "call", "defmodule" | "defprotocol" | "defimpl") => Category::ClassDeclaration,
        ("elixir", "call", "import" | "alias" | "require" | "use") => Category::Import,
        ("clojure", "list_lit", _) => {
            crate::grammar::clojure_form(head).unwrap_or_else(|| categorize(native, language))
        }
        _ => categorize(native, language),
    }
}

/// Overrides for native types whose meaning depends on the grammar that produced them.
///
/// Keep this small and evidenced. Every entry should name the real collision it resolves —
/// a speculative override is a mis-categorisation waiting to happen.
fn categorize_for_language(native: &str, language: &str) -> Option<Category> {
    if let Some(category) = crate::grammar::language_category(native, language) {
        return Some(category);
    }
    match (language, native) {
        // `section`: a Markdown document section vs an INI/TOML `[section]` mapping.
        ("markdown" | "mdx", "section") => Some(Category::Section),
        ("ini" | "toml" | "cfg", "section") => Some(Category::Mapping),
        ("latex", "section") => Some(Category::Section),
        // The names below are too short to be global: `function` is a declaration in the
        // Haskell and Q# trees but an expression elsewhere, `method` is Ruby's `def`, and
        // `command` means "run this" only in a shell.
        ("wat" | "wast", "func") => Some(Category::FunctionDeclaration),
        ("haskell" | "qsharp", "function") => Some(Category::FunctionDeclaration),
        ("qsharp", "operation") => Some(Category::FunctionDeclaration),
        ("ruby", "method") => Some(Category::FunctionDeclaration),
        ("bash" | "powershell", "command") => Some(Category::Call),
        ("cmake", "normal_command") => Some(Category::Call),
        ("haskell", "infix") => Some(Category::BinaryOperation),
        // Ruby's `binary` is `a + b`; Erlang's `binary` is a bitstring literal `<<1, 2>>`.
        ("ruby", "binary") => Some(Category::BinaryOperation),
        // Python's `comparison_operator` is the whole comparison; PowerShell's is the
        // operator token alone.
        ("python", "comparison_operator") => Some(Category::Comparison),
        ("haskell" | "powershell" | "puppet", "variable") => Some(Category::Identifier),
        ("hcl" | "terraform", "variable_expr") => Some(Category::Identifier),
        ("clojure", "sym_lit") => Some(Category::Identifier),
        ("clojure", "vec_lit") => Some(Category::Sequence),
        ("clojure", "num_lit" | "str_lit") => Some(Category::Literal),
        // CSS: a rule is a selector owning declarations, and a declaration is `property: value`.
        // `declaration` is a C declaration elsewhere, so it cannot be global.
        ("css" | "scss", "rule_set") => Some(Category::Mapping),
        ("css" | "scss", "declaration") => Some(Category::KeyValuePair),
        // SCSS: `@mixin name { }` defines a reusable block and `@include name` invokes it.
        // `include_statement` is a file include elsewhere (the global table's `Import`); in
        // SCSS it brings in no file, so calling it an import would be a wrong answer.
        ("scss", "mixin_statement") => Some(Category::FunctionDeclaration),
        ("scss", "include_statement") => Some(Category::Call),
        ("proto", "message" | "service") => Some(Category::ClassDeclaration),
        ("graphql", "type_definition") => Some(Category::ClassDeclaration),
        _ => None,
    }
}

fn categorize_global(native: &str) -> Category {
    match native {
        // Functions. Covers def/fn/lambda/method across the tree-sitter grammars.
        "function_definition"
        | "function_declaration"
        | "function_item"
        | "method_definition"
        | "method_declaration"
        | "constructor_declaration"
        | "lambda"
        | "lambda_expression"
        | "arrow_function"
        | "closure_expression"
        | "function_expression"
        | "generator_function_declaration"
        | "generator_function"
        | "subroutine"
        | "procedure"
        | "function_statement"
        | "sub_statement"
        | "procedure_declaration"
        | "subroutine_declaration_statement"
        | "async_function_declaration"
        | "function_def" => Category::FunctionDeclaration,

        // Types that own members. Interfaces and traits are grouped here on purpose: for
        // structural reasoning "a named thing with members" is the useful distinction.
        "class_definition"
        | "class_declaration"
        | "class_specifier"
        | "struct_item"
        | "struct_specifier"
        | "record_declaration"
        | "trait_item"
        | "interface_declaration"
        | "object_declaration"
        | "impl_item"
        | "enum_declaration"
        | "enum_item" => Category::ClassDeclaration,

        // Conditionals, including expression-position forms.
        "if_statement"
        | "if_expression"
        | "elif_clause"
        | "else_clause"
        | "conditional_expression"
        | "ternary_expression"
        | "unless_statement"
        | "guard_statement" => Category::Conditional,

        // Iteration. Comprehensions are loops: they iterate, and treating them otherwise
        // makes "added iteration" invisible in languages that prefer them.
        "for_statement"
        | "for_expression"
        | "for_in_statement"
        | "for_range_loop"
        | "while_statement"
        | "while_expression"
        | "do_statement"
        | "loop_expression"
        | "repeat_statement"
        | "list_comprehension"
        | "set_comprehension"
        | "dictionary_comprehension"
        | "generator_expression"
        | "foreach_statement"
        | "enhanced_for_statement" => Category::Loop,

        "switch_statement"
        | "switch_expression"
        | "match_statement"
        | "match_expression"
        | "case_statement"
        | "when_expression" => Category::Switch,

        "throw_statement" | "throw_expression" | "raise_statement" => Category::Throw,

        "return_statement" | "return_expression" | "return" => Category::Return,

        // Not `do_block` or `begin_block`. Elixir's and Ruby's `do ... end` is an ordinary
        // body, and Ruby's `begin_block` is `BEGIN { }`; neither handles an error.
        "try_statement" | "try_expression" => Category::TryBlock,

        "call"
        | "call_expression"
        | "function_call"
        | "function_call_expression"
        | "method_invocation"
        | "method_call"
        | "invocation_expression"
        | "macro_invocation"
        | "new_expression"
        | "object_creation_expression"
        | "ambiguous_function_call_expression"
        | "juxt_function_call" => Category::Call,

        "assignment"
        | "assignment_expression"
        | "augmented_assignment"
        | "compound_assignment_expr"
        | "let_declaration"
        | "variable_declarator"
        | "short_var_declaration"
        // A declaration that binds a name is grouped with assignment, as `let_declaration`
        // and `variable_declarator` already are. SPEC.md's `VariableDeclaration` would
        // split them; moving existing types is a breaking change, so that is not done here.
        | "variable_declaration"
        | "lexical_declaration"
        | "local_variable_declaration"
        | "local_declaration"
        | "var_declaration"
        | "variable_assignment" => Category::Assignment,

        "parameter"
        | "formal_parameter"
        | "parameter_declaration"
        | "required_parameter"
        | "optional_parameter"
        | "simple_parameter"
        | "typed_parameter"
        | "default_parameter"
        | "typed_default_parameter"
        | "script_parameter" => Category::ParameterDeclaration,

        "unary_expression" | "unary_operator" | "not_operator" => Category::UnaryOperation,
        "binary_expression"
        | "binary_operator"
        | "infix_expression"
        | "additive_expression"
        | "multiplicative_expression" => Category::BinaryOperation,
        "comparison_expression" | "equality_expression" | "relational_expression" => {
            Category::Comparison
        }
        "logical_expression" | "boolean_operator" => Category::LogicalOperation,

        // ── Data. JSON/YAML/TOML/INI are not code: no functions, no calls, just
        // mappings, sequences and scalars. Every reference we surveyed (Codefang,
        // UAST-Grep, Semgrep) has a code-centric vocabulary and no answer here, yet
        // config and data files are a large share of a real review.
        "object" | "block_mapping" | "flow_mapping" | "inline_table" | "section" => {
            Category::Mapping
        }
        "array"
        | "block_sequence" | "flow_sequence" | "table_array_element" => Category::Sequence,
        "pair" | "block_mapping_pair" | "flow_pair" | "setting" | "table" => Category::KeyValuePair,
        "string"
        | "number"
        | "true"
        | "false"
        | "null"
        | "integer"
        | "float"
        | "boolean"
        | "string_scalar"
        | "integer_scalar"
        | "float_scalar"
        | "boolean_scalar"
        | "null_scalar"
        | "plain_scalar"
        | "block_scalar"
        | "double_quote_scalar"
        | "single_quote_scalar"
        | "setting_value"
        // Literals as the code grammars name them.
        | "literal"
        | "literal_value"
        | "string_literal"
        | "string_lit"
        | "interpreted_string_literal"
        | "raw_string_literal"
        | "string_literal_double_quotes"
        | "double_quoted_string"
        | "unquoted_string"
        | "json_string"
        | "encapsed_string"
        | "template_string"
        | "template_literal"
        | "interpolated_string"
        | "interpolated_string_expression"
        | "interpolated_string_literal"
        | "expandable_string_literal"
        | "char_literal"
        | "character_literal"
        | "integer_literal"
        | "int_literal"
        | "decimal_integer_literal"
        | "decimal_floating_point_literal"
        | "float_literal"
        | "number_literal"
        | "numeric_literal"
        | "boolean_literal"
        | "none"
        | "literalNumber"
        | "literalString" => Category::Literal,

        // ── Markup. An XML element owns BOTH attributes and ordered children, which is
        // neither a mapping nor a sequence — it needs its own pair of categories.
        "element" | "start_tag" | "self_closing_tag" | "content" => Category::Element,
        "attribute" | "xmlns" => Category::Attribute,

        // ── Document. Markdown is prose structure: headings nest, paragraphs and list
        // items are content. Nothing in a code vocabulary describes this.
        "atx_heading" | "setext_heading" => Category::Heading,
        "paragraph" | "inline" => Category::Paragraph,
        "block_quote" => Category::Paragraph,
        "list_item" | "block_sequence_item" | "flow_sequence_item" => Category::ListItem,
        "fenced_code_block" | "indented_code_block" | "code_block" => Category::CodeBlock,

        // Root wrapper types. These also appear in is_wrapper_type so they COLLAPSE when
        // nested; this arm only takes effect for the root, which is never collapsed.
        "document" | "source_file" | "program" | "config_file" | "module" => Category::File,

        // ── Query. T-SQL SELECT and friends.
        "select_statement" | "insert_statement" | "update_statement" | "delete_statement"
        | "merge_statement" | "with_clause" => Category::Query,
        "select_clause" | "from_clause" | "where_clause" | "join_clause" | "group_by_clause"
        | "order_by_clause" | "having_clause" | "limit_clause" | "select_item" => Category::Clause,

        // PL/SQL is PROCEDURAL, so it maps onto the existing code vocabulary rather than
        // needing its own. A package is a named container of members — a class in all but
        // spelling — and an exception section is a catch block.
        "create_or_replace_function_body"
        | "create_or_replace_procedure_body"
        | "create_or_alter_function_statement"
        | "create_or_alter_procedure_statement"
        | "create_or_replace_trigger" => Category::FunctionDeclaration,
        "create_or_replace_package"
        | "create_or_replace_package_body"
        | "create_or_replace_type"
        | "create_or_replace_type_body" => Category::ClassDeclaration,
        "exception_section" => Category::TryBlock,
        "assignment_statement" => Category::Assignment,
        "call_statement" => Category::Call,

        // ── References
        "identifier"
        | "bare_key"
        | "dotted_key"
        | "key"
        | "property_identifier"
        | "section_name"
        | "setting_name"
        | "scoped_identifier"
        | "qualified_identifier"
        | "namespace_identifier"
        | "field_identifier"
        | "shorthand_property_identifier"
        | "variable_name" => Category::Identifier,
        "type_identifier"
        | "type_annotation"
        | "primitive_type"
        | "predefined_type"
        | "integral_type"
        | "boolean_type"
        | "generic_type"
        | "array_type"
        | "slice_type"
        | "reference_type"
        | "union_type"
        | "template_type"
        | "type_expression" => Category::TypeReference,
        "import_statement"
        | "import_declaration"
        | "import_from_statement"
        | "use_declaration"
        | "require_call"
        | "include_statement"
        | "preproc_include"
        | "using_directive"
        | "using_declaration"
        | "use_statement"
        | "require_directive"
        | "include_directive" => Category::Import,

        _ => crate::grammar::common_category(native),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_idea_normalises_across_languages() {
        // The entire point: one category for many spellings.
        for native in [
            "function_definition",  // python
            "function_declaration", // go, js
            "function_item",        // rust
            "method_declaration",   // java
            "arrow_function",       // js
        ] {
            assert_eq!(
                categorize(native, "python"),
                Category::FunctionDeclaration,
                "{native} should be a function"
            );
        }
        for native in ["if_statement", "if_expression", "unless_statement"] {
            assert_eq!(
                categorize(native, "python"),
                Category::Conditional,
                "{native}"
            );
        }
        for native in ["for_statement", "while_expression", "list_comprehension"] {
            assert_eq!(categorize(native, "python"), Category::Loop, "{native}");
        }
    }

    #[test]
    fn unrecognised_types_are_unknown_not_guessed() {
        // Rule 3: an honest gap beats a wrong category, because a consumer cannot tell a
        // near-miss from a real match.
        assert_eq!(
            categorize("some_exotic_grammar_node", "cobol"),
            Category::Unknown
        );
        assert_eq!(categorize("", "cobol"), Category::Unknown);
    }

    #[test]
    fn wrappers_are_recognised_as_scaffolding() {
        for w in ["block", "expression_statement", "source_file", "suite"] {
            assert!(is_wrapper_type(w), "{w} is scaffolding");
        }
        assert!(!is_wrapper_type("if_statement"));
    }
}

#[cfg(test)]
mod non_code_coverage_tests {
    use super::*;

    /// Node types taken from the ACTUAL parser sources, not invented. If a salient one here
    /// maps to `Unknown`, the corresponding diff carries no structural meaning at all.
    #[test]
    fn real_parser_node_types_are_covered() {
        let cases: &[(&str, &[&str])] = &[
            (
                "json",
                &[
                    "object", "array", "pair", "string", "number", "true", "false", "null",
                ],
            ),
            (
                "yaml",
                &[
                    "block_mapping_pair",
                    "block_sequence",
                    "block_sequence_item",
                    "flow_pair",
                    "flow_sequence",
                    "plain_scalar",
                    "double_quote_scalar",
                    "single_quote_scalar",
                    "key",
                ],
            ),
            (
                "toml",
                &[
                    "pair",
                    "table_array_element",
                    "inline_table",
                    "bare_key",
                    "string",
                ],
            ),
            ("xml", &["element", "attribute", "content"]),
            (
                "markdown",
                &[
                    "atx_heading",
                    "setext_heading",
                    "section",
                    "paragraph",
                    "inline",
                    "list_item",
                    "fenced_code_block",
                    "block_quote",
                ],
            ),
            (
                "ini",
                &["section", "setting", "setting_name", "setting_value"],
            ),
        ];

        let mut uncovered = Vec::new();
        for (language, types) in cases {
            for native in *types {
                if categorize(native, language) == Category::Unknown {
                    uncovered.push(format!("{language}:{native}"));
                }
            }
        }
        assert!(
            uncovered.is_empty(),
            "uncategorised real node types: {uncovered:?}"
        );
    }

    #[test]
    fn the_section_collision_is_resolved_by_language() {
        // The bug that validating against real parser output exposed. INI's `[section]` is
        // a mapping; Markdown's `section` is a document section. A global table has to be
        // wrong about one of them.
        assert_eq!(categorize("section", "ini"), Category::Mapping);
        assert_eq!(categorize("section", "toml"), Category::Mapping);
        assert_eq!(categorize("section", "markdown"), Category::Section);
        assert_eq!(categorize("section", "mdx"), Category::Section);
    }

    /// Tier 2, added from the 2026-12-22 coverage audit (intentumdiff-core
    /// `docs/evidence/2026-12-22-canonical-ast-coverage`). Every name here was seen in a
    /// real parser's output for the language given.
    #[test]
    fn tier_two_categories_cover_what_the_parsers_emit() {
        for (native, language, want) in [
            ("formal_parameter", "java", Category::ParameterDeclaration),
            ("parameter", "rust", Category::ParameterDeclaration),
            ("typed_parameter", "python", Category::ParameterDeclaration),
            ("throw_statement", "javascript", Category::Throw),
            ("case_statement", "bash", Category::Switch),
            ("binary_expression", "go", Category::BinaryOperation),
            ("binary_operator", "python", Category::BinaryOperation),
            ("infix_expression", "scala", Category::BinaryOperation),
            ("unary_expression", "rust", Category::UnaryOperation),
            ("comparison_expression", "powershell", Category::Comparison),
            (
                "logical_expression",
                "powershell",
                Category::LogicalOperation,
            ),
            ("foreach_statement", "csharp", Category::Loop),
            ("enhanced_for_statement", "java", Category::Loop),
            (
                "function_statement",
                "powershell",
                Category::FunctionDeclaration,
            ),
            (
                "procedure_declaration",
                "odin",
                Category::FunctionDeclaration,
            ),
            (
                "subroutine_declaration_statement",
                "perl",
                Category::FunctionDeclaration,
            ),
            ("lexical_declaration", "typescript", Category::Assignment),
            ("variable_assignment", "make", Category::Assignment),
            ("preproc_include", "c", Category::Import),
            ("using_directive", "csharp", Category::Import),
            ("string_literal", "java", Category::Literal),
            ("int_literal", "go", Category::Literal),
            ("scoped_identifier", "rust", Category::Identifier),
            ("predefined_type", "typescript", Category::TypeReference),
        ] {
            assert_eq!(categorize(native, language), want, "{language} {native}");
        }
    }

    /// Short names mean different things in different grammars, so they are mapped only
    /// for the language that was checked and stay `Unknown` everywhere else.
    #[test]
    fn short_names_are_mapped_only_for_their_language() {
        for (native, language, want) in [
            ("func", "wat", Category::FunctionDeclaration),
            ("function", "haskell", Category::FunctionDeclaration),
            ("operation", "qsharp", Category::FunctionDeclaration),
            ("method", "ruby", Category::FunctionDeclaration),
            ("command", "bash", Category::Call),
            ("normal_command", "cmake", Category::Call),
            ("comparison_operator", "python", Category::Comparison),
            ("binary", "ruby", Category::BinaryOperation),
            ("variable", "puppet", Category::Identifier),
            ("sym_lit", "clojure", Category::Identifier),
            ("rule_set", "css", Category::Mapping),
            ("declaration", "scss", Category::KeyValuePair),
            ("message", "proto", Category::ClassDeclaration),
            ("section", "latex", Category::Section),
        ] {
            assert_eq!(categorize(native, language), want, "{language} {native}");
        }
        for (native, language) in [
            ("function", "javascript"),
            // An Erlang `binary` is a bitstring literal, not an operation.
            ("binary", "erlang"),
            ("method", "java"),
            ("command", "dockerfile"),
            // PowerShell's `comparison_operator` is the operator token, not the comparison.
            ("comparison_operator", "powershell"),
            // A C declaration is not a key and a value.
            ("declaration", "c"),
            ("message", "po"),
            ("variable", "make"),
        ] {
            assert_eq!(
                categorize(native, language),
                Category::Unknown,
                "{language} {native}"
            );
        }
    }

    /// A `do ... end` body is not error handling. It was once mapped to `TryBlock`, which
    /// named an Elixir expression body a "try" (intentumdiff-core playground sweep).
    #[test]
    fn a_do_block_is_not_a_try() {
        for language in ["elixir", "ruby"] {
            assert_eq!(
                categorize("do_block", language),
                Category::Unknown,
                "{language}"
            );
        }
        assert_eq!(categorize("begin_block", "ruby"), Category::Unknown);
        assert_eq!(categorize("try_statement", "python"), Category::TryBlock);
    }

    /// An SCSS `@include` invokes a mixin; it was mapped to `Import` through the global
    /// table, which reported a mixin call as an import (intentumdiff-core playground sweep).
    #[test]
    fn an_scss_include_is_a_call_and_a_mixin_is_a_declaration() {
        assert_eq!(categorize("include_statement", "scss"), Category::Call);
        assert_eq!(
            categorize("mixin_statement", "scss"),
            Category::FunctionDeclaration
        );
        // Elsewhere an include still brings in a file.
        assert_eq!(categorize("include_statement", "php"), Category::Import);
        assert_eq!(categorize("mixin_statement", "python"), Category::Unknown);
    }

    /// Elixir declares with macros, so `def` and `add(1, 2)` are the same node type.
    #[test]
    fn an_elixir_special_form_is_what_it_declares() {
        let head = |head| categorize_with_head("call", "elixir", head);
        assert_eq!(head("def"), Category::FunctionDeclaration);
        assert_eq!(head("defp"), Category::FunctionDeclaration);
        assert_eq!(head("defmodule"), Category::ClassDeclaration);
        assert_eq!(head("import"), Category::Import);
        // A user's own function or macro is a call.
        assert_eq!(head("add"), Category::Call);
        assert_eq!(head("define_route"), Category::Call);
        // The head means nothing on another node type or in another language.
        assert_eq!(
            categorize_with_head("identifier", "elixir", "def"),
            Category::Identifier
        );
        assert_eq!(
            categorize_with_head("call", "python", "def"),
            categorize("call", "python")
        );
    }

    /// `ALL` is hand-maintained beside the enum; a category added to one and not the other,
    /// or listed twice, would silently skew every policy that enumerates it.
    #[test]
    fn every_category_is_listed_once() {
        let mut all = Category::ALL.to_vec();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), Category::ALL.len());
        for added in [
            Category::ParameterDeclaration,
            Category::Switch,
            Category::Throw,
            Category::UnaryOperation,
            Category::BinaryOperation,
            Category::Comparison,
            Category::LogicalOperation,
        ] {
            assert!(Category::ALL.contains(&added), "{added:?}");
        }
    }

    #[test]
    fn unambiguous_types_do_not_need_a_language() {
        // Most types mean the same thing everywhere; only genuine collisions get an
        // override, so an unknown language still categorises correctly.
        for lang in ["python", "json", "made_up_language"] {
            assert_eq!(categorize("array", lang), Category::Sequence);
            assert_eq!(categorize("pair", lang), Category::KeyValuePair);
        }
    }
}

#[cfg(test)]
mod sql_tests {
    use super::*;
    use crate::{normalize, Role, SourceTree, Span};

    struct T {
        t: &'static str,
        c: Vec<T>,
    }
    impl SourceTree for T {
        fn node_type(&self) -> &str {
            self.t
        }
        fn span(&self) -> Span {
            Span::default()
        }
        fn children(&self) -> Vec<&Self> {
            self.c.iter().collect()
        }
    }
    fn n(t: &'static str, c: Vec<T>) -> T {
        T { t, c }
    }
    fn leaf(t: &'static str) -> T {
        n(t, vec![])
    }

    #[test]
    fn a_select_is_a_query_of_clauses() {
        // Node types from the real T-SQL parser. A SELECT is neither a Mapping (nothing is
        // keyed) nor a Sequence (clause order is the grammar's, not the author's).
        let q = n(
            "select_statement",
            vec![
                leaf("select_clause"),
                leaf("from_clause"),
                leaf("join_clause"),
                leaf("where_clause"),
            ],
        );
        let u = normalize(&q, "tsql");
        assert_eq!(u.category, Category::Query);
        assert_eq!(u.count(Category::Clause), 4);
    }

    #[test]
    fn clause_kinds_ride_on_roles_not_categories() {
        // Six clause types would mean six categories and an enumeration at every call site.
        // One Clause category plus a role keeps "is this a clause?" a single comparison.
        let q = n(
            "select_statement",
            vec![
                leaf("join_clause"),
                leaf("where_clause"),
                leaf("order_by_clause"),
            ],
        );
        let u = normalize(&q, "tsql");
        let role_of = |r: Role| {
            u.descendants()
                .into_iter()
                .filter(|n| n.category == Category::Clause && n.has_role(r))
                .count()
        };
        // A JOIN changes result CARDINALITY; a diff must never treat that as cosmetic.
        assert_eq!(role_of(Role::Joining), 1);
        assert_eq!(role_of(Role::Filtering), 1);
        assert_eq!(role_of(Role::Ordering), 1);
    }

    #[test]
    fn plsql_reuses_the_code_vocabulary() {
        // PL/SQL is procedural, so it needs no new categories: a package is a named
        // container of members, an exception section is a catch block.
        assert_eq!(
            categorize("create_or_replace_function_body", "plsql"),
            Category::FunctionDeclaration
        );
        assert_eq!(
            categorize("create_or_replace_package", "plsql"),
            Category::ClassDeclaration
        );
        assert_eq!(categorize("exception_section", "plsql"), Category::TryBlock);
        assert_eq!(categorize("call_statement", "plsql"), Category::Call);
        assert_eq!(
            categorize("assignment_statement", "plsql"),
            Category::Assignment
        );
    }

    #[test]
    fn plsql_block_scaffolding_collapses() {
        // BEGIN … END carries no meaning; its children belong to the enclosing procedure.
        let proc = n(
            "create_or_replace_procedure_body",
            vec![n(
                "plsql_block",
                vec![n("statement", vec![leaf("call_statement")])],
            )],
        );
        let u = normalize(&proc, "plsql");
        assert_eq!(u.category, Category::FunctionDeclaration);
        assert_eq!(u.children.len(), 1, "wrappers should have collapsed: {u:?}");
        assert_eq!(u.children[0].category, Category::Call);
    }

    #[test]
    fn every_real_sql_node_type_is_covered() {
        let cases: &[(&str, &[&str])] = &[
            (
                "tsql",
                &[
                    "select_statement",
                    "select_clause",
                    "from_clause",
                    "where_clause",
                    "join_clause",
                    "group_by_clause",
                    "order_by_clause",
                    "select_item",
                    "create_or_alter_function_statement",
                    "create_or_alter_procedure_statement",
                ],
            ),
            (
                "plsql",
                &[
                    "create_or_replace_function_body",
                    "create_or_replace_procedure_body",
                    "create_or_replace_package",
                    "create_or_replace_trigger",
                    "exception_section",
                    "assignment_statement",
                    "call_statement",
                    "return_statement",
                ],
            ),
        ];
        let mut uncovered = Vec::new();
        for (language, types) in cases {
            for native in *types {
                if categorize(native, language) == Category::Unknown {
                    uncovered.push(format!("{language}:{native}"));
                }
            }
        }
        assert!(
            uncovered.is_empty(),
            "uncategorised SQL node types: {uncovered:?}"
        );
    }
}
