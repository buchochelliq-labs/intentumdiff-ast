//! Java declarations.

use super::source::{find, inside, matching, split, Item, Node, TokenKind};
use super::{
    Annotation, Collector, CoreKind, Declaration, DeclarationKind as Kind, Field, Modifier,
    Operator, Visibility,
};

const ANNOTATIONS: &[&str] = &["annotation", "marker_annotation"];
const TYPE_BODIES: &[&str] = &[
    "class_body",
    "interface_body",
    "annotation_type_body",
    "enum_body",
];

pub(super) fn read(out: &mut Collector, root: &Node) {
    if let Some(package) = root
        .children
        .iter()
        .find(|c| c.kind == "package_declaration")
    {
        let items = out.reader.items(package, &[]);
        let at = items.iter().position(|i| i.word() == Some("package"));
        if let Some(name) = at.and_then(|at| items.get(at + 1)) {
            let mut module = out.items[0].clone();
            out.reader.set_name(&mut module, name);
            out.items[0] = module;
        }
    }
    children(out, root, 0);
}

fn children(out: &mut Collector, node: &Node, owner: usize) {
    for child in &node.children {
        visit(out, child, owner);
    }
}

fn visit(out: &mut Collector, node: &Node, owner: usize) {
    let next = match node.kind {
        "class_declaration" => type_declaration(out, node, Kind::Class, owner),
        "interface_declaration" | "annotation_type_declaration" => {
            type_declaration(out, node, Kind::Interface, owner)
        }
        "enum_declaration" => type_declaration(out, node, Kind::Enum, owner),
        "record_declaration" => type_declaration(out, node, Kind::Record, owner),
        "method_declaration" | "annotation_type_element_declaration" => {
            callable(out, node, Kind::Method, owner)
        }
        "constructor_declaration" | "compact_constructor_declaration" => {
            callable(out, node, Kind::Constructor, owner)
        }
        "enum_constant" => enum_constant(out, node, owner),
        "field_declaration" | "constant_declaration" => {
            fields(out, node, owner);
            return;
        }
        "object_creation_expression" => {
            let class = anonymous_class(out, node, owner);
            // The arguments are evaluated outside the class.
            for child in &node.children {
                let inside = TYPE_BODIES.contains(&child.kind);
                visit(out, child, if inside { class } else { owner });
            }
            return;
        }
        _ => owner,
    };
    children(out, node, next);
}

/// What precedes a type or name: the modifiers and annotations, already taken off `rest`.
struct Header<'i, 'n, 't, 's> {
    modifiers: Vec<Modifier>,
    visibility: Option<Visibility>,
    annotations: Vec<Annotation>,
    rest: &'i [Item<'n, 't, 's>],
}

fn header<'i, 'n, 't, 's>(
    out: &Collector<'s>,
    items: &'i [Item<'n, 't, 's>],
) -> Header<'i, 'n, 't, 's> {
    let mut header = Header {
        modifiers: Vec::new(),
        visibility: None,
        annotations: Vec::new(),
        rest: items,
    };
    while let Some(first) = header.rest.first() {
        let mut used = 1;
        match first {
            Item::Node(n) if ANNOTATIONS.contains(&n.kind) => {
                header.annotations.push(out.reader.annotation(n));
            }
            Item::Token(t) if t.kind == TokenKind::Word => {
                let modifier = match t.text {
                    "public" => {
                        header.visibility = Some(Visibility::Public);
                        None
                    }
                    "protected" => {
                        header.visibility = Some(Visibility::Protected);
                        None
                    }
                    "private" => {
                        header.visibility = Some(Visibility::Private);
                        None
                    }
                    "abstract" => Some(Modifier::Abstract),
                    "default" => Some(Modifier::Default),
                    "final" => Some(Modifier::Final),
                    "native" => Some(Modifier::Native),
                    "sealed" => Some(Modifier::Sealed),
                    "static" => Some(Modifier::Static),
                    "strictfp" => Some(Modifier::Strictfp),
                    "synchronized" => Some(Modifier::Synchronized),
                    "transient" => Some(Modifier::Transient),
                    "volatile" => Some(Modifier::Volatile),
                    // `non-sealed` is three tokens; no type or name can start this way.
                    "non" if header.rest.get(1).is_some_and(|i| i.is("-")) => {
                        used = 3;
                        Some(Modifier::NonSealed)
                    }
                    _ => break,
                };
                header.modifiers.extend(modifier);
            }
            _ => break,
        }
        header.rest = &header.rest[used.min(header.rest.len())..];
    }
    header
}

fn apply(declaration: &mut Declaration, header: &mut Header) {
    declaration.modifiers.append(&mut header.modifiers);
    declaration.annotations.append(&mut header.annotations);
    if let Some(visibility) = header.visibility {
        declaration.visibility = visibility;
    }
}

/// Access when none is written, by the container (JLS 6.6.1, 8.9.2, 9.4, 9.5).
fn default_visibility(out: &Collector, owner: usize) -> Visibility {
    match out.items[owner].kind {
        Kind::Interface => Visibility::Public,
        Kind::Module | Kind::Class | Kind::Record | Kind::Enum | Kind::EnumMember => {
            Visibility::Internal
        }
        // A local class can be named only in its own block.
        _ => Visibility::Unknown,
    }
}

fn type_declaration(out: &mut Collector, node: &Node, kind: Kind, owner: usize) -> usize {
    let mut declaration = out.declare(kind, node.start, node.end);
    declaration.visibility = default_visibility(out, owner);
    let items = out.reader.items(node, &["modifiers"]);
    let mut head = header(out, &items);
    apply(&mut declaration, &mut head);
    // `@interface` is a token pair, so look for the keyword rather than expect it first.
    let keyword = head
        .rest
        .iter()
        .position(|i| matches!(i.word(), Some("class" | "interface" | "enum" | "record")));
    if let Some(name) = keyword.and_then(|k| head.rest.get(k + 1)) {
        out.reader.set_name(&mut declaration, name);
    }
    for item in head.rest {
        let Item::Node(n) = item else { continue };
        let inner = || out.reader.items(n, &["type_list"]);
        match n.kind {
            "type_parameters" => {
                declaration.type_parameters = out.reader.type_refs(inside(&inner()));
            }
            "formal_parameters" => declaration.parameters = parameters(out, n),
            // The first item is `extends` or `implements`.
            "superclass" | "super_interfaces" | "extends_interfaces" => {
                let inner = inner();
                declaration
                    .supertypes
                    .extend(out.reader.type_refs(inner.get(1..).unwrap_or_default()));
            }
            _ => {}
        }
    }
    declaration.body = out.reader.body(head.rest, TYPE_BODIES);
    out.push(declaration, owner)
}

fn callable(out: &mut Collector, node: &Node, kind: Kind, owner: usize) -> usize {
    let mut declaration = out.declare(kind, node.start, node.end);
    declaration.visibility = default_visibility(out, owner);
    if kind == Kind::Constructor && out.items[owner].kind == Kind::Enum {
        declaration.visibility = Visibility::Private;
    }
    let items = out.reader.items(node, &["modifiers"]);
    let mut head = header(out, &items);
    apply(&mut declaration, &mut head);
    let mut rest = head.rest;
    if let [Item::Node(n), tail @ ..] = rest {
        if n.kind == "type_parameters" {
            let inner = out.reader.items(n, &[]);
            declaration.type_parameters = out.reader.type_refs(inside(&inner));
            // Annotations may also follow the type parameters.
            let mut second = header(out, tail);
            apply(&mut declaration, &mut second);
            rest = second.rest;
        }
    }
    let opens = |i: &Item| i.is_kind(&["formal_parameters"]) || i.is("(") || i.is("{");
    let at = rest.iter().position(opens).unwrap_or(rest.len());
    // A compact constructor writes no parameters, and its body may come next.
    let at = match rest[..at].iter().position(|i| i.is_kind(&["block"])) {
        Some(block) => block,
        None => at,
    };
    let Some((name, ty)) = rest[..at].split_last() else {
        return owner;
    };
    out.reader.set_name(&mut declaration, name);
    let mut after = &rest[at..];
    if node.kind == "compact_constructor_declaration" {
        declaration.forget(Field::Parameters);
    } else {
        after = match after.first() {
            Some(Item::Node(n)) => {
                declaration.parameters = parameters(out, n);
                &after[1..]
            }
            // `()` with nothing in it.
            Some(_) => &after[matching(after, 0) + 1..],
            None => after,
        };
    }
    declaration.ty = out.reader.type_ref(ty);
    add_dimensions(out, &mut declaration, after, node);
    for item in after {
        match item {
            Item::Node(n) if n.kind == "throws" => {
                let inner = out.reader.items(n, &[]);
                declaration.throws = out.reader.type_refs(&inner[1..]);
            }
            Item::Token(t) if t.text == "default" => {
                declaration.modifiers.push(Modifier::Defaulted)
            }
            _ => {}
        }
    }
    if node.kind != "annotation_type_element_declaration" {
        declaration.body = out.reader.body(after, &["block", "constructor_body"]);
    }
    out.push(declaration, owner)
}

/// `int a[]` and `int f()[]` write part of the type after the name.
fn add_dimensions(out: &Collector, declaration: &mut Declaration, after: &[Item], node: &Node) {
    let Some(ty) = &mut declaration.ty else {
        return;
    };
    let count = match after.first() {
        Some(Item::Node(n)) if n.kind == "dimensions" => {
            let tokens = out.reader.tokens(n.start, n.end);
            tokens.iter().filter(|t| t.text == "[").count()
        }
        _ => after
            .chunks(2)
            .take_while(|pair| matches!(pair, [a, b] if a.is("[") && b.is("]")))
            .count(),
    };
    ty.text.push_str(&"[]".repeat(count));
    if count == 0 {
        return;
    }
    // Some versions of the component drop `int[]` as a whole, so that is not modelled there.
    // `int a[]` is the same type and must not look like another one. They drop `int` too,
    // which is how to tell.
    const BUILT_IN: &[&str] = &["byte", "short", "int", "long", "char", "float", "double"];
    let start = out
        .reader
        .offset_of(ty.position.start_line, ty.position.start_col);
    let kept = node.children.iter().any(|c| c.start == start);
    let built_in = ty
        .core
        .name
        .as_deref()
        .is_some_and(|n| BUILT_IN.contains(&n));
    if built_in && !kept {
        ty.core.kind = CoreKind::Unknown;
        ty.core.name = None;
    }
    // Around a core that is not modelled, the text already says it.
    if ty.core.kind != CoreKind::Unknown {
        for _ in 0..count {
            ty.operators.insert(0, Operator::Array);
        }
    }
}

fn parameters(out: &Collector, node: &Node) -> Vec<Declaration> {
    // The receiver parameter (`T this`) is not a parameter: callers cannot pass it.
    node.children
        .iter()
        .filter(|c| matches!(c.kind, "formal_parameter" | "spread_parameter"))
        .map(|c| parameter(out, c))
        .collect()
}

fn parameter(out: &Collector, node: &Node) -> Declaration {
    let mut parameter = out.declare(Kind::Parameter, node.start, node.end);
    let items = out
        .reader
        .items(node, &["modifiers", "variable_declarator"]);
    let mut head = header(out, &items);
    apply(&mut parameter, &mut head);
    let rest = head.rest;
    if let Some(dots) = find(rest, "...") {
        parameter.modifiers.push(Modifier::Variadic);
        parameter.ty = out.reader.type_ref(&rest[..dots]);
        // `int @A ... x` annotates the dots.
        let mut tail = header(out, &rest[dots + 1..]);
        apply(&mut parameter, &mut tail);
        if let Some(name) = tail.rest.first() {
            out.reader.set_name(&mut parameter, name);
        }
    } else if let Some(at) = rest.iter().rposition(|i| i.word().is_some()) {
        out.reader.set_name(&mut parameter, &rest[at]);
        parameter.ty = out.reader.type_ref(&rest[..at]);
        add_dimensions(out, &mut parameter, &rest[at + 1..], node);
    }
    parameter.finish();
    parameter
}

fn fields(out: &mut Collector, node: &Node, owner: usize) {
    let items = out.reader.items(node, &["modifiers"]);
    let mut head = header(out, &items);
    // A declarator that is only a name can arrive as that name, so the first one is either a
    // node or what stands before the first `,` or `;`, whichever comes first.
    let node_at = head
        .rest
        .iter()
        .position(|i| i.is_kind(&["variable_declarator"]));
    let name_at = head
        .rest
        .iter()
        .position(|i| i.is(",") || i.is(";"))
        .and_then(|end| end.checked_sub(1));
    let first = node_at.into_iter().chain(name_at).min();
    let Some(first) = first else { return };
    let ty = out.reader.type_ref(&head.rest[..first]);
    let end = find(head.rest, ";").unwrap_or(head.rest.len());
    let declarators = split(&head.rest[first..end], ",");
    let single = declarators.len() == 1;
    let mut template = out.declare(Kind::Field, node.start, node.end);
    template.visibility = default_visibility(out, owner);
    apply(&mut template, &mut head);
    template.ty = ty;
    for declarator in declarators {
        let mut field = template.clone();
        if !single {
            let last = &declarator[declarator.len() - 1];
            field.position = out.reader.position(declarator[0].start(), last.end());
        }
        let parts = match declarator[0] {
            Item::Node(n) => out.reader.items(n, &[]),
            token => vec![token],
        };
        out.reader.set_name(&mut field, &parts[0]);
        add_dimensions(out, &mut field, &parts[1..], node);
        let index = out.push(field, owner);
        if let Item::Node(n) = declarator[0] {
            children(out, n, index);
        }
    }
}

fn enum_constant(out: &mut Collector, node: &Node, owner: usize) -> usize {
    let mut declaration = out.declare(Kind::EnumMember, node.start, node.end);
    declaration.visibility = Visibility::Public;
    let items = out.reader.items(node, &["modifiers"]);
    let mut head = header(out, &items);
    apply(&mut declaration, &mut head);
    if let Some(name) = head.rest.first() {
        out.reader.set_name(&mut declaration, name);
    }
    declaration.body = out.reader.body(head.rest, TYPE_BODIES);
    out.push(declaration, owner)
}

fn anonymous_class(out: &mut Collector, node: &Node, owner: usize) -> usize {
    let items = out.reader.items(node, &[]);
    let Some(new) = items.iter().position(|i| i.word() == Some("new")) else {
        return owner;
    };
    let arguments = items[new..]
        .iter()
        .position(|i| i.is_kind(&["argument_list"]) || i.is("("))
        .map(|at| new + at);
    let Some(arguments) = arguments else {
        return owner;
    };
    let after = match items[arguments] {
        Item::Node(_) => arguments + 1,
        Item::Token(_) => matching(&items, arguments) + 1,
    };
    let Some(body) = out.reader.body(&items[after..], TYPE_BODIES) else {
        return owner;
    };
    let mut declaration = out.declare(Kind::Class, node.start, node.end);
    declaration
        .supertypes
        .extend(out.reader.type_ref(&items[new + 1..arguments]));
    declaration.body = Some(body);
    out.push(declaration, owner)
}
