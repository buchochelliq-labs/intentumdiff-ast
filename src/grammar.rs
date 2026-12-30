//! What each grammar's node names mean, beyond the core table in [`crate::category`].
//!
//! Everything here was read off real parser output, not off grammar documentation. Three
//! kinds of knowledge live in this module:
//!
//! - [`language_category`] and [`common_category`]: names mapped to categories;
//! - [`is_scaffolding`]: nodes that must collapse, where that depends on the language or on
//!   the node's children and so cannot be answered by [`crate::is_wrapper_type`];
//! - [`category_in_tree`]: names that mean two things in ONE grammar, told apart by their
//!   children. Haskell calls both `add x y = …` and the type `Int -> Int` a `function`.

use crate::{categorize, categorize_with_head, Category, Role, SourceTree};

/// Names whose meaning is fixed only within one grammar.
///
/// `Some(Category::Unknown)` is a deliberate answer: the common table would name this node,
/// and in this language it would be wrong.
pub(crate) fn language_category(native: &str, language: &str) -> Option<Category> {
    use Category::*;
    Some(match (language, native) {
        // ── The common name means something else here ───────────────────────────
        // `obj.name` in Python; a decorator-like annotation in Rust, C# and PowerShell; an
        // `Attribute` proper only in markup and in HCL blocks.
        ("python", "attribute") => MemberAccess,
        ("rust" | "csharp" | "powershell", "attribute") => Annotation,
        // Rust's `?` operator propagates an error. It is not a block that handles one.
        ("rust", "try_expression") => Unknown,
        // `where T: Bound` constrains a type; `del x` and `with open(…)` are not SQL.
        ("rust", "where_clause") => Unknown,
        ("python", "delete_statement" | "with_clause") => Unknown,
        // Go's `select` chooses between channel operations.
        ("go", "select_statement") => Switch,
        // The `{ … }` of a composite literal, not a scalar value.
        ("go", "literal_value") => Unknown,
        // One `case` arm in C. In bash the same name is the whole statement.
        ("c" | "cpp", "case_statement") => Unknown,
        // `do … end` in Lua only opens a scope.
        ("lua", "do_statement") => Unknown,
        // A WebAssembly table; a TOML `[table]` holds keys, like an INI `[section]`.
        ("wast" | "wat", "table") => Unknown,
        ("toml", "table" | "table_array_element") => Mapping,
        // `module X … end` is a named container of members, as a PL/SQL package is.
        ("ruby", "module" | "class") => ClassDeclaration,
        ("vbnet", "module_statement") => ClassDeclaration,
        // Haskell's `module` node is the NAME after `module` or `import`.
        ("haskell", "module") => Identifier,
        ("delphi", "program") => Unknown,

        // ── Names too short, or too generic, to be common ───────────────────────
        ("hcl" | "terraform" | "mfl", "block") => ResourceBlock,
        ("puppet", "resource_declaration") => ResourceBlock,

        ("cmake", "macro_def") => FunctionDeclaration,
        ("delphi", "defProc") => FunctionDeclaration,
        ("abap", "form") => FunctionDeclaration,
        ("clojure", "anon_fn_lit") => FunctionDeclaration,
        ("typescript" | "tsx", "function_signature") => FunctionDeclaration,
        ("javascript" | "typescript" | "tsx", "class") => ClassDeclaration,
        ("proto", "enum") => ClassDeclaration,

        ("ruby", "if" | "unless" | "elsif" | "else" | "conditional") => Conditional,
        ("delphi", "if" | "ifElse") => Conditional,
        ("cmake", "if_condition") => Conditional,
        ("haskell" | "hcl" | "terraform" | "make", "conditional") => Conditional,
        ("perl", "conditional_statement") => Conditional,
        ("lua", "else_statement") => Conditional,
        ("ruby" | "delphi", "while" | "for") => Loop,
        ("ruby", "until") => Loop,
        ("cmake", "foreach_loop" | "while_loop") => Loop,
        ("perl", "loop_statement") => Loop,
        ("scss", "each_statement") => Loop,
        ("ruby" | "haskell", "case") => Switch,
        ("delphi", "try") => TryBlock,
        ("ruby", "rescue") => CatchClause,
        ("ruby", "ensure") => FinallyClause,
        ("ruby", "break") => Break,
        ("ruby", "next") => Continue,

        ("sql", "invocation") => Call,
        ("delphi", "exprCall") => Call,
        ("zig", "builtin_function") => Call,

        ("go", "const_declaration") => Assignment,
        ("kotlin", "property_declaration") => Assignment,
        ("haskell", "bind") => Assignment,
        ("m", "step") => Assignment,
        ("dax", "measure") => Assignment,

        // tree-sitter-sql splits a query into its clauses; `category_in_tree` names the
        // statement that owns them.
        ("sql", "create_query" | "subquery" | "update" | "insert" | "delete") => Query,
        (
            "sql",
            "select" | "from" | "where" | "join" | "group_by" | "order_by" | "having" | "limit",
        ) => Clause,
        ("sql", "cast") => Cast,
        ("sql", "function_argument") => ParameterDeclaration,
        ("sql", "object_reference" | "field") => Identifier,

        ("elixir", "dot") => MemberAccess,
        ("powershell", "member_access") => MemberAccess,
        ("hcl" | "terraform", "get_attr") => MemberAccess,
        ("python" | "bash" | "sql", "subscript") => IndexAccess,
        ("powershell", "element_access") => IndexAccess,
        ("hcl" | "terraform", "index") => IndexAccess,

        // `a && b` in a shell; a list of values elsewhere.
        ("bash", "list") => LogicalOperation,
        ("python" | "haskell" | "markdown", "list") => Sequence,
        ("python" | "haskell" | "hcl" | "terraform", "tuple") => Sequence,
        ("python", "set") => Sequence,
        ("clojure", "set_lit") => Sequence,
        ("clojure", "map_lit") => Mapping,
        ("ruby", "hash") => Mapping,
        ("python", "dictionary") => Mapping,
        ("lua", "table_constructor") => Mapping,
        ("adf" | "databricks" | "databricks-workflow" | "vue", "property") => KeyValuePair,
        (
            "adf" | "databricks" | "databricks-workflow",
            "string_field" | "array_field" | "object_field",
        ) => KeyValuePair,
        ("hcl" | "terraform", "object_elem") => KeyValuePair,

        (
            "clojure",
            "kwd_lit" | "nil_lit" | "bool_lit" | "char_lit" | "regex_lit" | "sym_val_lit",
        ) => Literal,
        ("hcl" | "terraform", "bool_lit" | "null_lit") => Literal,
        // An unquoted shell word is a string.
        ("bash", "word" | "raw_string") => Literal,
        ("po", "msgid" | "msgid_plural" | "msgstr" | "msgstr_plural" | "msgctxt") => Literal,
        ("gomod", "version" | "go_version") => Literal,

        ("bash", "simple_expansion" | "expansion") => Identifier,
        ("ruby", "constant" | "scope_resolution") => Identifier,
        ("php", "name") => Identifier,
        ("haskell", "constructor") => Identifier,
        ("elixir", "alias") => Identifier,
        ("yaml", "alias") => Identifier,
        ("gomod", "module_path") => Identifier,
        ("delphi", "moduleName") => Identifier,

        // Haskell's `name` is a type constructor or class: `Int`, `IO`, `Functor`.
        ("haskell", "name") => TypeReference,
        ("python" | "proto", "type") => TypeReference,
        ("proto", "message_or_enum_type" | "key_type") => TypeReference,
        ("graphql", "field_type") => TypeReference,

        ("proto" | "haskell" | "wat" | "wast", "import") => Import,
        ("latex", "package" | "input") => Import,
        ("dart", "library_import") => Import,

        ("delphi", "declArg") => ParameterDeclaration,
        ("ruby", "unary") => UnaryOperation,
        ("delphi", "exprUnary") => UnaryOperation,
        ("delphi", "exprBinary") => BinaryOperation,
        ("hcl" | "terraform", "unary_operation") => UnaryOperation,
        ("hcl" | "terraform", "binary_operation") => BinaryOperation,
        ("powershell", "comparison_argument_expression") => Comparison,
        ("powershell", "logical_argument_expression") => LogicalOperation,
        (
            "powershell",
            "bitwise_expression"
            | "format_expression"
            | "additive_argument_expression"
            | "multiplicative_argument_expression"
            | "format_argument_expression"
            | "range_argument_expression"
            | "bitwise_argument_expression",
        ) => BinaryOperation,

        ("asciidoc", "section_level_1" | "section_level_2" | "section_level_3") => Section,
        ("asciidoc", "section_level_4" | "section_level_5") => Section,
        ("asciidoc", "attribute_entry") => KeyValuePair,
        ("asciidoc", "listing_block") => CodeBlock,

        // `text` is too short to be common: elsewhere it may be a type or a keyword.
        ("vue" | "svelte" | "astro" | "latex", "text") => Text,

        ("clojure" | "elixir", "source") => File,
        ("haskell", "haskell") => File,
        ("squirrel", "script") => File,
        ("delphi", "root") => File,
        _ => return None,
    })
}

/// Names that mean the same thing in every grammar that uses them.
pub(crate) fn common_category(native: &str) -> Category {
    use Category::*;
    match native {
        "async_function_def"
        | "async_arrow_function"
        | "func_literal"
        | "anonymous_function"
        | "anonymous_method_expression"
        | "local_function_statement"
        | "function_signature_item"
        | "singleton_method"
        | "method_signature"
        | "create_function"
        | "create_procedure" => FunctionDeclaration,

        "trait_definition"
        | "object_definition"
        | "enum_definition"
        | "struct_declaration"
        | "union_item"
        | "union_specifier"
        | "enum_specifier"
        | "abstract_class_declaration" => ClassDeclaration,

        "else_if_clause" | "elseif_clause" | "if_modifier" | "unless_modifier" => Conditional,
        "while_modifier" | "until_modifier" => Loop,
        "expression_switch_statement" | "type_switch_statement" => Switch,

        "break_statement" | "break_expression" => Break,
        "continue_statement" | "continue_expression" => Continue,
        "yield" | "yield_expression" | "yield_statement" => Yield,
        "await" | "await_expression" => Await,
        "catch_clause" | "except_clause" | "except_group_clause" => CatchClause,
        "finally_clause" => FinallyClause,
        "assert_statement" => Assertion,

        "scoped_call_expression"
        | "member_call_expression"
        | "nullsafe_member_call_expression"
        | "invokation_expression"
        | "explicit_constructor_invocation"
        | "constructor_invocation"
        // Scala's `new Foo(…)`.
        | "instance_expression" => Call,

        "augmented_assignment_expression"
        | "reference_assignment_expression"
        | "operator_assignment"
        | "init_declarator"
        | "val_definition"
        | "var_definition"
        | "const_item"
        | "static_item"
        | "data_declaration" => Assignment,

        "member_expression"
        | "field_expression"
        | "selector_expression"
        | "field_access"
        | "member_access_expression"
        | "nullsafe_member_access_expression"
        | "dot_index_expression"
        | "method_index_expression" => MemberAccess,
        "subscript_expression"
        | "index_expression"
        | "slice_expression"
        | "element_reference"
        | "array_access"
        | "element_access_expression"
        | "bracket_index_expression"
        | "array_element_expression"
        | "hash_element_expression" => IndexAccess,
        "cast_expression"
        | "type_cast_expression"
        | "as_expression"
        | "type_assertion"
        | "type_assertion_expression"
        | "type_conversion_expression" => Cast,

        "unary_op_expression"
        | "update_expression"
        | "inc_statement"
        | "dec_statement"
        | "reference_expression"
        | "pointer_expression"
        | "negated_command"
        | "expression_with_unary_operator" => UnaryOperation,
        "range_expression" | "arithmetic_expression" => BinaryOperation,

        "annotation" | "marker_annotation" | "decorator" | "attribute_item"
        | "inner_attribute_item" => Annotation,
        "comment" | "line_comment" | "block_comment" | "doc_comment" | "html_comment"
        | "extracted_comment" | "translator_comment" => Comment,

        "nil"
        | "null_literal"
        | "undefined"
        | "string_literal_single_quotes"
        | "concatenated_string"
        | "hex_integer_literal"
        | "rune_literal"
        | "regex"
        | "regex_literal"
        // The text inside a string's quotes. It collapses into the string in a normalised
        // tree, but it must never be mistaken for something a policy may disclose.
        | "string_fragment"
        | "string_content"
        | "offset_date_time"
        | "local_date_time"
        | "local_date"
        | "local_time" => Literal,

        "tuple_expression" | "array_expression" | "list_literal" | "json_string_array"
        | "initializer_list" | "array_initializer" => Sequence,
        "hash_literal_expression" | "anonymous_hash_expression" => Mapping,
        "keyed_element" | "hash_entry" | "initializer_pair" | "env_pair" | "label_pair" => {
            KeyValuePair
        }

        "self_parameter"
        | "keyword_parameter"
        | "splat_parameter"
        | "hash_splat_parameter"
        | "block_parameter"
        | "class_parameter"
        | "spread_parameter"
        | "variadic_parameter"
        | "variadic_parameter_declaration"
        | "super_formal_parameter" => ParameterDeclaration,

        "private_property_identifier" | "dotted_name" | "qualified_name" | "package_identifier"
        | "statement_identifier" => Identifier,
        "pointer_type"
        | "qualified_type"
        | "scoped_type_identifier"
        | "nested_type_identifier"
        | "stable_type_identifier"
        | "function_type"
        | "tuple_type"
        | "literal_type"
        | "object_type"
        | "intersection_type"
        | "compound_type"
        | "nullable_type"
        | "optional_type"
        | "map_type"
        | "channel_type"
        | "annotated_type"
        | "type_literal"
        | "type_descriptor"
        | "floating_point_type"
        | "void_type" => TypeReference,
        "import_header" | "extern_crate_declaration" | "namespace_use_declaration" => Import,

        "jsx_element"
        | "jsx_self_closing_element"
        | "jsx_fragment"
        | "jsx_component"
        | "style_element"
        | "script_element" => Element,
        "jsx_attribute" => Attribute,
        "jsx_text" => Text,

        "translation_unit"
        | "compilation_unit"
        | "chunk"
        | "stream"
        | "stylesheet"
        | "makefile"
        | "generic_file"
        | "gitignore_file"
        | "dax_file"
        | "m_file"
        | "ocaml_file"
        | "reasonml_file"
        | "postscript_file"
        | "sas_program"
        | "po_catalog"
        | "latex_document"
        | "asciidoc_document"
        | "graphql_document"
        | "vue_component"
        | "svelte_component"
        | "astro_component" => File,
        _ => Unknown,
    }
}

/// Where a node sits, for the few grammars where that decides what it is.
pub(crate) struct Place<'a, T> {
    parent: Option<&'a T>,
    /// Inside a Lisp quote: the code here is data and does not run.
    quoted: bool,
}

// Not derived: a derive would demand `T: Copy`, and only a reference to `T` is held.
impl<T> Clone for Place<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Place<'_, T> {}

impl<'a, T: SourceTree> Place<'a, T> {
    /// The place of the node normalisation starts from.
    pub(crate) fn root() -> Self {
        Self {
            parent: None,
            quoted: false,
        }
    }

    /// The place of the children of `node`, which itself sits here.
    pub(crate) fn inside(self, node: &'a T, language: &str) -> Self {
        let quoted = match (language, node.node_type()) {
            ("clojure", "quoting_lit") => true,
            // `~x` and `~@xs` step back out into code.
            ("clojure", "unquoting_lit" | "unquote_splicing_lit") => false,
            // `(quote x)` is what `'x` stands for.
            ("clojure", "list_lit") => self.quoted || head_word(node, "sym_lit") == Some("quote"),
            _ => self.quoted,
        };
        Self {
            parent: Some(node),
            quoted,
        }
    }
}

/// The category of a node, using its children and its place when the name alone is ambiguous.
pub(crate) fn category_in_tree<T: SourceTree>(
    node: &T,
    place: Place<'_, T>,
    language: &str,
) -> Category {
    let native = node.node_type();
    let has_child = |wanted: &[&str]| {
        node.children()
            .iter()
            .any(|child| wanted.contains(&child.node_type()))
    };
    match (language, native) {
        // `add x y = …` has a `match` for its right-hand side. `Int -> Int` has only types.
        ("haskell", "function") if !node.children().is_empty() && !has_child(&["match"]) => {
            Category::TypeReference
        }
        // `type T struct { … }` declares something with members; `type T int` renames a type.
        ("go", "type_spec") if has_child(&["struct_type", "interface_type"]) => {
            Category::ClassDeclaration
        }
        // `begin … end` handles an error only when it has a handler.
        ("ruby", "begin") if has_child(&["rescue", "ensure"]) => Category::TryBlock,
        ("sql", "statement") if has_child(&["select"]) => Category::Query,
        ("elixir", "call") => match head_word(node, "identifier") {
            Some(head) => categorize_with_head(native, language, head),
            None => categorize(native, language),
        },
        ("clojure", "list_lit") => clojure_list(node, place),
        // `- ` with nothing after it is a null, as in the JSON `[null]`.
        ("yaml", _) if is_empty_yaml_value(node) => Category::Literal,
        _ => categorize(native, language),
    }
}

/// The word a node starts with, when its first child is a `kind` leaf whose text is known.
fn head_word<'a, T: SourceTree>(node: &'a T, kind: &str) -> Option<&'a str> {
    node.children()
        .first()
        .filter(|first| first.node_type() == kind)
        .and_then(|first| first.token())
}

/// Everything in Clojure is a list: a definition, a branch, a call, or plain data.
fn clojure_list<T: SourceTree>(node: &T, place: Place<'_, T>) -> Category {
    // `'(a (b c))` is data all the way down, whatever its first words are.
    if place.quoted {
        return Category::Sequence;
    }
    let Some(head) = head_word(node, "sym_lit") else {
        return Category::Unknown;
    };
    // `(deftype T [] P (area [this] …))`: the inner list defines `area`, it does not call it.
    let owner = place
        .parent
        .filter(|p| p.node_type() == "list_lit")
        .and_then(|p| head_word(p, "sym_lit"));
    if matches!(
        owner,
        Some(
            "defprotocol"
                | "definterface"
                | "defrecord"
                | "deftype"
                | "reify"
                | "proxy"
                | "extend-type"
                | "extend-protocol"
        )
    ) {
        return Category::FunctionDeclaration;
    }
    match clojure_form(head) {
        Some(category) => category,
        // Forms that evaluate nothing by themselves and have no category of their own.
        None if matches!(
            head,
            "ns" | "let" | "let*" | "letfn" | "binding" | "do" | "recur" | "quote" | "declare"
        ) =>
        {
            Category::Unknown
        }
        None => Category::Call,
    }
}

/// Whether this node is a level the grammar needed and the meaning does not.
///
/// Its children take its place. Decided on the node, not only its type, because the same
/// type can be scaffolding in one place and content in another.
pub(crate) fn is_scaffolding<T: SourceTree>(node: &T, language: &str) -> bool {
    let native = node.node_type();
    let children = node.children().len();
    match (language, native) {
        // These share a wrapper's name but are the construct itself: a Terraform resource,
        // a Ruby module, a Pascal program.
        ("hcl" | "terraform" | "mfl", "block")
        | ("ruby" | "haskell", "module")
        | ("delphi", "program") => false,
        // The statement that owns a query's clauses.
        ("sql", "statement")
            if category_in_tree(node, Place::root(), language) == Category::Query =>
        {
            false
        }
        // A statement the parser did not break down. Collapsing it would delete it: there
        // is nothing inside to take its place.
        (_, "statement" | "expression_statement") => children > 0,
        ("yaml", _) if is_empty_yaml_value(node) => false,
        // YAML types a plain scalar with a child node (`plain_scalar > integer_scalar`).
        ("yaml", "plain_scalar") => children > 0,
        // PowerShell's grammar spells out operator precedence, so every value sits inside
        // about ten "operations" that operate on nothing.
        ("powershell", _) if is_powershell_precedence(native) => children == 1,
        // `#[derive(…)]` wraps exactly one `attribute`.
        ("rust", "attribute_item" | "inner_attribute_item") => children == 1,
        // Terraform wraps every value: `expression > literal_value > string_lit`.
        ("hcl" | "terraform", "expression" | "literal_value" | "collection_value")
        | ("hcl" | "terraform", "operation" | "template_expr") => children == 1,
        // `(a)` means `a`.
        (_, "parenthesized_expression") => children == 1,
        _ => crate::is_wrapper_type(native),
    }
}

/// A YAML value wrapper with no value in it. Collapsing one would delete a list entry and
/// move every later entry up.
fn is_empty_yaml_value<T: SourceTree>(node: &T) -> bool {
    node.children().is_empty()
        && matches!(
            node.node_type(),
            "block_sequence_item" | "flow_sequence_item" | "flow_node" | "block_node"
        )
}

fn is_powershell_precedence(native: &str) -> bool {
    matches!(
        native,
        "pipeline"
            | "pipeline_chain"
            | "logical_expression"
            | "bitwise_expression"
            | "comparison_expression"
            | "additive_expression"
            | "multiplicative_expression"
            | "format_expression"
            | "range_expression"
            | "array_literal_expression"
            | "unary_expression"
            | "argument_expression"
            | "logical_argument_expression"
            | "bitwise_argument_expression"
            | "comparison_argument_expression"
            | "additive_argument_expression"
            | "multiplicative_argument_expression"
            | "format_argument_expression"
            | "range_argument_expression"
    )
}

/// The roles a node's type proves, given what the node turned out to be.
///
/// [`roles_for_native`](crate::roles_for_native()) sees the name alone, so it calls Rust's
/// `where T: Bound` a filtering clause and Lua's nameless `function() … end` a declaration.
pub(crate) fn roles_in_language(native: &str, language: &str, category: Category) -> Vec<Role> {
    match (language, native) {
        ("lua" | "r", "function_definition") => return vec![Role::Anonymous],
        ("elixir", "call") if category == Category::FunctionDeclaration => {
            return vec![Role::Declaration]
        }
        ("sql", "select") => return vec![Role::Projection],
        ("sql", "from") => return vec![Role::Source],
        ("sql", "where" | "having") => return vec![Role::Filtering],
        ("sql", "join") => return vec![Role::Joining],
        ("sql", "group_by") => return vec![Role::Grouping],
        ("sql", "order_by" | "limit") => return vec![Role::Ordering],
        ("ruby", "unless") => return vec![Role::Negated],
        _ => {}
    }
    let mut roles = crate::roles_for_native(native);
    if category != Category::Clause {
        roles.retain(|role| !is_clause_role(*role));
    }
    roles
}

fn is_clause_role(role: Role) -> bool {
    matches!(
        role,
        Role::Projection
            | Role::Source
            | Role::Filtering
            | Role::Joining
            | Role::Grouping
            | Role::Ordering
    )
}

/// Clojure forms whose first word fixes their meaning, as `def` does in Elixir.
pub(crate) fn clojure_form(head: &str) -> Option<Category> {
    use Category::*;
    Some(match head {
        "defn" | "defn-" | "defmacro" | "defmethod" | "fn" | "fn*" => FunctionDeclaration,
        "defprotocol" | "defrecord" | "deftype" | "definterface" => ClassDeclaration,
        "def" | "defonce" | "set!" => Assignment,
        "if" | "if-not" | "if-let" | "if-some" | "when" | "when-not" | "when-let" | "when-some"
        | "cond" => Conditional,
        "case" | "condp" => Switch,
        "loop" | "for" | "doseq" | "dotimes" | "while" => Loop,
        "try" => TryBlock,
        "catch" => CatchClause,
        "finally" => FinallyClause,
        "throw" => Throw,
        "import" | "require" | "use" => Import,
        "and" | "or" => LogicalOperation,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every name was seen in the released parser's output for the language given, in the
    /// audit of 29 December 2026. The most frequent of each kind are listed.
    #[test]
    fn frequent_names_from_real_files_are_mapped() {
        use Category::*;
        let cases: &[(Category, &[(&str, &str)])] = &[
            (
                MemberAccess,
                &[
                    ("typescript", "member_expression"),
                    ("scala", "field_expression"),
                    ("go", "selector_expression"),
                    ("java", "field_access"),
                    ("csharp", "member_access_expression"),
                    ("lua", "dot_index_expression"),
                    ("powershell", "member_access"),
                    ("hcl", "get_attr"),
                ],
            ),
            (
                IndexAccess,
                &[
                    ("c", "subscript_expression"),
                    ("go", "index_expression"),
                    ("go", "slice_expression"),
                    ("ruby", "element_reference"),
                    ("java", "array_access"),
                    ("python", "subscript"),
                ],
            ),
            (
                Cast,
                &[("c", "cast_expression"), ("typescript", "as_expression")],
            ),
            (
                Annotation,
                &[("java", "marker_annotation"), ("python", "decorator")],
            ),
            (
                FunctionDeclaration,
                &[
                    ("python", "async_function_def"),
                    ("go", "func_literal"),
                    ("ruby", "singleton_method"),
                    ("javascript", "async_arrow_function"),
                    ("sql", "create_function"),
                    ("cmake", "macro_def"),
                    ("delphi", "defProc"),
                    ("clojure", "anon_fn_lit"),
                ],
            ),
            (
                ClassDeclaration,
                &[
                    ("scala", "trait_definition"),
                    ("ruby", "class"),
                    ("proto", "enum"),
                    ("vbnet", "module_statement"),
                ],
            ),
            (
                Conditional,
                &[
                    ("ruby", "if"),
                    ("ruby", "unless_modifier"),
                    ("cmake", "if_condition"),
                    ("make", "conditional"),
                ],
            ),
            (
                Loop,
                &[("cmake", "foreach_loop"), ("scss", "each_statement")],
            ),
            (
                Switch,
                &[("go", "expression_switch_statement"), ("ruby", "case")],
            ),
            (Await, &[("rust", "await_expression"), ("python", "await")]),
            (Yield, &[("ruby", "yield")]),
            (
                Break,
                &[("c", "break_statement"), ("rust", "break_expression")],
            ),
            (Continue, &[("go", "continue_statement"), ("ruby", "next")]),
            (
                CatchClause,
                &[("java", "catch_clause"), ("python", "except_clause")],
            ),
            (FinallyClause, &[("java", "finally_clause")]),
            (Assertion, &[("python", "assert_statement")]),
            (
                Comment,
                &[("gitignore", "comment"), ("po", "extracted_comment")],
            ),
            (ResourceBlock, &[("puppet", "resource_declaration")]),
            (
                Call,
                &[
                    ("scala", "instance_expression"),
                    ("sql", "invocation"),
                    ("php", "scoped_call_expression"),
                ],
            ),
            (
                Assignment,
                &[("c", "init_declarator"), ("kotlin", "property_declaration")],
            ),
            (
                KeyValuePair,
                &[
                    ("vue", "property"),
                    ("adf", "string_field"),
                    ("hcl", "object_elem"),
                    ("powershell", "hash_entry"),
                    ("dockerfile", "env_pair"),
                ],
            ),
            (Mapping, &[("clojure", "map_lit"), ("python", "dictionary")]),
            (
                Sequence,
                &[
                    ("python", "list"),
                    ("python", "tuple"),
                    ("markdown", "list"),
                    ("rust", "tuple_expression"),
                ],
            ),
            (
                Literal,
                &[
                    ("bash", "word"),
                    ("clojure", "kwd_lit"),
                    ("dart", "string_literal_single_quotes"),
                    ("go", "nil"),
                    ("javascript", "string_fragment"),
                    ("po", "msgid"),
                ],
            ),
            (
                Identifier,
                &[
                    ("ruby", "constant"),
                    ("bash", "simple_expansion"),
                    ("sql", "object_reference"),
                    ("python", "dotted_name"),
                    ("php", "name"),
                ],
            ),
            (
                TypeReference,
                &[
                    ("proto", "type"),
                    ("haskell", "name"),
                    ("scala", "function_type"),
                    ("go", "pointer_type"),
                    ("rust", "scoped_type_identifier"),
                ],
            ),
            (
                ParameterDeclaration,
                &[
                    ("sql", "function_argument"),
                    ("scala", "class_parameter"),
                    ("rust", "self_parameter"),
                ],
            ),
            (
                UnaryOperation,
                &[
                    ("c", "pointer_expression"),
                    ("rust", "reference_expression"),
                    ("java", "update_expression"),
                ],
            ),
            (LogicalOperation, &[("bash", "list")]),
            (
                Element,
                &[("tsx", "jsx_element"), ("html", "style_element")],
            ),
            (Import, &[("kotlin", "import_header"), ("latex", "package")]),
            (
                File,
                &[
                    ("c", "translation_unit"),
                    ("css", "stylesheet"),
                    ("haskell", "haskell"),
                    ("vue", "vue_component"),
                ],
            ),
        ];
        let mut wrong = Vec::new();
        for (want, names) in cases {
            for (language, native) in *names {
                let got = categorize(native, language);
                if got != *want {
                    wrong.push(format!("{language} {native}: {got:?}, want {want:?}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// A short name mapped for one grammar must not follow into another.
    #[test]
    fn a_language_name_stays_in_its_language() {
        for (language, native) in [
            ("bash", "if"),
            ("sql", "list"),
            ("python", "property"),
            ("javascript", "word"),
            ("java", "name"),
            ("haskell", "select"),
            ("ocaml", "type"),
            ("sql", "text"),
        ] {
            assert_eq!(
                categorize(native, language),
                Category::Unknown,
                "{language} {native}"
            );
        }
    }

    #[test]
    fn a_nameless_function_does_not_claim_to_declare_a_name() {
        let roles =
            |native, language| roles_in_language(native, language, categorize(native, language));
        assert_eq!(roles("function_definition", "lua"), [Role::Anonymous]);
        assert_eq!(roles("function_definition", "python"), [Role::Declaration]);
        assert!(roles("where_clause", "rust").is_empty());
        assert_eq!(roles("where_clause", "tsql"), [Role::Filtering]);
    }
}
