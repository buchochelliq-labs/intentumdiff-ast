//! Declarations: the named things in a file, who owns them, and their signature.
//!
//! The UAST deliberately holds no names, so it cannot say which class owns a method or what
//! its parameters are. Recognising a moved or renamed declaration needs exactly that, so it
//! lives here, in a SEPARATE structure. Nothing in this module is ever added to a
//! [`crate::UastNode`]: a UAST stays safe to share, a [`Declarations`] is not.
//!
//! # Where the detail comes from
//!
//! Parser components prune their trees. Plain keywords (`static`, `readonly`) never reach the
//! tree, and neither do many leaves: Java's `int`, a TypeScript field's name, an empty body.
//! What survives is every node's position. So the readers walk a node's children AND the
//! source tokens between them, which gives the same answer for a pruned tree and a full one,
//! and needs no change to any parser component.
//!
//! # Not known is not the same as none
//!
//! [`Declaration::known`] lists the fields that were actually determined. An empty or `None`
//! field that is listed means "there is none"; one that is not listed means "not known".
//! [`known_fields`] gives what each language can fill for each kind.
//!
//! # Types
//!
//! A [`TypeRef`] is a type as written and as structure. [`TypeChange::between`] compares two.
//!
//! # What is not reported
//!
//! Local variables, lambdas that are not bound to a name, members of object literals and of
//! object types, TypeScript call, construct and index signatures, attributes assigned through
//! `self` in Python, and in Rust macros, `where` clauses and the parameters of an `impl` block.

mod java;
mod python;
mod rust;
mod source;
mod types;
mod typescript;

use crate::SourceTree;
use serde::{Deserialize, Serialize};
use source::Reader;

pub use types::{Core, CoreKind, Operator, TypeChange, TypeRef};

/// A half-open range in the source. Rows count from 0; columns count UTF-8 bytes from 0.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub struct Position {
    pub start_line: u32,
    pub start_col: u32,
    pub end_line: u32,
    pub end_col: u32,
}

/// A [`SourceTree`] that also knows its columns.
///
/// [`crate::Span`] carries bytes and rows, and the engine's nodes carry rows and columns, so
/// neither can be derived from the other without the source.
pub trait PositionedTree: SourceTree {
    fn position(&self) -> Position;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum DeclarationKind {
    /// The file itself, or a TypeScript namespace or `declare module` block.
    Module,
    Class,
    /// Also a Java annotation type, which the language defines as a kind of interface.
    Interface,
    Enum,
    EnumMember,
    Record,
    Function,
    Method,
    Constructor,
    Field,
    Parameter,
    /// A name bound at module level.
    Variable,
    TypeAlias,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Visibility {
    Public,
    Protected,
    /// Visible within the package (Java's default) or by convention (Python's `_name`).
    Internal,
    Private,
    Unknown,
}

/// The fixed list of modifiers. The order here is the order they are reported in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Modifier {
    Abstract,
    Accessor,
    Async,
    Const,
    Declare,
    /// Java `default` methods and TypeScript `export default`.
    Default,
    /// A parameter or annotation element with a default value. The value is not carried.
    Defaulted,
    /// TypeScript `x!: T`.
    Definite,
    Export,
    /// Rust `extern`. The calling convention is not carried.
    Extern,
    Final,
    Generator,
    Getter,
    KeywordOnly,
    /// Python `**kwargs`.
    KeywordVariadic,
    /// Rust `mut` on a static or on the name of a parameter.
    Mutable,
    Native,
    NonSealed,
    /// TypeScript `x?`.
    Optional,
    Override,
    PositionalOnly,
    Readonly,
    Sealed,
    Setter,
    /// Also a Rust function in a trait or `impl` block that has no receiver.
    Static,
    Strictfp,
    Synchronized,
    Transient,
    Unsafe,
    /// TypeScript `var`, as opposed to `let`.
    Var,
    /// `int... x`, `*args`, `...rest`. The type is that of the written annotation.
    Variadic,
    Volatile,
}

/// The fields of a [`Declaration`] that a language may or may not be able to fill.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Field {
    Visibility,
    Modifiers,
    Annotations,
    TypeParameters,
    Parameters,
    Type,
    Supertypes,
    Throws,
    Body,
    Function,
}

/// An annotation or decorator.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Annotation {
    pub name: String,
    /// The normalised text between the parentheses. `None` when there are no parentheses,
    /// which for a decorator is a different program from an empty pair.
    pub arguments: Option<String>,
}

/// One declaration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Declaration {
    pub kind: DeclarationKind,
    /// `None` when it has no single name: a Python or TypeScript file, an anonymous class, a
    /// destructured parameter.
    pub name: Option<String>,
    /// Dotted name of the container. `None` when the container is a file without a name.
    /// A container that has no name appears as `<anonymous>`.
    pub owner: Option<String>,
    /// Index of the container in [`Declarations::items`]. Unlike `owner` it is unambiguous
    /// when two overloads share a name. For a member of a Rust `impl` block this is the type if
    /// it is declared in the same module, and otherwise the module that holds the block. `None` for the file, for parameters, and for
    /// [`Declaration::function`].
    pub parent: Option<usize>,
    pub visibility: Visibility,
    /// Sorted, without duplicates.
    pub modifiers: Vec<Modifier>,
    pub annotations: Vec<Annotation>,
    pub type_parameters: Vec<TypeRef>,
    /// In order. For a Java record these are its components.
    pub parameters: Vec<Declaration>,
    /// The return type of a callable, the aliased type of an alias, otherwise the declared
    /// type. `None` with [`Field::Type`] known means that no type is written.
    #[serde(rename = "type")]
    pub ty: Option<TypeRef>,
    pub supertypes: Vec<TypeRef>,
    pub throws: Vec<TypeRef>,
    /// The trait whose `impl` block this member is in. One type can have several members of
    /// the same name this way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub implements: Option<TypeRef>,
    pub body: Option<Position>,
    /// The function a field or variable is bound to, as in `const f = (x) => x`. Kept apart
    /// from the declaration so that a type written on the variable is not lost.
    pub function: Option<Box<Declaration>>,
    /// From the first annotation or modifier to the end. One name out of several in a single
    /// statement (`int a, b;`) selects its own part, where the grammar gives it one.
    pub position: Position,
    pub name_position: Option<Position>,
    /// The optional fields that were determined, sorted.
    pub known: Vec<Field>,
}

impl Declaration {
    fn new(kind: DeclarationKind, language: Language, position: Position) -> Self {
        Declaration {
            kind,
            name: None,
            owner: None,
            parent: None,
            visibility: Visibility::Unknown,
            modifiers: Vec::new(),
            annotations: Vec::new(),
            type_parameters: Vec::new(),
            parameters: Vec::new(),
            ty: None,
            supertypes: Vec::new(),
            throws: Vec::new(),
            implements: None,
            body: None,
            function: None,
            position,
            name_position: None,
            known: fields(language, kind).to_vec(),
        }
    }

    pub fn knows(&self, field: Field) -> bool {
        self.known.contains(&field)
    }

    fn forget(&mut self, field: Field) {
        self.known.retain(|f| *f != field);
    }

    /// Put the fields in their canonical order, and stop claiming what was not determined.
    fn finish(&mut self) {
        self.modifiers.sort_unstable();
        self.modifiers.dedup();
        if self.visibility == Visibility::Unknown {
            self.forget(Field::Visibility);
        }
    }

    fn clear_positions(&mut self) {
        self.position = Position::default();
        self.name_position = self.name_position.map(|_| Position::default());
        self.body = self.body.map(|_| Position::default());
        for t in self
            .type_parameters
            .iter_mut()
            .chain(&mut self.supertypes)
            .chain(&mut self.throws)
            .chain(&mut self.ty)
            .chain(&mut self.implements)
        {
            t.clear_positions();
        }
        for p in &mut self.parameters {
            p.clear_positions();
        }
        if let Some(f) = &mut self.function {
            f.clear_positions();
        }
    }
}

/// Every declaration in a file, in source order. The first is always the file itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Declarations {
    pub language: String,
    pub items: Vec<Declaration>,
    /// Where the parser said it could not read the source. A declaration in or next to one of
    /// these may be missing or incomplete, whatever its `known` says. Some components drop
    /// these nodes, so an empty list is no proof that the file is valid.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub syntax_errors: Vec<Position>,
}

impl Declarations {
    /// A copy with every position zeroed. Two layouts of the same code compare equal this way.
    pub fn without_positions(&self) -> Declarations {
        let mut copy = self.clone();
        copy.items.iter_mut().for_each(Declaration::clear_positions);
        copy.syntax_errors.fill(Position::default());
        copy
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DeclarationError {
    /// No mapping for this language. Never an empty list, which would read as "no declarations".
    UnsupportedLanguage(String),
    /// A node's position is not in the source, so the tree belongs to other text.
    PositionOutsideSource(Position),
}

impl std::fmt::Display for DeclarationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DeclarationError::UnsupportedLanguage(l) => {
                write!(f, "no declaration mapping for language {l:?}")
            }
            DeclarationError::PositionOutsideSource(p) => write!(
                f,
                "node position {}:{}-{}:{} is outside the source",
                p.start_line, p.start_col, p.end_line, p.end_col
            ),
        }
    }
}

impl std::error::Error for DeclarationError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Language {
    Python,
    Java,
    TypeScript,
    Rust,
}

impl Language {
    fn from_id(id: &str) -> Option<Self> {
        Some(match id {
            "python" => Language::Python,
            "java" => Language::Java,
            "typescript" | "tsx" => Language::TypeScript,
            "rust" => Language::Rust,
            _ => return None,
        })
    }
}

/// The optional fields that `language` can fill for `kind`, or `None` for a language without
/// a mapping. A single declaration may know fewer: see [`Declaration::known`].
pub fn known_fields(language: &str, kind: DeclarationKind) -> Option<&'static [Field]> {
    Language::from_id(language).map(|l| fields(l, kind))
}

fn fields(language: Language, kind: DeclarationKind) -> &'static [Field] {
    use DeclarationKind as K;
    use Field::*;
    match (language, kind) {
        // Python has no way to declare what a function raises, so `throws` is never known.
        (Language::Python, K::Class) => &[
            Visibility,
            Modifiers,
            Annotations,
            TypeParameters,
            Supertypes,
            Body,
        ],
        (Language::Python, K::Function | K::Method | K::Constructor) => &[
            Visibility,
            Modifiers,
            Annotations,
            TypeParameters,
            Parameters,
            Type,
            Body,
        ],
        (Language::Python, K::Parameter) => &[Modifiers, Type],
        (Language::Python, K::Field | K::Variable) => &[Visibility, Type, Function],
        (Language::Python, K::TypeAlias) => &[Visibility, TypeParameters, Type],

        (Language::Java, K::Class | K::Interface | K::Enum) => &[
            Visibility,
            Modifiers,
            Annotations,
            TypeParameters,
            Supertypes,
            Body,
        ],
        (Language::Java, K::Record) => &[
            Visibility,
            Modifiers,
            Annotations,
            TypeParameters,
            Parameters,
            Supertypes,
            Body,
        ],
        (Language::Java, K::EnumMember) => &[Visibility, Modifiers, Annotations, Body],
        (Language::Java, K::Method) => &[
            Visibility,
            Modifiers,
            Annotations,
            TypeParameters,
            Parameters,
            Type,
            Throws,
            Body,
        ],
        (Language::Java, K::Constructor) => &[
            Visibility,
            Modifiers,
            Annotations,
            TypeParameters,
            Parameters,
            Throws,
            Body,
        ],
        (Language::Java, K::Field) => &[Visibility, Modifiers, Annotations, Type],
        (Language::Java, K::Parameter) => &[Modifiers, Annotations, Type],

        (Language::TypeScript, K::Class) => &[
            Visibility,
            Modifiers,
            Annotations,
            TypeParameters,
            Supertypes,
            Body,
        ],
        (Language::TypeScript, K::Interface) => {
            &[Visibility, Modifiers, TypeParameters, Supertypes, Body]
        }
        (Language::TypeScript, K::Enum | K::Module) => &[Visibility, Modifiers, Body],
        (Language::TypeScript, K::EnumMember) => &[Visibility],
        (Language::TypeScript, K::Function) => &[
            Visibility,
            Modifiers,
            TypeParameters,
            Parameters,
            Type,
            Body,
        ],
        (Language::TypeScript, K::Method | K::Constructor) => &[
            Visibility,
            Modifiers,
            Annotations,
            TypeParameters,
            Parameters,
            Type,
            Body,
        ],
        (Language::TypeScript, K::Field) => &[Visibility, Modifiers, Annotations, Type, Function],
        (Language::TypeScript, K::Parameter) => &[Visibility, Modifiers, Annotations, Type],
        (Language::TypeScript, K::Variable) => &[Visibility, Modifiers, Type, Function],
        (Language::TypeScript, K::TypeAlias) => &[Visibility, Modifiers, TypeParameters, Type],

        // A trait can be implemented anywhere, so the supertypes of a struct are never known.
        (Language::Rust, K::Class | K::Enum) => &[Visibility, Annotations, TypeParameters, Body],
        (Language::Rust, K::Interface) => &[
            Visibility,
            Modifiers,
            Annotations,
            TypeParameters,
            Supertypes,
            Body,
        ],
        (Language::Rust, K::Module) => &[Visibility, Annotations, Body],
        (Language::Rust, K::EnumMember) => &[Visibility, Annotations],
        (Language::Rust, K::Function | K::Method) => &[
            Visibility,
            Modifiers,
            Annotations,
            TypeParameters,
            Parameters,
            Type,
            Body,
        ],
        (Language::Rust, K::Parameter) => &[Modifiers, Annotations, Type],
        (Language::Rust, K::Field | K::Variable) => &[Visibility, Modifiers, Annotations, Type],
        (Language::Rust, K::TypeAlias) => &[Visibility, Annotations, TypeParameters, Type],
        _ => &[],
    }
}

/// List the declarations of a file.
///
/// `tree` is what the parser emitted for `source`, pruned or not.
pub fn declarations<T: PositionedTree>(
    tree: &T,
    source: &str,
    language: &str,
) -> Result<Declarations, DeclarationError> {
    let lang = Language::from_id(language)
        .ok_or_else(|| DeclarationError::UnsupportedLanguage(language.to_owned()))?;
    let reader = Reader::new(source, lang);
    let root = reader.load(tree)?;
    let mut out = Collector {
        reader: &reader,
        language: lang,
        items: vec![Declaration::new(
            DeclarationKind::Module,
            lang,
            reader.position(root.start, root.end),
        )],
    };
    // The file: it has a body in no useful sense, and nothing written says who may see it.
    out.items[0].known.clear();
    match lang {
        Language::Python => python::read(&mut out, &root),
        Language::Java => java::read(&mut out, &root),
        Language::TypeScript => typescript::read(&mut out, &root),
        Language::Rust => rust::read(&mut out, &root),
    }
    Ok(Declarations {
        language: language.to_owned(),
        items: out.items,
        syntax_errors: reader.syntax_errors(&root),
    })
}

struct Collector<'a> {
    reader: &'a Reader<'a>,
    language: Language,
    items: Vec<Declaration>,
}

impl Collector<'_> {
    fn declare(&self, kind: DeclarationKind, start: usize, end: usize) -> Declaration {
        Declaration::new(kind, self.language, self.reader.position(start, end))
    }

    /// Record `declaration` as a member of `parent` and return its index.
    fn push(&mut self, mut declaration: Declaration, parent: usize) -> usize {
        declaration.finish();
        declaration.parent = Some(parent);
        declaration.owner = self.qualified_name(parent);
        self.items.push(declaration);
        self.items.len() - 1
    }

    fn qualified_name(&self, index: usize) -> Option<String> {
        let item = &self.items[index];
        let name = match (&item.name, item.parent) {
            (Some(name), _) => name.as_str(),
            (None, None) => return None,
            (None, Some(_)) => "<anonymous>",
        };
        Some(match &item.owner {
            Some(owner) => format!("{owner}.{name}"),
            None => name.to_owned(),
        })
    }
}
