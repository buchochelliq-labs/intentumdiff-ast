//! Rust declarations.
//!
//! A struct or union is a class, a trait is an interface, and an associated constant is a
//! field. The members of an `impl` block belong to the type it names, wherever the block is.

use super::source::{find, inside, matching, split, Item, Node};
use super::{
    Annotation, Collector, CoreKind, Declaration, DeclarationKind as Kind, Modifier, TypeRef,
    Visibility,
};

const OPEN: &[&str] = &["visibility_modifier", "function_modifiers"];
const BODIES: &[&str] = &[
    "declaration_list",
    "field_declaration_list",
    "ordered_field_declaration_list",
    "enum_variant_list",
    "block",
];

/// What being in a list of items means for each of them.
#[derive(Clone)]
struct Scope {
    owner: usize,
    place: Place,
    /// For an `impl` block: the name of the type, and the trait if there is one.
    implementation: Option<(String, Option<TypeRef>)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Place {
    Module,
    /// An `impl` block without a trait. With one, access is that of the trait.
    Inherent,
    Trait,
    /// Inside a function, where nothing outside can name it.
    Local,
}

pub(super) fn read(out: &mut Collector, root: &Node) {
    let mut members = Vec::new();
    let scope = Scope {
        owner: 0,
        place: Place::Module,
        implementation: None,
    };
    walk(out, root, &scope, &mut members);
    // An `impl` block may come before the type, so its members find their container last.
    for (member, module, name) in members {
        let container = out.items.iter().position(|d| {
            d.parent == Some(module)
                && d.name.as_deref() == Some(name.as_str())
                && matches!(
                    d.kind,
                    Kind::Class | Kind::Enum | Kind::Interface | Kind::TypeAlias
                )
        });
        if let Some(container) = container {
            out.items[member].parent = Some(container);
        }
    }
}

/// Members of `impl` blocks: the item, the module of the block, and the name of the type.
type Members = Vec<(usize, usize, String)>;

fn walk(out: &mut Collector, node: &Node, scope: &Scope, members: &mut Members) {
    let mut attributes: Vec<&Node> = Vec::new();
    for child in &node.children {
        if child.kind == "attribute_item" {
            attributes.push(child);
            continue;
        }
        item(out, child, &attributes, scope, members);
        attributes.clear();
    }
}

fn item(
    out: &mut Collector,
    node: &Node,
    attributes: &[&Node],
    scope: &Scope,
    members: &mut Members,
) {
    let local = scope.place == Place::Local;
    match node.kind {
        "function_item" | "function_signature_item" => {
            let function = function(out, node, attributes, scope);
            let owner = add(out, function, scope, members);
            locals(out, node, owner, members);
        }
        "struct_item" | "union_item" => {
            let class = named(out, node, attributes, scope, Kind::Class);
            let owner = add(out, class, scope, members);
            let items = out.reader.items(node, OPEN);
            // Past the brackets of `pub(crate) struct`.
            let mut ignored = out.declare(Kind::Class, 0, 0);
            let rest = header(&mut ignored, &items, &["struct", "union"]);
            fields(out, rest, owner, None);
        }
        "enum_item" => {
            let class = named(out, node, attributes, scope, Kind::Enum);
            let owner = add(out, class, scope, members);
            variants(out, node, owner);
        }
        "trait_item" => {
            let interface = named(out, node, attributes, scope, Kind::Interface);
            let owner = add(out, interface, scope, members);
            let inner = Scope {
                owner,
                place: Place::Trait,
                implementation: None,
            };
            bodies(out, node, &inner, members);
        }
        "mod_item" => {
            let module = named(out, node, attributes, scope, Kind::Module);
            let owner = add(out, module, scope, members);
            let inner = Scope {
                owner,
                place: Place::Module,
                implementation: None,
            };
            bodies(out, node, &inner, members);
        }
        "foreign_mod_item" => bodies(out, node, scope, members),
        "impl_item" => implementation(out, node, scope, members),
        "type_item" | "associated_type" => {
            let alias = alias(out, node, attributes, scope);
            add(out, alias, scope, members);
        }
        "const_item" | "static_item" if !local => {
            let kind = match scope.place {
                Place::Module => Kind::Variable,
                _ => Kind::Field,
            };
            let value = value(out, node, attributes, scope, kind);
            let owner = add(out, value, scope, members);
            locals(out, node, owner, members);
        }
        _ => locals(out, node, scope.owner, members),
    }
}

/// Items inside a body or an expression.
fn locals(out: &mut Collector, node: &Node, owner: usize, members: &mut Members) {
    let scope = Scope {
        owner,
        place: Place::Local,
        implementation: None,
    };
    walk(out, node, &scope, members);
}

fn bodies(out: &mut Collector, node: &Node, scope: &Scope, members: &mut Members) {
    for body in node
        .children
        .iter()
        .filter(|c| c.kind == "declaration_list")
    {
        walk(out, body, scope, members);
    }
}

fn add(
    out: &mut Collector,
    mut declaration: Declaration,
    scope: &Scope,
    members: &mut Members,
) -> usize {
    if scope.place == Place::Local {
        // Even with `pub`, nothing outside the function can name it.
        declaration.visibility = Visibility::Unknown;
    }
    if let Some((_, implements)) = &scope.implementation {
        declaration.implements.clone_from(implements);
    }
    let index = out.push(declaration, scope.owner);
    if let Some((name, _)) = &scope.implementation {
        let module = out.qualified_name(scope.owner);
        out.items[index].owner = Some(match module {
            Some(module) => format!("{module}.{name}"),
            None => name.clone(),
        });
        members.push((index, scope.owner, name.clone()));
    }
    index
}

fn begin(
    out: &Collector,
    node: &Node,
    attributes: &[&Node],
    scope: &Scope,
    kind: Kind,
) -> Declaration {
    let start = attributes.first().map_or(node.start, |a| a.start);
    let mut declaration = out.declare(kind, start, node.end);
    declaration.annotations = attributes.iter().map(|a| attribute(out, a)).collect();
    declaration.visibility = match scope.place {
        Place::Module | Place::Inherent => Visibility::Private,
        // The trait decides, or nobody can name it.
        Place::Trait | Place::Local => Visibility::Unknown,
    };
    declaration
}

/// `#[path(arguments)]` or `#[path = value]`, where the arguments include the `=`.
fn attribute(out: &Collector, node: &Node) -> Annotation {
    let tokens = out.reader.tokens(node.start, node.end);
    // Between `#[` and `]`.
    let inner = tokens.get(2..tokens.len() - 1).unwrap_or_default();
    let ends = |t: &str| matches!(t, "(" | "[" | "{" | "=");
    let name = inner
        .iter()
        .position(|t| ends(t.text))
        .unwrap_or(inner.len());
    let text = |from: usize, to: usize| match (inner.get(from), to.checked_sub(1)) {
        (Some(first), Some(last)) if from < to => {
            out.reader.normalised(first.start, inner[last].end)
        }
        _ => String::new(),
    };
    let arguments = inner.get(name).map(|open| {
        if open.text == "=" {
            text(name, inner.len())
        } else {
            let whole = text(name, inner.len());
            whole[1..whole.len() - 1].trim_end_matches(',').to_owned()
        }
    });
    Annotation {
        name: text(0, name),
        arguments,
    }
}

/// Read the access and the modifiers off the front, and return the rest from the keyword on.
fn header<'i, 'n, 't, 's>(
    declaration: &mut Declaration,
    mut items: &'i [Item<'n, 't, 's>],
    keywords: &[&str],
) -> &'i [Item<'n, 't, 's>] {
    while let Some(first) = items.first() {
        let mut used = 1;
        let next = items.get(1).and_then(Item::word);
        match first.word() {
            // `const fn` is a modifier and `const X` is a keyword.
            Some(word) if keywords.contains(&word) && !(word == "const" && next == Some("fn")) => {
                return items;
            }
            Some("pub") => {
                declaration.visibility = Visibility::Public;
                if items.get(1).is_some_and(|i| i.is("(")) {
                    let close = matching(items, 1);
                    used = close + 1;
                    let only_self = close == 3 && items[2].word() == Some("self");
                    declaration.visibility = if only_self {
                        Visibility::Private
                    } else {
                        Visibility::Internal
                    };
                }
            }
            Some("async") => declaration.modifiers.push(Modifier::Async),
            Some("const") => declaration.modifiers.push(Modifier::Const),
            Some("default") => declaration.modifiers.push(Modifier::Default),
            Some("unsafe") => declaration.modifiers.push(Modifier::Unsafe),
            Some("extern") => declaration.modifiers.push(Modifier::Extern),
            _ if first.is_kind(&["extern_modifier"]) => {
                declaration.modifiers.push(Modifier::Extern);
            }
            // The name of the calling convention, or an attribute in a list of fields.
            _ => {}
        }
        items = &items[used.min(items.len())..];
    }
    items
}

fn type_parameters(out: &Collector, declaration: &mut Declaration, items: &[Item]) {
    let list = items
        .iter()
        .filter_map(Item::node)
        .find(|n| n.kind == "type_parameters");
    if let Some(n) = list {
        let inner = out.reader.items(n, &[]);
        declaration.type_parameters = out.reader.type_refs(inside(&inner));
    }
}

/// A struct, union, enum, trait or module: `keyword name<parameters>: bounds { … }`.
fn named(
    out: &Collector,
    node: &Node,
    attributes: &[&Node],
    scope: &Scope,
    kind: Kind,
) -> Declaration {
    const KEYWORDS: &[&str] = &["struct", "union", "enum", "trait", "mod"];
    let mut declaration = begin(out, node, attributes, scope, kind);
    let items = out.reader.items(node, OPEN);
    let rest = header(&mut declaration, &items, KEYWORDS);
    if let Some(name) = rest.get(1) {
        out.reader.set_name(&mut declaration, name);
    }
    type_parameters(out, &mut declaration, rest);
    if let Some(Item::Node(n)) = rest.iter().find(|i| i.is_kind(&["trait_bounds"])) {
        let bounds = out.reader.items(n, &[]);
        declaration.supertypes = split(bounds.get(1..).unwrap_or_default(), "+")
            .into_iter()
            .filter_map(|part| out.reader.type_ref(part))
            .collect();
    }
    declaration.body = out.reader.body(rest, BODIES);
    if let (Kind::Class, None, Some(open)) =
        (kind, declaration.body, rest.iter().position(|i| i.is("(")))
    {
        // `struct A(());`, whose fields were dropped.
        let close = matching(rest, open);
        declaration.body = Some(out.reader.position(rest[open].start(), rest[close].end()));
    }
    declaration
}

fn function(out: &Collector, node: &Node, attributes: &[&Node], scope: &Scope) -> Declaration {
    let kind = match scope.place {
        Place::Inherent | Place::Trait => Kind::Method,
        _ => Kind::Function,
    };
    let mut function = begin(out, node, attributes, scope, kind);
    let items = out.reader.items(node, OPEN);
    let rest = header(&mut function, &items, &["fn"]);
    if let Some(name) = rest.get(1) {
        out.reader.set_name(&mut function, name);
    }
    type_parameters(out, &mut function, rest);
    let list = rest
        .iter()
        .position(|i| i.is_kind(&["parameters"]) || i.is("("));
    let Some(list) = list else { return function };
    let mut after = list + 1;
    match rest[list] {
        Item::Node(n) => function.parameters = parameters(out, &out.reader.items(n, &[])),
        // Dropped, because it is empty or holds nothing worth keeping, as in `(_: ())`.
        Item::Token(_) => {
            let close = matching(rest, list);
            function.parameters = parameters(out, &rest[list..=close]);
            after = close + 1;
        }
    }
    if kind == Kind::Method {
        let receiver = function
            .parameters
            .first()
            .is_some_and(|p| p.name.as_deref() == Some("self"));
        if !receiver {
            function.modifiers.push(Modifier::Static);
        }
    }
    let rest = &rest[after..];
    let end = rest
        .iter()
        .position(|i| i.is_kind(&["where_clause", "block"]) || i.is("{") || i.is(";"))
        .unwrap_or(rest.len());
    if rest.first().is_some_and(|i| i.is("->")) {
        function.ty = out.reader.type_ref(&rest[1..end]);
    }
    function.body = out.reader.body(&rest[end..], &["block"]);
    function
}

fn parameters(out: &Collector, items: &[Item]) -> Vec<Declaration> {
    let mut result = Vec::new();
    for part in split(inside(items), ",") {
        let attributes: Vec<&Node> = part
            .iter()
            .map_while(Item::node)
            .take_while(|n| n.kind == "attribute_item")
            .collect();
        let rest = &part[attributes.len()..];
        let (Some(first), Some(last)) = (part.first(), part.last()) else {
            continue;
        };
        let mut parameter = out.declare(Kind::Parameter, first.start(), last.end());
        parameter.annotations = attributes.iter().map(|a| attribute(out, a)).collect();
        let parts = match rest {
            [Item::Node(n)] => out.reader.items(n, &[]),
            other => other.to_vec(),
        };
        let colon = find(&parts, ":");
        let pattern = &parts[..colon.unwrap_or(parts.len())];
        let name = match pattern {
            [mutable, name] if mutable.word() == Some("mut") => {
                parameter.modifiers.push(Modifier::Mutable);
                Some(name)
            }
            [dots] if dots.is("...") => {
                parameter.modifiers.push(Modifier::Variadic);
                None
            }
            [name] => Some(name),
            // `self`, `&self`, `&'a mut self`. Every other pattern has no single name.
            [.., name] if name.word() == Some("self") => Some(name),
            _ => None,
        };
        if let Some(name) = name.filter(|n| n.word().is_some()) {
            out.reader.set_name(&mut parameter, name);
        }
        parameter.ty = match colon {
            Some(colon) => out.reader.type_ref(&parts[colon + 1..]),
            None if parameter.name.as_deref() == Some("self") => {
                let from = usize::from(parameter.modifiers.contains(&Modifier::Mutable));
                out.reader.receiver(&pattern[from..])
            }
            None => None,
        };
        parameter.finish();
        result.push(parameter);
    }
    result
}

/// A constant or static: `const NAME: Type = value;`.
fn value(
    out: &Collector,
    node: &Node,
    attributes: &[&Node],
    scope: &Scope,
    kind: Kind,
) -> Declaration {
    let mut value = begin(out, node, attributes, scope, kind);
    let items = out.reader.items(node, OPEN);
    let mut rest = header(&mut value, &items, &["const", "static"]);
    value
        .modifiers
        .push(match rest.first().and_then(Item::word) {
            Some("static") => Modifier::Static,
            _ => Modifier::Const,
        });
    rest = rest.get(1..).unwrap_or_default();
    if rest.first().and_then(Item::word) == Some("mut") {
        value.modifiers.push(Modifier::Mutable);
        rest = &rest[1..];
    }
    if let Some(name) = rest.first() {
        out.reader.set_name(&mut value, name);
    }
    let end = find(rest, "=").or(find(rest, ";")).unwrap_or(rest.len());
    if let Some(colon) = find(&rest[..end], ":") {
        value.ty = out.reader.type_ref(&rest[colon + 1..end]);
    }
    value
}

fn alias(out: &Collector, node: &Node, attributes: &[&Node], scope: &Scope) -> Declaration {
    let mut alias = begin(out, node, attributes, scope, Kind::TypeAlias);
    let items = out.reader.items(node, OPEN);
    let rest = header(&mut alias, &items, &["type"]);
    if let Some(name) = rest.get(1) {
        out.reader.set_name(&mut alias, name);
    }
    type_parameters(out, &mut alias, rest);
    if let Some(equals) = find(rest, "=") {
        let ty = &rest[equals + 1..];
        let end = ty
            .iter()
            .position(|i| i.is(";") || i.is_kind(&["where_clause"]))
            .unwrap_or(ty.len());
        alias.ty = out.reader.type_ref(&ty[..end]);
    }
    alias
}

/// The fields of a struct, union or enum variant. Those without a name are numbered, as the
/// language does.
fn fields(out: &mut Collector, items: &[Item], owner: usize, access: Option<Visibility>) {
    let list = items
        .iter()
        .position(|i| i.is_kind(&BODIES[1..3]) || i.is("{") || i.is("("));
    let Some(list) = list else { return };
    let inner = match items[list] {
        Item::Node(n) => out
            .reader
            .items(n, &["field_declaration", "visibility_modifier"]),
        // Every field was dropped, as in `B(())`.
        Item::Token(_) => items[list..=matching(items, list)].to_vec(),
    };
    let numbered = inner.first().is_some_and(|i| i.is("("));
    for (index, part) in split(inside(&inner), ",").into_iter().enumerate() {
        let last = &part[part.len() - 1];
        let mut field = out.declare(Kind::Field, part[0].start(), last.end());
        field.visibility = Visibility::Private;
        let attributes = part
            .iter()
            .map_while(Item::node)
            .take_while(|n| n.kind == "attribute_item")
            .inspect(|n| field.annotations.push(attribute(out, n)))
            .count();
        let mut rest = &part[attributes..];
        if rest.first().and_then(Item::word) == Some("pub") {
            // `pub(crate) T` restricts, `pub (A, B)` is a tuple: only a tuple is a node.
            let restricted = rest.get(1).is_some_and(|i| i.is("("))
                && rest
                    .get(2)
                    .is_some_and(|i| matches!(i.word(), Some("crate" | "super" | "self" | "in")));
            let used = if restricted { matching(rest, 1) + 1 } else { 1 };
            let mut access = out.declare(Kind::Field, 0, 0);
            header(&mut access, &rest[..used], &[]);
            field.visibility = access.visibility;
            rest = &rest[used..];
        }
        if let Some(access) = access {
            field.visibility = access;
        }
        if numbered {
            field.name = Some(index.to_string());
            field.ty = out.reader.type_ref(rest);
        } else if let [name, colon, ty @ ..] = rest {
            if colon.is(":") {
                out.reader.set_name(&mut field, name);
                field.ty = out.reader.type_ref(ty);
            }
        }
        out.push(field, owner);
    }
}

fn variants(out: &mut Collector, node: &Node, owner: usize) {
    let lists = node
        .children
        .iter()
        .filter(|c| c.kind == "enum_variant_list");
    for list in lists {
        let mut attributes: Vec<&Node> = Vec::new();
        for child in &list.children {
            match child.kind {
                "attribute_item" => attributes.push(child),
                "enum_variant" => {
                    let start = attributes.first().map_or(child.start, |a| a.start);
                    let mut variant = out.declare(Kind::EnumMember, start, child.end);
                    variant.visibility = Visibility::Public;
                    variant.annotations = attributes.iter().map(|a| attribute(out, a)).collect();
                    attributes.clear();
                    let items = out.reader.items(child, OPEN);
                    let name = items.iter().find(|i| i.word().is_some_and(|w| w != "pub"));
                    if let Some(name) = name {
                        out.reader.set_name(&mut variant, name);
                    }
                    let index = out.push(variant, owner);
                    // The value in `A = (1)` is not a list of fields.
                    let end = find(&items, "=").unwrap_or(items.len());
                    fields(out, &items[..end], index, Some(Visibility::Public));
                }
                _ => {}
            }
        }
    }
}

/// `impl<T> Trait for Type { … }`. The block itself declares nothing that has a name.
fn implementation(out: &mut Collector, node: &Node, scope: &Scope, members: &mut Members) {
    let items = out.reader.items(node, &[]);
    let start = items.iter().position(|i| i.word() == Some("impl"));
    let Some(mut start) = start.map(|s| s + 1) else {
        return;
    };
    if items
        .get(start)
        .is_some_and(|i| i.is_kind(&["type_parameters"]))
    {
        start += 1;
    }
    let rest = &items[start..];
    let end = rest
        .iter()
        .position(|i| i.is_kind(&["where_clause", "declaration_list"]) || i.is("{"))
        .unwrap_or(rest.len());
    let written = &rest[..end];
    let split_at = written.iter().position(|i| i.word() == Some("for"));
    let (implements, ty) = match split_at {
        Some(at) => (out.reader.type_ref(&written[..at]), &written[at + 1..]),
        None => (None, written),
    };
    let Some(ty) = out.reader.type_ref(ty) else {
        return;
    };
    // `impl Trait for &Store` adds nothing to `Store`, so that keeps its text.
    let name = match (&ty.core.name, ty.core.kind) {
        (Some(name), CoreKind::Named) if ty.operators.is_empty() => name.clone(),
        _ => ty.text,
    };
    let inner = Scope {
        owner: scope.owner,
        place: if split_at.is_some() {
            Place::Trait
        } else {
            Place::Inherent
        },
        implementation: Some((name, implements)),
    };
    bodies(out, node, &inner, members);
}
