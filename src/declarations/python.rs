//! Python declarations.

use super::source::{find, inside, split, Item, Node};
use super::{Collector, Declaration, DeclarationKind as Kind, Field, Modifier, Visibility};
use std::collections::BTreeSet;

const FUNCTIONS: &[&str] = &["function_definition", "async_function_def"];

/// Where names are bound.
struct Scope {
    owner: usize,
    /// Whether an assignment here declares something: `None` inside a function, whose names
    /// are local.
    binds: Option<Kind>,
    /// Names already bound, by an assignment, a class or a function. Only the first binding
    /// declares; the rest assign.
    seen: BTreeSet<String>,
}

pub(super) fn read(out: &mut Collector, root: &Node) {
    let mut scope = Scope {
        owner: 0,
        binds: Some(Kind::Variable),
        seen: BTreeSet::new(),
    };
    children(out, root, &mut scope);
}

fn children(out: &mut Collector, node: &Node, scope: &mut Scope) {
    for child in &node.children {
        visit(out, child, scope);
    }
}

fn visit(out: &mut Collector, node: &Node, scope: &mut Scope) {
    match node.kind {
        "decorated_definition" => {
            let mut annotations = Vec::new();
            for child in &node.children {
                if child.kind == "decorator" {
                    annotations.push(out.reader.annotation(child));
                } else if child.kind == "class_definition" || FUNCTIONS.contains(&child.kind) {
                    let mut declaration = if child.kind == "class_definition" {
                        class(out, child, scope)
                    } else {
                        function(out, child, scope)
                    };
                    declaration.position = out.reader.position(node.start, node.end);
                    declaration.annotations = std::mem::take(&mut annotations);
                    enter(out, child, declaration, scope);
                }
            }
        }
        "class_definition" => {
            let declaration = class(out, node, scope);
            enter(out, node, declaration, scope);
        }
        kind if FUNCTIONS.contains(&kind) => {
            let declaration = function(out, node, scope);
            enter(out, node, declaration, scope);
        }
        "type_alias_statement" => type_alias(out, node, scope),
        "assignment" => assignment(out, node, scope, node),
        _ => children(out, node, scope),
    }
}

fn enter(out: &mut Collector, node: &Node, declaration: Declaration, outer: &mut Scope) {
    let binds = (declaration.kind == Kind::Class).then_some(Kind::Field);
    outer.seen.extend(declaration.name.clone());
    let owner = out.push(declaration, outer.owner);
    let mut scope = Scope {
        owner,
        binds,
        seen: BTreeSet::new(),
    };
    for child in node.children.iter().filter(|c| c.kind == "block") {
        children(out, child, &mut scope);
    }
}

fn visibility(name: &str) -> Visibility {
    // `__x__` names are part of the language's protocols and say nothing about access.
    if name.len() > 4 && name.starts_with("__") && name.ends_with("__") {
        Visibility::Unknown
    } else if name.starts_with("__") {
        Visibility::Private
    } else if name.starts_with('_') {
        Visibility::Internal
    } else {
        Visibility::Public
    }
}

/// Access is a convention for members of modules and classes; a local has none.
fn set_visibility(declaration: &mut Declaration, scope: &Scope) {
    if let (Some(_), Some(name)) = (scope.binds, &declaration.name) {
        declaration.visibility = visibility(name);
    }
}

fn class(out: &Collector, node: &Node, scope: &Scope) -> Declaration {
    let mut class = out.declare(Kind::Class, node.start, node.end);
    let items = out.reader.items(node, &[]);
    if let Some(name) = items.iter().filter(|i| i.word().is_some()).nth(1) {
        out.reader.set_name(&mut class, name);
    }
    set_visibility(&mut class, scope);
    for item in &items {
        match item {
            Item::Node(n) if n.kind == "type_parameter" => {
                let inner = out.reader.items(n, &[]);
                class.type_parameters = out.reader.type_refs(inside(&inner));
            }
            Item::Node(n) if n.kind == "argument_list" => {
                let inner = out.reader.items(n, &[]);
                class.supertypes = split(inside(&inner), ",")
                    .into_iter()
                    // `metaclass=M` and `**options` configure the class; they are not bases.
                    .filter(|part| !part[0].is_kind(&["keyword_argument", "dictionary_splat"]))
                    .filter(|part| find(part, "=").is_none() && !part[0].is("**"))
                    .filter_map(|part| out.reader.type_ref(part))
                    .collect();
            }
            _ => {}
        }
    }
    class.body = body(out, &items);
    class
}

fn body(out: &Collector, items: &[Item]) -> Option<super::Position> {
    items
        .iter()
        .find(|i| i.is_kind(&["block"]))
        .map(|i| out.reader.position(i.start(), i.end()))
}

fn function(out: &Collector, node: &Node, scope: &Scope) -> Declaration {
    let kind = match scope.binds {
        Some(Kind::Field) => Kind::Method,
        _ => Kind::Function,
    };
    let mut function = out.declare(kind, node.start, node.end);
    let items = out.reader.items(node, &[]);
    let def = items.iter().position(|i| i.word() == Some("def"));
    if let Some(name) = def.and_then(|d| items.get(d + 1)) {
        out.reader.set_name(&mut function, name);
    }
    if items.first().and_then(Item::word) == Some("async") {
        function.modifiers.push(Modifier::Async);
    }
    if kind == Kind::Method && function.name.as_deref() == Some("__init__") {
        function.kind = Kind::Constructor;
    }
    set_visibility(&mut function, scope);
    for item in &items {
        match item {
            Item::Node(n) if n.kind == "type_parameter" => {
                let inner = out.reader.items(n, &[]);
                function.type_parameters = out.reader.type_refs(inside(&inner));
            }
            Item::Node(n) if n.kind == "parameters" => function.parameters = parameters(out, n),
            _ => {}
        }
    }
    if let Some(arrow) = find(&items, "->") {
        let result = &items[arrow + 1..];
        let end = find(result, ":").unwrap_or(result.len());
        function.ty = out.reader.type_ref(&result[..end]);
    }
    function.body = body(out, &items);
    function
}

fn parameters(out: &Collector, node: &Node) -> Vec<Declaration> {
    let items = out.reader.items(node, &[]);
    let mut result: Vec<Declaration> = Vec::new();
    let mut keyword_only = false;
    for part in split(inside(&items), ",") {
        if part[0].is("/") {
            for earlier in &mut result {
                earlier.modifiers.push(Modifier::PositionalOnly);
                earlier.finish();
            }
            continue;
        }
        if part.len() == 1 && part[0].is("*") {
            keyword_only = true;
            continue;
        }
        let (start, end) = (part[0].start(), part[part.len() - 1].end());
        let mut parameter = out.declare(Kind::Parameter, start, end);
        let items = flatten(out, part);
        let mut at = 0;
        if items[0].is("*") {
            parameter.modifiers.push(Modifier::Variadic);
            at = 1;
        } else if items[0].is("**") {
            parameter.modifiers.push(Modifier::KeywordVariadic);
            at = 1;
        } else if keyword_only {
            parameter.modifiers.push(Modifier::KeywordOnly);
        }
        keyword_only |= items[0].is("*");
        if let Some(name) = items.get(at).filter(|i| i.word().is_some()) {
            out.reader.set_name(&mut parameter, name);
        }
        let default = find(&items, "=");
        if default.is_some() {
            parameter.modifiers.push(Modifier::Defaulted);
        }
        let header = &items[..default.unwrap_or(items.len())];
        if let Some(colon) = find(header, ":") {
            parameter.ty = out.reader.type_ref(&header[colon + 1..]);
        }
        parameter.finish();
        result.push(parameter);
    }
    result
}

/// Replace the nodes that only group the parts of one parameter by those parts.
fn flatten<'n, 't, 's>(out: &Collector<'s>, part: &[Item<'n, 't, 's>]) -> Vec<Item<'n, 't, 's>> {
    const GROUPS: &[&str] = &[
        "typed_parameter",
        "default_parameter",
        "typed_default_parameter",
        "list_splat_pattern",
        "dictionary_splat_pattern",
    ];
    part.iter()
        .flat_map(|item| match item {
            Item::Node(n) if GROUPS.contains(&n.kind) => out.reader.items(n, GROUPS),
            other => vec![*other],
        })
        .collect()
}

fn type_alias(out: &mut Collector, node: &Node, scope: &mut Scope) {
    let items = out.reader.items(node, &[]);
    let Some(equals) = find(&items, "=") else {
        return;
    };
    let mut alias = out.declare(Kind::TypeAlias, node.start, node.end);
    // `type Name[T] = …`: the parser wraps the left side in a node of its own.
    let left = items[..equals]
        .iter()
        .skip(1)
        .flat_map(|item| match item {
            Item::Node(n) => out.reader.items(n, &["type", "generic_type"]),
            other => vec![*other],
        })
        .collect::<Vec<_>>();
    if let Some(name) = left.first() {
        out.reader.set_name(&mut alias, name);
    }
    if let Some(Item::Node(n)) = left.get(1) {
        let inner = out.reader.items(n, &[]);
        alias.type_parameters = out.reader.type_refs(inside(&inner));
    }
    alias.ty = out.reader.type_ref(&items[equals + 1..]);
    set_visibility(&mut alias, scope);
    out.push(alias, scope.owner);
}

/// `statement` is the outermost assignment of a chain such as `a = b = 1`.
fn assignment(out: &mut Collector, node: &Node, scope: &mut Scope, statement: &Node) {
    let Some(kind) = scope.binds else { return };
    let items = out.reader.items(node, &[]);
    let equals = find(&items, "=");
    let left = &items[..equals.unwrap_or(items.len())];
    let colon = find(left, ":");
    let targets = &left[..colon.unwrap_or(left.len())];
    let mut names = Vec::new();
    bound_names(out, targets, &mut names);
    let value = equals.map(|e| &items[e + 1..]);
    for name in names {
        let mut declaration = out.declare(kind, statement.start, statement.end);
        out.reader.set_name(&mut declaration, &name);
        let text = declaration.name.clone().unwrap_or_default();
        if !scope.seen.insert(text) {
            continue;
        }
        set_visibility(&mut declaration, scope);
        declaration.ty = colon.and_then(|c| out.reader.type_ref(&left[c + 1..]));
        if targets.len() == 1 {
            if let Some([Item::Node(n)]) = value {
                if n.kind == "lambda" {
                    declaration.function = Some(Box::new(lambda(out, n)));
                }
            }
        }
        out.push(declaration, scope.owner);
    }
    if let Some([Item::Node(n)]) = value {
        if n.kind == "assignment" {
            assignment(out, n, scope, statement);
        }
    }
}

/// The plain names in an assignment target. `x.y` and `x[0]` change something that exists.
fn bound_names<'n, 't, 's>(
    out: &Collector<'s>,
    targets: &[Item<'n, 't, 's>],
    names: &mut Vec<Item<'n, 't, 's>>,
) {
    const PATTERNS: &[&str] = &[
        "pattern_list",
        "tuple_pattern",
        "list_pattern",
        "list_splat_pattern",
    ];
    for part in split(targets, ",") {
        let part = match part {
            [first, rest @ ..] if first.is("*") && !rest.is_empty() => rest,
            other => other,
        };
        match part {
            [Item::Node(n)] if PATTERNS.contains(&n.kind) => {
                let items = out.reader.items(n, &[]);
                bound_names(out, inside(&items), names);
            }
            [name] if name.word().is_some() => names.push(*name),
            [first, ..] if first.is("(") || first.is("[") => bound_names(out, inside(part), names),
            _ => {}
        }
    }
}

fn lambda(out: &Collector, node: &Node) -> Declaration {
    let mut function = out.declare(Kind::Function, node.start, node.end);
    // A lambda cannot be annotated, decorated or marked, and has no access of its own.
    function.known = vec![Field::Parameters, Field::Type, Field::Body];
    let items = out.reader.items(node, &[]);
    if let Some(n) = items
        .iter()
        .filter_map(Item::node)
        .find(|n| n.kind == "lambda_parameters")
    {
        function.parameters = parameters(out, n);
    } else if let Some(colon) = find(&items, ":") {
        // A single plain parameter is one token, not a node.
        for name in items[..colon].iter().skip(1).filter(|i| i.word().is_some()) {
            let mut parameter = out.declare(Kind::Parameter, name.start(), name.end());
            out.reader.set_name(&mut parameter, name);
            function.parameters.push(parameter);
        }
    }
    if let Some(colon) = find(&items, ":") {
        if let [first, .., last] | [first @ last] = &items[colon + 1..] {
            function.body = Some(out.reader.position(first.start(), last.end()));
        }
    }
    function
}
