//! Types as structure: a core inside zero or more operators.
//!
//! `readonly string[] | null` is a named core, `string`, inside `nullable`, `readonly` and
//! `array`. Comparing cores says whether two declarations are about the same thing; comparing
//! everything says whether the type changed.
//!
//! Structure comes from parser nodes. Where a component dropped a leaf, its token is read back
//! only if it is one plain name. Anything else the model cannot read keeps its text as an
//! [`CoreKind::Unknown`] core, so a change to it is still a change.

use super::source::{find, inside, matching, split, Item, Node, Reader, TokenKind};
use super::{Language, Position};
use serde::{Deserialize, Serialize};

/// What is wrapped around a type, by this one step.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Operator {
    /// `T | null` in TypeScript; `Optional[T]`, `T | None` and `Union[T, None]` in Python.
    Nullable,
    /// `T | undefined`, and an optional element of a TypeScript tuple or function type.
    Optional,
    Readonly,
    Array,
    /// A rest element of a TypeScript tuple or function type.
    Variadic,
    /// Rust `&T`.
    Reference,
    /// Rust `*const T` and `*mut T`.
    Pointer,
    /// The reference or pointer just outside allows changes: `&mut T`, `*mut T`.
    Mutable,
    /// The pointer just outside does not: `*const T`.
    Const,
    /// The lifetime of the reference just outside, as in `&'a T`.
    Lifetime(String),
    /// The length of the array just outside, as in `[T; 4]`. A slice has none.
    Length(String),
    /// Rust `dyn T`.
    Dynamic,
    /// Rust `impl T`.
    Opaque,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum CoreKind {
    /// A name with its type arguments. A Java wildcard is named `?`, `? extends` or `? super`,
    /// and a Rust binding such as `Item = u8` is named `Item =`.
    Named,
    Tuple,
    /// `arguments` are the parameter types and `result` is what it returns, if that is
    /// written. In Rust `name` is `fn`, or the trait: `Fn`, `FnMut`, `FnOnce`.
    Function,
    Union,
    Intersection,
    /// A value used as a type, or a Rust lifetime among arguments or bounds. `name` holds it as
    /// written.
    Literal,
    /// Not modelled. Compare [`TypeRef::text`].
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Core {
    pub kind: CoreKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub arguments: Vec<TypeRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Box<TypeRef>>,
}

impl Core {
    fn new(kind: CoreKind) -> Self {
        Core {
            kind,
            name: None,
            arguments: Vec::new(),
            result: None,
        }
    }

    fn with_name(kind: CoreKind, name: String) -> Self {
        Core {
            name: Some(name),
            ..Core::new(kind)
        }
    }

    fn with_arguments(kind: CoreKind, arguments: Vec<TypeRef>) -> Self {
        Core {
            arguments,
            ..Core::new(kind)
        }
    }
}

/// A type as written, and as structure.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypeRef {
    /// Normalised so that layout, comments, trailing commas and quote style do not matter.
    pub text: String,
    pub position: Position,
    /// Outermost first.
    pub operators: Vec<Operator>,
    pub core: Core,
}

impl TypeRef {
    /// Whether both are the same type, however it is written.
    ///
    /// Spellings are equal only by these rules, within one language: the ways to write
    /// [`Operator::Nullable`], parentheses that only group, a union inside a union, and a
    /// quoted Python name such as `"Item"`. The order of a union matters. Names are compared
    /// as written, so `List` and `list` differ.
    pub fn is_same_type(&self, other: &TypeRef) -> bool {
        self.operators == other.operators && self.has_same_core(other)
    }

    /// Whether both are the same type apart from their outer operators.
    pub fn has_same_core(&self, other: &TypeRef) -> bool {
        let (a, b) = (&self.core, &other.core);
        if a.kind != b.kind || a.name != b.name || a.arguments.len() != b.arguments.len() {
            return false;
        }
        if a.kind == CoreKind::Unknown {
            return self.text == other.text;
        }
        let results = match (&a.result, &b.result) {
            (Some(a), Some(b)) => a.is_same_type(b),
            (a, b) => a.is_none() && b.is_none(),
        };
        results
            && a.arguments
                .iter()
                .zip(&b.arguments)
                .all(|(a, b)| a.is_same_type(b))
    }

    pub(super) fn clear_positions(&mut self) {
        self.position = Position::default();
        self.core
            .arguments
            .iter_mut()
            .chain(self.core.result.as_deref_mut())
            .for_each(TypeRef::clear_positions);
    }
}

/// One change of a written type, naming the old and the new type.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypeChange {
    /// `None` when no type was written.
    pub old: Option<String>,
    pub new: Option<String>,
    /// Whether the type inside the operators changed.
    pub core: bool,
    /// Whether the operators changed.
    pub operators: bool,
}

impl TypeChange {
    /// `None` when both are the same type. Ask only when both sides know their type: a type
    /// that is not known is not a type that is not written.
    pub fn between(old: Option<&TypeRef>, new: Option<&TypeRef>) -> Option<TypeChange> {
        let (core, operators) = match (old, new) {
            (None, None) => return None,
            (Some(a), Some(b)) => (!a.has_same_core(b), a.operators != b.operators),
            (Some(t), None) | (None, Some(t)) => (true, !t.operators.is_empty()),
        };
        (core || operators).then(|| TypeChange {
            old: old.map(|t| t.text.clone()),
            new: new.map(|t| t.text.clone()),
            core,
            operators,
        })
    }
}

type Shape = (Vec<Operator>, Core);

fn plain(core: Core) -> Shape {
    (Vec::new(), core)
}

fn unknown() -> Shape {
    plain(Core::new(CoreKind::Unknown))
}

const ARGUMENTS: &[&str] = &["type_arguments", "type_parameter"];

impl Reader<'_> {
    /// The type written by a run of items, or `None` for an empty run.
    pub fn type_ref(&self, items: &[Item]) -> Option<TypeRef> {
        let (start, end) = (items.first()?.start(), items.last()?.end());
        let (operators, core) = self.shape(items);
        Some(TypeRef {
            text: self.type_text(start, end),
            position: self.position(start, end),
            operators,
            core,
        })
    }

    pub fn type_refs(&self, items: &[Item]) -> Vec<TypeRef> {
        split(items, ",")
            .into_iter()
            .filter_map(|part| self.type_ref(part))
            .collect()
    }

    fn shape(&self, items: &[Item]) -> Shape {
        if self.language() == Language::Rust {
            if let Some(shape) = self.rust_tokens(items) {
                return shape;
            }
        }
        let items = without_parentheses(items);
        if let Some(name) = self.dotted_name(items) {
            return self.named(name);
        }
        match items {
            [Item::Node(n)] => self.node_shape(n),
            [Item::Token(t)] => match t.kind {
                TokenKind::String if self.language() == Language::Python => self.quoted(t.text),
                TokenKind::String | TokenKind::Number => {
                    self.literal(self.normalised(t.start, t.end))
                }
                TokenKind::Punctuation if t.text == "?" && self.language() == Language::Java => {
                    plain(Core::with_name(CoreKind::Named, "?".into()))
                }
                _ => unknown(),
            },
            // The bases of a TypeScript class are not wrapped in a node of their own.
            [name @ .., last] if last.is_kind(ARGUMENTS) => self.generic(name, last),
            _ => unknown(),
        }
    }

    fn named(&self, name: String) -> Shape {
        let literal = self.language() == Language::TypeScript
            && matches!(name.as_str(), "null" | "undefined" | "true" | "false");
        let kind = if literal {
            CoreKind::Literal
        } else {
            CoreKind::Named
        };
        plain(Core::with_name(kind, name))
    }

    fn literal(&self, text: String) -> Shape {
        // A template string with a type in it stands for many strings.
        if text.starts_with('`') && text.contains("${") {
            unknown()
        } else {
            plain(Core::with_name(CoreKind::Literal, text))
        }
    }

    /// `a.b.C`, from tokens or from a node that holds nothing else.
    fn dotted_name(&self, items: &[Item]) -> Option<String> {
        let (first, last) = (items.first()?, items.last()?);
        let tokens = self.tokens(first.start(), last.end());
        let separator = if self.language() == Language::Rust {
            "::"
        } else {
            "."
        };
        // Rust paths may start at the root: `::std::io`.
        let path = match tokens.as_slice() {
            [root, rest @ ..] if root.text == "::" => rest,
            all => all,
        };
        let name = path.len() % 2 == 1
            && path.iter().enumerate().all(|(i, t)| match i % 2 {
                0 => t.kind == TokenKind::Word && !t.text.starts_with('\''),
                _ => t.text == separator,
            });
        name.then(|| tokens.iter().map(|t| t.text).collect())
    }

    /// `"Item"` names the same type as `Item`. Anything longer would have to be parsed.
    fn quoted(&self, text: &str) -> Shape {
        let inner = text.trim_matches(['"', '\'']);
        let name = !inner.is_empty()
            && !inner.starts_with(|c: char| c.is_ascii_digit())
            && text.len() == inner.len() + 2
            && inner.chars().all(|c| c.is_alphanumeric() || c == '_');
        if name {
            self.named(inner.to_owned())
        } else {
            unknown()
        }
    }

    fn node_shape(&self, node: &Node) -> Shape {
        let items = self.items(node, &[]);
        if self.language() == Language::Rust {
            if let Some(shape) = self.rust_shape(node, &items) {
                return shape;
            }
        }
        match node.kind {
            "type" | "parenthesized_type" | "parenthesized_expression" => {
                if let [Item::Node(only)] = items.as_slice() {
                    if (only.start, only.end) == (node.start, node.end) {
                        return self.node_shape(only);
                    }
                }
                if node.kind == "type" || items.first().is_some_and(|i| i.is("(")) {
                    self.shape(&items)
                } else {
                    unknown()
                }
            }
            "string" if self.language() == Language::Python => {
                let tokens = self.tokens(node.start, node.end);
                match tokens.as_slice() {
                    [only] => self.quoted(only.text),
                    _ => unknown(),
                }
            }
            "literal_type" | "string" => self.literal(self.normalised(node.start, node.end)),
            "generic_type" => match items.split_last() {
                Some((last, name)) if last.is_kind(ARGUMENTS) => self.generic(name, last),
                // `Class<?>`: no argument was worth keeping, so the list was dropped too.
                Some((last, rest)) if last.is(">") => match rest.iter().position(|i| i.is("<")) {
                    Some(open) => self.with_arguments(&rest[..open], &rest[open + 1..]),
                    None => unknown(),
                },
                _ => unknown(),
            },
            "subscript" => match items.iter().position(|i| i.is("[")) {
                Some(open) if matching(&items, open) == items.len() - 1 => {
                    self.with_arguments(&items[..open], &items[open + 1..items.len() - 1])
                }
                _ => unknown(),
            },
            "array_type" => self.array(&items),
            "union_type" => self.union(self.members(node, "|")),
            "binary_operator" => match self.members(node, "|") {
                members if members.len() > 1 => self.union(members),
                _ => unknown(),
            },
            "intersection_type" => plain(Core::with_arguments(
                CoreKind::Intersection,
                self.members(node, "&"),
            )),
            "tuple_type" => plain(Core::with_arguments(
                CoreKind::Tuple,
                split(inside(&items), ",")
                    .into_iter()
                    .filter_map(|part| self.element(part))
                    .collect(),
            )),
            "function_type" => self.function(&items),
            "readonly_type" => self.readonly(&items),
            "wildcard" => self.wildcard(&items),
            _ => unknown(),
        }
    }

    fn generic(&self, name: &[Item], arguments: &Item) -> Shape {
        let Item::Node(node) = arguments else {
            return unknown();
        };
        let items = self.items(node, &[]);
        self.with_arguments(name, inside(&items))
    }

    fn with_arguments(&self, name: &[Item], arguments: &[Item]) -> Shape {
        let Some(name) = self.dotted_name(name) else {
            return unknown();
        };
        let parts = split(arguments, ",");
        if self.language() == Language::Python {
            // The typing module may be named in full. Any other alias would be a guess.
            let base = name.strip_prefix("typing.").unwrap_or(&name);
            match base {
                "Optional" if parts.len() == 1 => {
                    let (operators, core) = self.shape(parts[0]);
                    return wrap(Operator::Nullable, operators, core);
                }
                "Union" if !parts.is_empty() => return self.union(self.type_refs(arguments)),
                "Callable" => return self.callable(&parts),
                "Literal" => {
                    let mut values = self.type_refs(arguments);
                    for value in &mut values {
                        // `Literal["Item"]` is the string, not the class.
                        value.operators.clear();
                        value.core = Core::with_name(CoreKind::Literal, value.text.clone());
                    }
                    return plain(Core {
                        arguments: values,
                        ..Core::with_name(CoreKind::Named, name)
                    });
                }
                "Annotated" => {
                    let mut arguments = self.type_refs(arguments);
                    // Everything after the first is a value, not a type.
                    for value in arguments.iter_mut().skip(1) {
                        value.operators.clear();
                        value.core = Core::new(CoreKind::Unknown);
                    }
                    return plain(Core {
                        arguments,
                        ..Core::with_name(CoreKind::Named, name)
                    });
                }
                _ => {}
            }
        }
        plain(Core {
            arguments: self.type_refs(arguments),
            ..Core::with_name(CoreKind::Named, name)
        })
    }

    /// `Callable[[A, B], R]`.
    fn callable(&self, parts: &[&[Item]]) -> Shape {
        let [parameters, result] = parts else {
            return unknown();
        };
        let list = match parameters {
            // The list may be wrapped in a `type` node of the same extent.
            [Item::Node(n)] => {
                let mut node = *n;
                while let ("type", [only]) = (node.kind, node.children.as_slice()) {
                    node = only;
                }
                self.items(node, &[])
            }
            other => other.to_vec(),
        };
        let mut core = Core::new(CoreKind::Function);
        if list.first().is_some_and(|i| i.is("[")) {
            core.arguments = self.type_refs(inside(&list));
        } else {
            // `...` or a parameter specification stands for any number of parameters.
            core.arguments
                .extend(self.type_ref(parameters).map(|mut t| {
                    t.operators = vec![Operator::Variadic];
                    t
                }));
        }
        core.result = self.type_ref(result).map(Box::new);
        plain(core)
    }

    fn array(&self, items: &[Item]) -> Shape {
        let dimensions = |i: &Item| i.is("[") || i.is_kind(&["dimensions"]);
        let Some(at) = items.iter().skip(1).position(dimensions).map(|i| i + 1) else {
            return unknown();
        };
        let tokens = self.tokens(items[at].start(), items[items.len() - 1].end());
        if tokens.iter().any(|t| !matches!(t.text, "[" | "]")) {
            // `String @A []`: nothing here can hold the annotation.
            return unknown();
        }
        let (mut operators, core) = self.shape(&items[..at]);
        for _ in 0..tokens.len() / 2 {
            operators.insert(0, Operator::Array);
        }
        (operators, core)
    }

    /// The operands of a union or intersection, through nodes that only nest the operator.
    fn members(&self, node: &Node, separator: &str) -> Vec<TypeRef> {
        let items = self.items(node, &[]);
        let mut out = Vec::new();
        for part in split(&items, separator) {
            match part {
                [Item::Node(n)] if n.kind == node.kind => {
                    // The same node type also holds other operators in Python.
                    let inner = self.members(n, separator);
                    if inner.len() == 1 && n.kind == "binary_operator" {
                        out.extend(self.type_ref(part));
                    } else {
                        out.extend(inner);
                    }
                }
                part => out.extend(self.type_ref(part)),
            }
        }
        out
    }

    /// Take `null` and its like out of a union, so that every spelling of "or nothing" agrees.
    fn union(&self, members: Vec<TypeRef>) -> Shape {
        let absent = |t: &TypeRef| -> Option<Operator> {
            if !t.operators.is_empty() || !t.core.arguments.is_empty() {
                return None;
            }
            match (self.language(), t.core.kind, t.core.name.as_deref()?) {
                (Language::TypeScript, CoreKind::Literal, "null") => Some(Operator::Nullable),
                (Language::TypeScript, CoreKind::Literal, "undefined") => Some(Operator::Optional),
                (Language::Python, CoreKind::Named, "None") => Some(Operator::Nullable),
                _ => None,
            }
        };
        let mut operators = Vec::new();
        // `A | (B | null)` is `A | B | null`: a union inside a union adds its members to the
        // outer one, and "or nothing" said about one member holds for the whole.
        let members: Vec<TypeRef> = members
            .into_iter()
            .flat_map(|mut t| {
                while let Some(Operator::Nullable | Operator::Optional) = t.operators.first() {
                    operators.push(t.operators.remove(0));
                }
                if t.core.kind == CoreKind::Union && t.operators.is_empty() {
                    t.core.arguments
                } else {
                    vec![t]
                }
            })
            .collect();
        // Only now: a nested `null | undefined` arrives here as members too.
        operators.extend(members.iter().filter_map(absent));
        operators.sort_unstable();
        operators.dedup();
        let mut rest: Vec<TypeRef> = members
            .iter()
            .filter(|t| absent(t).is_none())
            .cloned()
            .collect();
        match rest.len() {
            // `null | undefined` has nothing left to be absent.
            0 => plain(Core::with_arguments(CoreKind::Union, members)),
            1 => {
                let only = rest.remove(0);
                operators
                    .into_iter()
                    .rev()
                    .fold((only.operators, only.core), |(inner, core), operator| {
                        wrap(operator, inner, core)
                    })
            }
            _ => (operators, Core::with_arguments(CoreKind::Union, rest)),
        }
    }

    fn readonly(&self, items: &[Item]) -> Shape {
        let Some((_, rest)) = items.split_first() else {
            return unknown();
        };
        if let [Item::Node(n)] = rest {
            if matches!(n.kind, "union_type" | "intersection_type") {
                // `readonly A[] | B` means `(readonly A[]) | B`, but the grammar nests it the
                // other way round.
                let separator = if n.kind == "union_type" { "|" } else { "&" };
                let mut members = self.members(n, separator);
                if let Some(first) = members.first_mut() {
                    let start = items[0].start();
                    let end = self.offset_of(first.position.end_line, first.position.end_col);
                    first.operators.insert(0, Operator::Readonly);
                    first.text = self.type_text(start, end);
                    first.position = self.position(start, end);
                }
                return if n.kind == "union_type" {
                    self.union(members)
                } else {
                    plain(Core::with_arguments(CoreKind::Intersection, members))
                };
            }
        }
        let (operators, core) = self.shape(rest);
        wrap(Operator::Readonly, operators, core)
    }

    fn wildcard(&self, items: &[Item]) -> Shape {
        let [mark, bound, rest @ ..] = items else {
            return unknown();
        };
        let tokens = self.tokens(bound.start(), bound.end());
        let name = match tokens.first().map(|t| t.text) {
            Some("extends") => "? extends",
            Some("super") => "? super",
            _ => return unknown(),
        };
        if !mark.is("?") || rest.is_empty() {
            return unknown();
        }
        plain(Core {
            arguments: self.type_ref(rest).into_iter().collect(),
            ..Core::with_name(CoreKind::Named, name.into())
        })
    }

    fn function(&self, items: &[Item]) -> Shape {
        // With type parameters of its own, the names inside mean something only here.
        let [Item::Node(list), arrow, result @ ..] = items else {
            return unknown();
        };
        if list.kind != "formal_parameters" || !arrow.is("=>") {
            return unknown();
        }
        let items = self.items(list, &[]);
        plain(Core {
            arguments: split(inside(&items), ",")
                .into_iter()
                .filter_map(|part| self.element(part))
                .collect(),
            result: self.type_ref(result).map(Box::new),
            ..Core::new(CoreKind::Function)
        })
    }

    /// A parameter of a function type or an element of a tuple. Its label is not a type.
    fn element(&self, part: &[Item]) -> Option<TypeRef> {
        let n = match part {
            [Item::Node(n)] => n,
            // `...T` and `T?`, which were dropped as nodes when T is only a name.
            [dots, rest @ ..] if dots.is("...") => {
                let mut element = self.type_ref(rest)?;
                element.operators.insert(0, Operator::Variadic);
                return Some(element);
            }
            [rest @ .., mark] if mark.is("?") && !rest.is_empty() => {
                let mut element = self.type_ref(rest)?;
                element.operators.insert(0, Operator::Optional);
                return Some(element);
            }
            _ => return self.type_ref(part),
        };
        let items = match n.kind {
            "required_parameter" | "optional_parameter" => self.items(n, &["rest_pattern"]),
            "optional_type" => {
                let items = self.items(n, &[]);
                let mut element = self.type_ref(items.get(..items.len() - 1)?)?;
                element.operators.insert(0, Operator::Optional);
                return Some(element);
            }
            "rest_type" => {
                let items = self.items(n, &[]);
                let mut element = self.type_ref(items.get(1..)?)?;
                element.operators.insert(0, Operator::Variadic);
                return Some(element);
            }
            _ => return self.type_ref(part),
        };
        let written = items.iter().find_map(|i| match i {
            Item::Node(t) if t.kind == "type_annotation" => Some(*t),
            _ => None,
        });
        let mut element = match written {
            Some(annotation) => {
                let inner = self.items(annotation, &[]);
                self.type_ref(inner.get(1..)?)?
            }
            // No type is written. The name must not count as one.
            None => TypeRef {
                text: String::new(),
                position: self.position(n.start, n.end),
                operators: Vec::new(),
                core: Core::new(CoreKind::Unknown),
            },
        };
        if find(&items, "?").is_some() {
            element.operators.insert(0, Operator::Optional);
        }
        if find(&items, "...").is_some() {
            element.operators.insert(0, Operator::Variadic);
        }
        Some(element)
    }
}

/// Put an operator around a type. Saying "or nothing" twice is saying it once.
fn wrap(operator: Operator, mut operators: Vec<Operator>, core: Core) -> Shape {
    let repeated = operator != Operator::Array && operators.contains(&operator);
    let outside_array = operators.iter().position(|o| *o == Operator::Array);
    let same_level = operators
        .iter()
        .position(|o| *o == operator)
        .is_some_and(|at| outside_array.is_none_or(|array| at < array));
    if !(repeated && same_level) {
        operators.insert(0, operator);
    }
    (operators, core)
}

/// Drop parentheses around the whole run, which only group.
fn without_parentheses<'i, 'n, 't, 's>(
    mut items: &'i [Item<'n, 't, 's>],
) -> &'i [Item<'n, 't, 's>] {
    while items.len() > 2 && items[0].is("(") && matching(items, 0) == items.len() - 1 {
        items = &items[1..items.len() - 1];
    }
    items
}

impl Reader<'_> {
    /// Types that are tokens in a Rust tree.
    fn rust_tokens(&self, items: &[Item]) -> Option<Shape> {
        match items {
            [open, close] if open.is("(") && close.is(")") => {
                Some(plain(Core::new(CoreKind::Tuple)))
            }
            [never] if never.is("!") => Some(self.named("!".into())),
            // `fn()` has nothing in it to keep, so it was dropped as a node.
            [name, open, ..] if name.word() == Some("fn") && open.is("(") => {
                Some(self.rust_function(items))
            }
            _ => None,
        }
    }

    /// Node types that only Rust has, or that mean something else there.
    fn rust_shape(&self, node: &Node, items: &[Item]) -> Option<Shape> {
        Some(match node.kind {
            "unit_type" => plain(Core::new(CoreKind::Tuple)),
            "reference_type" => self.reference(items),
            "pointer_type" => match items {
                [_, access, rest @ ..] => {
                    let (mut operators, core) = self.shape(rest);
                    operators.insert(
                        0,
                        match access.word() {
                            Some("mut") => Operator::Mutable,
                            _ => Operator::Const,
                        },
                    );
                    operators.insert(0, Operator::Pointer);
                    (operators, core)
                }
                _ => unknown(),
            },
            "array_type" => {
                let inner = inside(items);
                let semicolon = find(inner, ";");
                let (mut operators, core) = self.shape(&inner[..semicolon.unwrap_or(inner.len())]);
                if let Some([first, .., last] | [first @ last]) =
                    semicolon.map(|at| &inner[at + 1..])
                {
                    let length = self.normalised(first.start(), last.end());
                    operators.insert(0, Operator::Length(length));
                }
                operators.insert(0, Operator::Array);
                (operators, core)
            }
            // `(dyn A + B)` has the node type of a tuple, but only a comma makes one.
            "tuple_type" if find(inside(items), ",").is_none() => self.shape(inside(items)),
            "lifetime" => plain(Core::with_name(
                CoreKind::Literal,
                self.normalised(node.start, node.end),
            )),
            "block" | "negative_literal" => plain(Core::with_name(
                CoreKind::Literal,
                self.normalised(node.start, node.end),
            )),
            "type_binding" => match items {
                [name, equals, rest @ ..] if equals.is("=") && name.word().is_some() => {
                    plain(Core {
                        arguments: self.type_ref(rest).into_iter().collect(),
                        ..Core::with_name(
                            CoreKind::Named,
                            format!("{} =", name.word().unwrap_or_default()),
                        )
                    })
                }
                _ => unknown(),
            },
            "dynamic_type" | "abstract_type" => match items {
                [keyword, rest @ ..] => {
                    let (mut operators, core) = self.shape(rest);
                    operators.insert(0, bound_operator(keyword));
                    (operators, core)
                }
                _ => unknown(),
            },
            "bounded_type" => self.bounds(node),
            "function_type" => self.rust_function(items),
            _ => return None,
        })
    }

    fn reference(&self, items: &[Item]) -> Shape {
        let mut rest = items.get(1..).unwrap_or_default();
        let mut outer = vec![Operator::Reference];
        if let Some(first) = rest.first() {
            let text = self.normalised(first.start(), first.end());
            if text.starts_with('\'') {
                outer.push(Operator::Lifetime(text));
                rest = &rest[1..];
            }
        }
        if rest.first().and_then(Item::word) == Some("mut") {
            outer.push(Operator::Mutable);
            rest = &rest[1..];
        }
        let (operators, core) = self.shape(rest);
        outer.extend(operators);
        (outer, core)
    }

    /// `&'a mut self`: a reference to `Self`.
    pub fn receiver(&self, items: &[Item]) -> Option<TypeRef> {
        let (last, before) = items.split_last()?;
        let mut operators = Vec::new();
        for item in before {
            let text = self.normalised(item.start(), item.end());
            operators.push(match text.as_str() {
                "&" => Operator::Reference,
                "mut" => Operator::Mutable,
                _ => Operator::Lifetime(text),
            });
        }
        let start = items.first()?.start();
        Some(TypeRef {
            text: self.normalised(start, last.end()),
            position: self.position(start, last.end()),
            operators,
            core: Core::with_name(CoreKind::Named, "Self".into()),
        })
    }

    /// `dyn A + B`. The grammar reads it as `(dyn A) + B`, but `dyn` covers all of it.
    fn bounds(&self, node: &Node) -> Shape {
        let mut members = self.members(node, "+");
        let keyword = members.first_mut().and_then(|first| {
            let covers = matches!(
                first.operators.first(),
                Some(Operator::Dynamic | Operator::Opaque)
            );
            covers.then(|| {
                // There is no space in `dyn::a::B`, so take off the keyword itself.
                let bound = first
                    .text
                    .strip_prefix("dyn")
                    .or_else(|| first.text.strip_prefix("impl"));
                if let Some(bound) = bound {
                    first.text = bound.trim_start().to_owned();
                }
                first.operators.remove(0)
            })
        });
        (
            keyword.into_iter().collect(),
            Core::with_arguments(CoreKind::Intersection, members),
        )
    }

    /// `fn(A) -> B` and `Fn(A) -> B`.
    fn rust_function(&self, items: &[Item]) -> Shape {
        let list = items
            .iter()
            .position(|i| i.is_kind(&["parameters"]) || i.is("("));
        // Lifetimes of its own (`for<'a>`) and calling conventions are not modelled.
        let Some((list, name)) = list.and_then(|l| Some((l, self.dotted_name(&items[..l])?)))
        else {
            return unknown();
        };
        let (parameters, after) = match items[list] {
            Item::Node(n) => (self.items(n, &[]), list + 1),
            // Dropped, because it is empty or holds nothing worth keeping, as in `fn(())`.
            Item::Token(_) => {
                let close = matching(items, list);
                (items[list..=close].to_vec(), close + 1)
            }
        };
        let mut core = Core::with_name(CoreKind::Function, name);
        for part in split(inside(&parameters), ",") {
            // The names of parameters do not count.
            let written = match part {
                [Item::Node(n)] if n.kind == "parameter" => self.items(n, &[]),
                other => other.to_vec(),
            };
            let from = find(&written, ":").map_or(0, |colon| colon + 1);
            core.arguments.extend(self.type_ref(&written[from..]));
        }
        core.result = match items.get(after) {
            Some(arrow) if arrow.is("->") => self.type_ref(&items[after + 1..]).map(Box::new),
            Some(_) => return unknown(),
            None => None,
        };
        plain(core)
    }
}

fn bound_operator(keyword: &Item) -> Operator {
    match keyword.word() {
        Some("dyn") => Operator::Dynamic,
        _ => Operator::Opaque,
    }
}
