//! TypeScript declarations (`typescript` and `tsx`).

use super::source::{find, inside, matching, split, Item, Node, TokenKind};
use super::{
    Annotation, Collector, Declaration, DeclarationKind as Kind, Field, Modifier, Visibility,
};
use std::collections::BTreeSet;

const FUNCTION_LITERALS: &[&str] = &[
    "arrow_function",
    "async_arrow_function",
    "function_expression",
    "function",
    "async_function",
    "async_function_expression",
    "generator_function",
    "async_generator_function",
];
const RESULT_TYPES: &[&str] = &[
    "type_annotation",
    "type_predicate_annotation",
    "asserts_annotation",
];
const BLOCK: &[&str] = &["statement_block"];
const TYPE_BODIES: &[&str] = &["class_body", "interface_body", "object_type", "enum_body"];

/// A list of statements and what being in it means.
struct Block {
    owner: usize,
    /// Whether a variable here belongs to the file or namespace rather than to a function.
    module_level: bool,
    /// Access of a declaration that is not exported.
    unexported: Visibility,
    /// Names exported by a statement of their own: `export { a }`, `export default a`.
    exported: BTreeSet<String>,
}

/// What an `export`, `declare` or decorator adds to the declaration it wraps.
#[derive(Default)]
struct Wrapper {
    start: Option<usize>,
    modifiers: Vec<Modifier>,
    annotations: Vec<Annotation>,
    /// The parser could not read what comes before the member, which may be a decorator.
    unreadable: bool,
}

pub(super) fn read(out: &mut Collector, root: &Node) {
    let is_module = root
        .children
        .iter()
        .any(|c| matches!(c.kind, "import_statement" | "export_statement"));
    let block = Block {
        owner: 0,
        module_level: true,
        // The top level of a script is global, and nothing in the file says who uses it.
        unexported: if is_module {
            Visibility::Private
        } else {
            Visibility::Unknown
        },
        exported: exported_names(out, root),
    };
    statements(out, root, &block);
}

fn exported_names(out: &Collector, node: &Node) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for child in node
        .children
        .iter()
        .filter(|c| c.kind == "export_statement")
    {
        let items = out.reader.items(child, &["export_clause"]);
        if items.iter().any(|i| i.word() == Some("from")) {
            continue;
        }
        if let Some(open) = items.iter().position(|i| i.is("{")) {
            for part in split(&items[open + 1..], ",") {
                // `a`, `a as b`, `type A`, or `type as b` for something named `type`.
                let words: Vec<_> = part
                    .iter()
                    .flat_map(|item| out.reader.tokens(item.start(), item.end()))
                    .map(|token| token.text)
                    .collect();
                let name = match words.as_slice() {
                    ["type", name, ..] if *name != "as" && *name != "}" => name,
                    [name, ..] => name,
                    [] => continue,
                };
                names.insert((*name).to_owned());
            }
        } else if let [_, assign, name, ..] = items.as_slice() {
            // `export default name;` and `export = name;`
            let plain = items.get(3).is_none_or(|i| i.is(";"));
            if plain && (assign.word() == Some("default") || assign.is("=")) {
                names.extend(name.word().map(str::to_owned));
            }
        }
    }
    names
}

fn statements(out: &mut Collector, node: &Node, block: &Block) {
    for child in &node.children {
        statement(out, child, block, Wrapper::default());
    }
}

/// Declarations inside a function body or an expression.
fn nested(out: &mut Collector, node: &Node, owner: usize) {
    let block = Block {
        owner,
        module_level: false,
        unexported: Visibility::Unknown,
        exported: BTreeSet::new(),
    };
    statements(out, node, &block);
}

fn statement(out: &mut Collector, node: &Node, block: &Block, mut wrapper: Wrapper) {
    match node.kind {
        "export_statement" | "ambient_declaration" => {
            wrapper.start.get_or_insert(node.start);
            for item in out.reader.items(node, &[]) {
                match item {
                    Item::Node(n) if n.kind == "decorator" => {
                        wrapper.annotations.push(out.reader.annotation(n));
                    }
                    Item::Node(n) if n.kind == "statement_block" => {
                        global(out, node, n, block, wrapper);
                        return;
                    }
                    Item::Node(n) => {
                        statement(out, n, block, std::mem::take(&mut wrapper));
                    }
                    Item::Token(t) => match t.text {
                        "export" => wrapper.modifiers.push(Modifier::Export),
                        "default" => wrapper.modifiers.push(Modifier::Default),
                        "declare" => wrapper.modifiers.push(Modifier::Declare),
                        _ => {}
                    },
                }
            }
        }
        "class_declaration" | "abstract_class_declaration" => class(out, node, block, wrapper),
        "class" => class(out, node, block, wrapper),
        "interface_declaration" => interface(out, node, block, wrapper),
        "enum_declaration" => enumeration(out, node, block, wrapper),
        "type_alias_declaration" => type_alias(out, node, block, wrapper),
        "module" | "internal_module" => namespace(out, node, block, wrapper),
        "function_declaration"
        | "async_function_declaration"
        | "generator_function_declaration"
        | "async_generator_function_declaration"
        | "function_signature" => function_declaration(out, node, block, wrapper),
        // `export default function () {}` has the node type of an expression.
        kind if FUNCTION_LITERALS.contains(&kind)
            && wrapper.modifiers.contains(&Modifier::Default)
            && !kind.contains("arrow") =>
        {
            function_declaration(out, node, block, wrapper);
        }
        "lexical_declaration" | "variable_declaration" if block.module_level => {
            variables(out, node, block, wrapper);
        }
        // A namespace arrives inside an expression statement, still at module level.
        "expression_statement" => {
            for child in &node.children {
                if child.kind == "internal_module" {
                    statement(out, child, block, Wrapper::default());
                } else {
                    nested(out, node, block.owner);
                    return;
                }
            }
        }
        _ => nested(out, node, block.owner),
    }
}

/// Start a declaration, with what its wrappers say about it.
fn begin(out: &Collector, node: &Node, kind: Kind, block: &Block, wrapper: Wrapper) -> Declaration {
    let start = wrapper.start.unwrap_or(node.start);
    let mut declaration = out.declare(kind, start, node.end);
    declaration.visibility = if wrapper.modifiers.contains(&Modifier::Export) {
        Visibility::Public
    } else {
        block.unexported
    };
    declaration.modifiers = wrapper.modifiers;
    declaration.annotations = wrapper.annotations;
    declaration
}

/// A statement of its own may export the name, so this needs the name to be set.
fn exported_by_name(declaration: &mut Declaration, block: &Block) {
    if declaration
        .name
        .as_ref()
        .is_some_and(|name| block.exported.contains(name))
    {
        declaration.visibility = Visibility::Public;
    }
}

fn global(out: &mut Collector, node: &Node, body: &Node, block: &Block, wrapper: Wrapper) {
    let mut module = begin(out, node, Kind::Module, block, wrapper);
    // It adds to the global scope, so it is not private to the file that writes it.
    module.visibility = Visibility::Unknown;
    let items = out.reader.items(node, &[]);
    if let Some(name) = items.iter().find(|i| i.word() == Some("global")) {
        out.reader.set_name(&mut module, name);
    }
    module.body = Some(out.reader.position(body.start, body.end));
    let owner = out.push(module, block.owner);
    ambient_block(out, body, owner);
}

/// In `declare global` and `declare module` everything is exported unless the block says
/// otherwise, which depends on more than the declaration, so access stays unknown.
fn ambient_block(out: &mut Collector, body: &Node, owner: usize) {
    let block = Block {
        owner,
        module_level: true,
        unexported: Visibility::Unknown,
        exported: exported_names(out, body),
    };
    statements(out, body, &block);
}

fn namespace(out: &mut Collector, node: &Node, block: &Block, wrapper: Wrapper) {
    let ambient = wrapper.modifiers.contains(&Modifier::Declare);
    let mut module = begin(out, node, Kind::Module, block, wrapper);
    let items = out.reader.items(node, &[]);
    let body = items
        .iter()
        .position(|i| i.is_kind(BLOCK) || i.is("{"))
        .unwrap_or(items.len());
    // Everything between `namespace` or `module` and the body: `N`, `N.M` or `"name"`.
    if let [first, .., last] | [first @ last] = &items[1.min(body)..body] {
        if body == 2 {
            out.reader.set_name(&mut module, first);
        } else {
            module.name = Some(out.reader.normalised(first.start(), last.end()));
            module.name_position = Some(out.reader.position(first.start(), last.end()));
        }
    }
    exported_by_name(&mut module, block);
    // `declare module "name"` describes a module that other files import.
    let quoted = |i: &Item| {
        let tokens = out.reader.tokens(i.start(), i.end());
        tokens.first().is_some_and(|t| t.kind == TokenKind::String)
    };
    if items.get(1).is_some_and(quoted) {
        module.visibility = Visibility::Unknown;
    }
    module.body = out.reader.body(&items, BLOCK);
    let owner = out.push(module, block.owner);
    let Some(Item::Node(body)) = items.get(body) else {
        return;
    };
    if ambient {
        ambient_block(out, body, owner);
    } else {
        let inner = Block {
            owner,
            module_level: true,
            unexported: Visibility::Private,
            exported: exported_names(out, body),
        };
        statements(out, body, &inner);
    }
}

fn type_parameters(out: &Collector, declaration: &mut Declaration, items: &[Item]) {
    if let Some(n) = items
        .iter()
        .filter_map(Item::node)
        .find(|n| n.kind == "type_parameters")
    {
        let inner = out.reader.items(n, &[]);
        declaration.type_parameters = out.reader.type_refs(inside(&inner));
    }
}

/// Set the name to the item after `keyword`, unless that already belongs to the next part.
fn name_after(out: &Collector, declaration: &mut Declaration, items: &[Item], keyword: &str) {
    let at = items.iter().position(|i| i.word() == Some(keyword));
    if let Some(name) = at.and_then(|at| items.get(at + 1)) {
        if name
            .word()
            .is_some_and(|w| !matches!(w, "extends" | "implements"))
        {
            out.reader.set_name(declaration, name);
        }
    }
}

/// The types after `extends` and `implements`, up to the body.
fn supertypes(out: &Collector, items: &[Item]) -> Vec<super::TypeRef> {
    let mut found = Vec::new();
    let mut from = None;
    for (i, item) in items.iter().enumerate() {
        let ends = item.is_kind(TYPE_BODIES) || item.is("{");
        if ends || matches!(item.word(), Some("extends" | "implements")) {
            if let Some(from) = from {
                found.extend(out.reader.type_refs(&items[from..i]));
            }
            if ends {
                break;
            }
            from = Some(i + 1);
        }
    }
    found
}

fn class(out: &mut Collector, node: &Node, block: &Block, wrapper: Wrapper) {
    const HERITAGE: &[&str] = &["class_heritage", "extends_clause", "implements_clause"];
    let mut class = begin(out, node, Kind::Class, block, wrapper);
    let items = out.reader.items(node, HERITAGE);
    for item in &items {
        match item {
            Item::Node(n) if n.kind == "decorator" => {
                class.annotations.push(out.reader.annotation(n));
            }
            Item::Token(t) if t.text == "abstract" => class.modifiers.push(Modifier::Abstract),
            Item::Token(t) if t.text == "class" => break,
            _ => {}
        }
    }
    name_after(out, &mut class, &items, "class");
    exported_by_name(&mut class, block);
    type_parameters(out, &mut class, &items);
    class.supertypes = supertypes(out, &items);
    class.body = out.reader.body(&items, TYPE_BODIES);
    let owner = out.push(class, block.owner);
    let mut has_body = false;
    for child in &node.children {
        if child.kind == "class_body" {
            has_body = true;
            let members = out.reader.items(child, &[]);
            class_body(out, inside(&members), owner);
        } else {
            nested(out, child, owner);
        }
    }
    // Nothing in the body was worth keeping, but `log = noop;` is still a field.
    if let (false, Some(open)) = (has_body, items.iter().position(|i| i.is("{"))) {
        class_body(out, &items[open + 1..matching(&items, open)], owner);
    }
}

fn class_body(out: &mut Collector, items: &[Item], owner: usize) {
    let mut wrapper = Wrapper::default();
    let mut at = 0;
    while let Some(item) = items.get(at) {
        at += 1;
        match item {
            Item::Node(n) => match n.kind {
                "decorator" => {
                    wrapper.start.get_or_insert(n.start);
                    wrapper.annotations.push(out.reader.annotation(n));
                }
                "public_field_definition" | "field_definition" => {
                    let parts = out.reader.items(n, &[]);
                    field(out, &parts, owner, std::mem::take(&mut wrapper), None);
                    nested(out, n, out.items.len() - 1);
                }
                "method_definition"
                | "async_method_definition"
                | "method_signature"
                | "abstract_method_signature" => {
                    method(out, n, owner, std::mem::take(&mut wrapper));
                }
                "ERROR" => {
                    wrapper.unreadable = true;
                    nested(out, n, owner);
                }
                _ => {
                    wrapper = Wrapper::default();
                    nested(out, n, owner);
                }
            },
            token if token.is(";") => wrapper = Wrapper::default(),
            _ => {
                // A field the parser dropped, because neither a type nor a value worth
                // keeping is written on it. It runs to the `;` or the end of the line.
                let start = at - 1;
                while let Some(next) = items.get(at) {
                    let previous = &items[at - 1];
                    let new_line = out.reader.starts_line(previous.end(), next.start());
                    if next.is(";") || next.node().is_some() || (new_line && ends(previous, next)) {
                        break;
                    }
                    at += 1;
                }
                field(
                    out,
                    &items[start..at],
                    owner,
                    std::mem::take(&mut wrapper),
                    None,
                );
            }
        }
    }
}

/// Whether a line break between two items ends a field. An operator on either side continues
/// it. A modifier does not: `async` alone on its line is a field, and the parser agrees.
fn ends(previous: &Item, next: &Item) -> bool {
    let continues = |item: &Item| {
        matches!(item, Item::Token(t) if t.kind == TokenKind::Punctuation
            && !matches!(t.text, ")" | "]" | "}" | "[" | "!" | "?"))
    };
    !continues(previous) && !continues(next)
}

enum Word {
    Access(Visibility),
    Modifier(Modifier),
}

fn member_modifier(word: &str) -> Option<Word> {
    Some(match word {
        "public" => Word::Access(Visibility::Public),
        "protected" => Word::Access(Visibility::Protected),
        "private" => Word::Access(Visibility::Private),
        "abstract" => Word::Modifier(Modifier::Abstract),
        "accessor" => Word::Modifier(Modifier::Accessor),
        "async" => Word::Modifier(Modifier::Async),
        "declare" => Word::Modifier(Modifier::Declare),
        "get" => Word::Modifier(Modifier::Getter),
        "override" => Word::Modifier(Modifier::Override),
        "readonly" => Word::Modifier(Modifier::Readonly),
        "set" => Word::Modifier(Modifier::Setter),
        "static" => Word::Modifier(Modifier::Static),
        _ => return None,
    })
}

/// Read `modifiers name` and return the index after the name.
///
/// Every modifier is also a legal name, so the name is the last item before whatever ends it.
fn member_name(out: &Collector, member: &mut Declaration, items: &[Item]) -> usize {
    let end = items
        .iter()
        .position(|i| {
            i.is_kind(RESULT_TYPES)
                || i.is_kind(&["type_parameters", "formal_parameters"])
                || ["?", "!", "=", ":", ";", "(", "<"].iter().any(|p| i.is(p))
        })
        .unwrap_or(items.len());
    // A computed name that was dropped: `[key]`.
    let computed = items[..end].iter().position(|i| i.is("["));
    let name = computed.unwrap_or(end.saturating_sub(1));
    for item in &items[..name] {
        match item {
            Item::Node(n) if n.kind == "decorator" => {
                member.annotations.push(out.reader.annotation(n));
            }
            Item::Token(t) if t.text == "*" => member.modifiers.push(Modifier::Generator),
            Item::Token(t) => match member_modifier(t.text) {
                Some(Word::Access(access)) => member.visibility = access,
                Some(Word::Modifier(modifier)) => member.modifiers.push(modifier),
                None => member.forget(Field::Modifiers),
            },
            Item::Node(_) => {}
        }
    }
    if let (Some(_), Some(first)) = (computed, items.get(name)) {
        let last = &items[end - 1];
        member.name = Some(out.reader.normalised(first.start(), last.end()));
        member.name_position = Some(out.reader.position(first.start(), last.end()));
    } else if name < end {
        out.reader.set_name(member, &items[name]);
    }
    if member.name.as_ref().is_some_and(|n| n.starts_with('#')) {
        member.visibility = Visibility::Private;
    }
    let mut at = end;
    while let Some(item) = items.get(at) {
        if item.is("?") {
            member.modifiers.push(Modifier::Optional);
        } else if item.is("!") {
            member.modifiers.push(Modifier::Definite);
        } else {
            break;
        }
        at += 1;
    }
    at
}

/// The type after a `:`, up to `=` or the end.
fn written_type(out: &Collector, items: &[Item]) -> Option<super::TypeRef> {
    match items.first()? {
        Item::Node(n) if RESULT_TYPES.contains(&n.kind) => {
            let inner = out.reader.items(n, &[]);
            out.reader.type_ref(inner.get(1..)?)
        }
        colon if colon.is(":") => {
            let end = find(items, "=").or(find(items, ";")).unwrap_or(items.len());
            out.reader.type_ref(&items[1..end])
        }
        _ => None,
    }
}

/// A field from its parts. `position` is given for a parameter that is also a field.
fn field(
    out: &mut Collector,
    items: &[Item],
    owner: usize,
    wrapper: Wrapper,
    position: Option<super::Position>,
) {
    let (Some(first), Some(last)) = (items.first(), items.last()) else {
        return;
    };
    let start = wrapper.start.unwrap_or(first.start());
    let mut field = out.declare(Kind::Field, start, last.end());
    field.visibility = Visibility::Public;
    field.annotations = wrapper.annotations;
    if wrapper.unreadable {
        field.forget(Field::Annotations);
    }
    let at = member_name(out, &mut field, items);
    let rest = &items[at..];
    field.ty = written_type(out, rest);
    if let Some(equals) = find(rest, "=") {
        field.function = function_literal(out, &rest[equals + 1..]);
    }
    if let Some(position) = position {
        field.position = position;
    }
    out.push(field, owner);
}

fn method(out: &mut Collector, node: &Node, owner: usize, wrapper: Wrapper) {
    let start = wrapper.start.unwrap_or(node.start);
    let mut method = out.declare(Kind::Method, start, node.end);
    method.visibility = Visibility::Public;
    method.annotations = wrapper.annotations;
    if wrapper.unreadable {
        method.forget(Field::Annotations);
    }
    let items = out.reader.items(node, &[]);
    let at = member_name(out, &mut method, &items);
    let in_class = out.items[owner].kind == Kind::Class;
    if in_class && method.name.as_deref() == Some("constructor") {
        method.kind = Kind::Constructor;
        // A constructor cannot be given a result type.
        method.forget(Field::Type);
    }
    signature(out, &mut method, &items[at..]);
    let constructor = method.kind == Kind::Constructor;
    let index = out.push(method, owner);
    if constructor {
        parameter_properties(out, node, owner);
    }
    for child in &node.children {
        nested(out, child, index);
    }
}

/// `constructor(private x: T)` declares the field `x` as well as the parameter.
fn parameter_properties(out: &mut Collector, node: &Node, owner: usize) {
    let lists = node
        .children
        .iter()
        .filter(|c| c.kind == "formal_parameters");
    for parameter in lists.flat_map(|l| &l.children) {
        let items = out.reader.items(parameter, &[]);
        let header = items
            .iter()
            .position(|i| i.is_kind(RESULT_TYPES) || ["?", "=", ":"].iter().any(|p| i.is(p)))
            .unwrap_or(items.len());
        let words: Vec<_> = items[..header].iter().filter_map(Item::word).collect();
        let property = words.len() > 1
            && words[..words.len() - 1].iter().any(|w| {
                matches!(
                    *w,
                    "public" | "private" | "protected" | "readonly" | "override"
                )
            });
        if property {
            let position = out.reader.position(parameter.start, parameter.end);
            field(out, &items, owner, Wrapper::default(), Some(position));
        }
    }
}

/// Type parameters, parameters, result type and body of anything callable.
fn signature(out: &Collector, callable: &mut Declaration, items: &[Item]) {
    type_parameters(out, callable, items);
    let list = items.iter().position(|i| i.is_kind(&["formal_parameters"]));
    let Some(list) = list else { return };
    if let Item::Node(n) = items[list] {
        callable.parameters = parameters(out, n);
    }
    let after = &items[list + 1..];
    let body = after
        .iter()
        .position(|i| i.is_kind(BLOCK) || i.is("{") || i.is("=>") || i.is(";"))
        .unwrap_or(after.len());
    if callable.knows(Field::Type) {
        callable.ty = written_type(out, &after[..body]);
    }
    if !after.get(body).is_some_and(|i| i.is("=>")) {
        callable.body = out.reader.body(&after[body..], BLOCK);
    }
}

fn parameters(out: &Collector, node: &Node) -> Vec<Declaration> {
    node.children
        .iter()
        .filter(|c| matches!(c.kind, "required_parameter" | "optional_parameter"))
        .map(|c| parameter(out, c))
        .collect()
}

fn parameter(out: &Collector, node: &Node) -> Declaration {
    let mut parameter = out.declare(Kind::Parameter, node.start, node.end);
    let items = out.reader.items(node, &["rest_pattern"]);
    let end = items
        .iter()
        .position(|i| i.is_kind(RESULT_TYPES) || ["?", "=", ":"].iter().any(|p| i.is(p)))
        .unwrap_or(items.len());
    if let Some((last, before)) = items[..end].split_last() {
        for item in before {
            match item {
                Item::Node(n) if n.kind == "decorator" => {
                    parameter.annotations.push(out.reader.annotation(n));
                }
                item if item.is("...") => parameter.modifiers.push(Modifier::Variadic),
                item => match item.word().and_then(member_modifier) {
                    Some(Word::Access(access)) => parameter.visibility = access,
                    Some(Word::Modifier(modifier)) => parameter.modifiers.push(modifier),
                    None => {}
                },
            }
        }
        // A destructured parameter has no single name.
        if last.word().is_some() {
            out.reader.set_name(&mut parameter, last);
        }
    }
    let mut rest = &items[end..];
    if rest.first().is_some_and(|i| i.is("?")) {
        parameter.modifiers.push(Modifier::Optional);
        rest = &rest[1..];
    }
    if find(rest, "=").is_some() {
        parameter.modifiers.push(Modifier::Defaulted);
    }
    parameter.ty = written_type(out, rest);
    parameter.finish();
    parameter
}

fn function_declaration(out: &mut Collector, node: &Node, block: &Block, wrapper: Wrapper) {
    let mut function = begin(out, node, Kind::Function, block, wrapper);
    let items = out.reader.items(node, &[]);
    let list = items
        .iter()
        .position(|i| i.is_kind(&["formal_parameters", "type_parameters"]))
        .unwrap_or(items.len());
    function_words(out, &mut function, &items[..list]);
    exported_by_name(&mut function, block);
    signature(out, &mut function, &items);
    let owner = out.push(function, block.owner);
    for child in &node.children {
        nested(out, child, owner);
    }
}

/// `async function* name`, where the name is optional.
fn function_words(out: &Collector, function: &mut Declaration, items: &[Item]) {
    for item in items {
        match item.word() {
            Some("async") if function.name.is_none() => function.modifiers.push(Modifier::Async),
            Some("function") => {}
            Some(_) => out.reader.set_name(function, item),
            None if item.is("*") => function.modifiers.push(Modifier::Generator),
            None => {}
        }
    }
}

/// The function that `value` is, if it is one and nothing else.
fn function_literal(out: &Collector, value: &[Item]) -> Option<Box<Declaration>> {
    let node = value.first()?.node()?;
    let alone = value.get(1).is_none_or(|i| i.is(";"));
    if !alone || !FUNCTION_LITERALS.contains(&node.kind) {
        return None;
    }
    let mut function = out.declare(Kind::Function, node.start, node.end);
    let items = out.reader.items(node, &[]);
    if let Some(arrow) = find(&items, "=>") {
        if items[0].word() == Some("async") && arrow > 1 {
            function.modifiers.push(Modifier::Async);
        }
        // `x => x` has one plain parameter and no list.
        let listed = items[..arrow]
            .iter()
            .any(|i| i.is_kind(&["formal_parameters"]));
        if let Some(name) = items[..arrow]
            .last()
            .filter(|i| !listed && i.word().is_some())
        {
            let mut parameter = out.declare(Kind::Parameter, name.start(), name.end());
            out.reader.set_name(&mut parameter, name);
            parameter.finish();
            function.parameters.push(parameter);
        }
        signature(out, &mut function, &items[..arrow]);
        if let [first, .., last] | [first @ last] = &items[arrow + 1..] {
            function.body = Some(out.reader.position(first.start(), last.end()));
        }
    } else {
        let list = items
            .iter()
            .position(|i| i.is_kind(&["formal_parameters", "type_parameters"]))
            .unwrap_or(items.len());
        function_words(out, &mut function, &items[..list]);
        signature(out, &mut function, &items);
    }
    function.finish();
    Some(Box::new(function))
}

fn interface(out: &mut Collector, node: &Node, block: &Block, wrapper: Wrapper) {
    let mut interface = begin(out, node, Kind::Interface, block, wrapper);
    let items = out
        .reader
        .items(node, &["extends_type_clause", "extends_clause"]);
    name_after(out, &mut interface, &items, "interface");
    exported_by_name(&mut interface, block);
    type_parameters(out, &mut interface, &items);
    interface.supertypes = supertypes(out, &items);
    interface.body = out.reader.body(&items, TYPE_BODIES);
    let owner = out.push(interface, block.owner);
    let bodies = node
        .children
        .iter()
        .filter(|c| TYPE_BODIES.contains(&c.kind));
    for member in bodies.flat_map(|b| &b.children) {
        match member.kind {
            "property_signature" => {
                let parts = out.reader.items(member, &[]);
                field(out, &parts, owner, Wrapper::default(), None);
            }
            "method_signature" => method(out, member, owner, Wrapper::default()),
            // Call, construct and index signatures declare no name.
            _ => {}
        }
    }
}

fn enumeration(out: &mut Collector, node: &Node, block: &Block, wrapper: Wrapper) {
    let mut declaration = begin(out, node, Kind::Enum, block, wrapper);
    let items = out.reader.items(node, &[]);
    if items.first().and_then(Item::word) == Some("const") {
        declaration.modifiers.push(Modifier::Const);
    }
    name_after(out, &mut declaration, &items, "enum");
    exported_by_name(&mut declaration, block);
    declaration.body = out.reader.body(&items, TYPE_BODIES);
    let open = items.iter().position(|i| i.is("{"));
    let owner = out.push(declaration, block.owner);
    let body = items.iter().find(|i| i.is_kind(&["enum_body"]));
    let members = match (body, open) {
        (Some(Item::Node(n)), _) => out.reader.items(n, &["enum_assignment"]),
        // Every member is a plain name, so the parser dropped the body.
        (_, Some(open)) => items[open..].to_vec(),
        _ => return,
    };
    for part in split(inside(&members), ",") {
        let last = &part[part.len() - 1];
        let mut member = out.declare(Kind::EnumMember, part[0].start(), last.end());
        member.visibility = Visibility::Public;
        out.reader.set_name(&mut member, &part[0]);
        out.push(member, owner);
    }
}

fn type_alias(out: &mut Collector, node: &Node, block: &Block, wrapper: Wrapper) {
    let mut alias = begin(out, node, Kind::TypeAlias, block, wrapper);
    let items = out.reader.items(node, &[]);
    name_after(out, &mut alias, &items, "type");
    exported_by_name(&mut alias, block);
    if let Some(equals) = find(&items, "=") {
        type_parameters(out, &mut alias, &items[..equals]);
        let value = &items[equals + 1..];
        let end = find(value, ";").unwrap_or(value.len());
        alias.ty = out.reader.type_ref(&value[..end]);
    }
    out.push(alias, block.owner);
}

fn variables(out: &mut Collector, node: &Node, block: &Block, wrapper: Wrapper) {
    let template = begin(out, node, Kind::Variable, block, wrapper);
    let items = out.reader.items(node, &[]);
    let modifier = match items.first().and_then(Item::word) {
        Some("const") => Some(Modifier::Const),
        Some("var") => Some(Modifier::Var),
        _ => None,
    };
    let declarators: Vec<_> = node
        .children
        .iter()
        .filter(|c| c.kind == "variable_declarator")
        .collect();
    for declarator in &declarators {
        let parts = out.reader.items(declarator, &[]);
        let Some(first) = parts.first() else { continue };
        let mut variable = template.clone();
        variable.modifiers.extend(modifier);
        if declarators.len() > 1 {
            variable.position = out.reader.position(declarator.start, declarator.end);
        }
        let mut names = Vec::new();
        if first.word().is_some() {
            names.push(*first);
            let mut rest = &parts[1..];
            if rest.first().is_some_and(|i| i.is("!")) {
                variable.modifiers.push(Modifier::Definite);
                rest = &rest[1..];
            }
            variable.ty = written_type(out, rest);
            if let Some(equals) = find(rest, "=") {
                variable.function = function_literal(out, &rest[equals + 1..]);
            }
        } else {
            let tokens = out.reader.tokens(first.start(), first.end());
            let pattern: Vec<Item> = tokens.into_iter().map(Item::Token).collect();
            pattern_names(&pattern, &mut names);
            // The written type is that of the whole pattern, not of any one name in it.
            if parts
                .get(1)
                .is_some_and(|i| i.is_kind(RESULT_TYPES) || i.is(":"))
            {
                variable.forget(Field::Type);
            }
        }
        let mut owner = block.owner;
        for name in names {
            let mut one = variable.clone();
            out.reader.set_name(&mut one, &name);
            exported_by_name(&mut one, block);
            owner = out.push(one, block.owner);
        }
        for child in &declarator.children {
            nested(out, child, owner);
        }
    }
}

/// The names bound by `{ a, b: c, d = 1, ...e }` or `[a, , b]`.
fn pattern_names<'n, 't, 's>(items: &[Item<'n, 't, 's>], names: &mut Vec<Item<'n, 't, 's>>) {
    let object = items.first().is_some_and(|i| i.is("{"));
    for part in split(inside(items), ",") {
        let mut target = &part[..find(part, "=").unwrap_or(part.len())];
        if let (true, Some(colon)) = (object, find(target, ":")) {
            target = &target[colon + 1..];
        }
        if target.first().is_some_and(|i| i.is("...")) {
            target = &target[1..];
        }
        match target {
            [name] if name.word().is_some() => names.push(*name),
            [first, ..] if first.is("{") || first.is("[") => pattern_names(target, names),
            _ => {}
        }
    }
}
