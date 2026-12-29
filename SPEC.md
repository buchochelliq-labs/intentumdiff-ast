# UAST Schema v0

The canonical vocabulary. One normalised category for many language-specific node types, so
a Python `def`, a Java `public static void` and a Rust `fn` are all `FunctionDeclaration`.

## Why a canonical AST at all

A tree-sitter CST is *per grammar*. `if_statement` in Python and `if_expression` in Rust are
different node types for the same idea, and every consumer that wants to reason across
languages ends up re-deriving the mapping. IntentumDiff derived it three separate times —
in the diff engine, in the fact predicates, and again in the shape skeleton — which is the
signal that it wanted to be a layer.

Prior art solved this the same way. [Babelfish](https://docs.sourced.tech/babelfish)
(UAST, GPL-3.0), [Semgrep](https://semgrep.dev)'s `AST_generic` (LGPL-2.1) and
[srcML](https://www.srcml.org) (GPL-3.0) all normalise to a shared vocabulary. None is
reusable here — Semgrep is OCaml, Babelfish is Go, srcML is C++ and covers four languages,
and two of the three are copyleft, which an MIT open-core product cannot take on. The
*design* is worth borrowing even where the code is not.

## Design rules

1. **Category, not syntax.** A node's category says what it *means*, never how it was
   spelled. `unless x` and `if not x` both normalise to a conditional with a negated test.
2. **Structure is preserved, content is not.** Node kinds and nesting are carried; names and
   literals are NOT part of a category. Where a consumer needs identifiers it reads them
   from the node it came from, so a UAST alone is safe to send somewhere a raw AST is not.
3. **Lossy is allowed, lying is not.** A construct with no category is `Unknown` and keeps
   its native type. Never force a bad fit — a wrong category is worse than an honest gap,
   because downstream reasoning cannot tell it was a guess.
4. **Additive versioning.** Categories are only ever added. Consumers must ignore unknown
   categories rather than fail, so a newer producer cannot break an older reader. Which
   category a node type maps to can be corrected when it was wrong.
5. **Wrappers collapse.** `block`, `body`, `expression_statement` and similar grammar
   scaffolding carry no category; their children splice into the parent. This is what makes
   the same code produce the same UAST across grammars and across reformatting. Collapsing
   never deletes: a statement the parser did not break down has no children to take its place,
   so it stays, as `Unknown`.
6. **A name is read in its language, and in its place.** `attribute` is `a.b` in Python, an
   annotation in Rust and an attribute in HTML. Haskell calls both a definition and the type
   `Int -> Int` a `function`; the children say which.

## The vocabulary

47 categories in eight groups, and the markup and document names listed after them. `TIER` marks the first tranche — the minimum that makes
structural intent legible.

Implemented so far: all of tier 1; tier 2 except `VariableDeclaration`; and from tier 3 `Break`,
`Continue`, `Assertion`, `IndexAccess`, `MemberAccess`, `Cast`, `Annotation` and `Comment`. The code
uses broader or shorter names for some of the table's rows: `Literal` for the four scalar literals,
`Sequence` and `Mapping` also for collection literals in code, `Import` for `ImportDeclaration`, and
`ClassDeclaration` for enums. A variable binding is an `Assignment`.

Most grammars emit one `binary_expression` for `+` and `==` alike, so such a node is a
`BinaryOperation`; `Comparison` and `LogicalOperation` are used only where the grammar's node type
names the kind.

Lists that only hold arguments, parameters or type arguments stay `Unknown` on purpose: they have
no meaning beyond their members, and collapsing them would mix a call's arguments with its target.
So do single `case` arms.

### Declarations
| Category | Tier | Covers |
|---|---|---|
| `FunctionDeclaration` | **1** | function, method, lambda, closure, procedure |
| `ClassDeclaration` | **1** | class, struct, record, object, trait, interface |
| `VariableDeclaration` | 2 | let/var/const binding with an initialiser |
| `ParameterDeclaration` | 2 | one formal parameter |
| `FieldDeclaration` | 3 | class/struct member |
| `TypeDeclaration` | 3 | typedef, type alias, generic parameter |
| `EnumDeclaration` | 3 | enum and its variants |
| `ModuleDeclaration` | 3 | module, namespace, package |
| `ImportDeclaration` | 2 | import, use, require, include |
| `ExportDeclaration` | 3 | export, public re-export |

### Control flow
| Category | Tier | Covers |
|---|---|---|
| `Conditional` | **1** | if/elif/else, ternary, guard, unless |
| `Loop` | **1** | for, while, do-while, repeat, comprehension |
| `Switch` | 2 | switch, match, case, when |
| `Return` | **1** | return, implicit tail return |
| `Break` | 3 | break, last |
| `Continue` | 3 | continue, next |
| `Goto` | 3 | goto, labelled jump |
| `Yield` | 2 | yield, yield from |
| `Await` | 2 | await, .await |

### Error handling
| Category | Tier | Covers |
|---|---|---|
| `TryBlock` | **1** | try, begin/rescue, do/catch |
| `CatchClause` | 2 | catch, except, rescue |
| `FinallyClause` | 2 | finally, ensure |
| `Throw` | 2 | throw, raise, panic |
| `Assertion` | 3 | assert, precondition |

### Operations
| Category | Tier | Covers |
|---|---|---|
| `Call` | **1** | function/method/constructor invocation |
| `Assignment` | **1** | =, +=, destructuring bind, mutation |
| `UnaryOperation` | 2 | not, negate, dereference |
| `BinaryOperation` | 2 | arithmetic, concatenation |
| `Comparison` | 2 | ==, !=, <, >, is, in |
| `LogicalOperation` | 2 | and, or, xor, short-circuit |
| `IndexAccess` | 3 | a[i], slice |
| `MemberAccess` | 3 | a.b, a->b, a::b |
| `Cast` | 3 | type cast, coercion |

### Literals
| Category | Tier | Covers |
|---|---|---|
| `StringLiteral` | 2 | string, char, template, heredoc |
| `NumericLiteral` | 2 | int, float, hex, decimal |
| `BooleanLiteral` | 2 | true/false |
| `NullLiteral` | 2 | null, nil, None, undefined |
| `CollectionLiteral` | 2 | list, array, tuple, set |
| `MapLiteral` | 2 | dict, object, map, record |

### Structured data
| Category | Tier | Covers |
|---|---|---|
| `KeyValuePair` | 2 | mapping entry (YAML/JSON/TOML/INI) |
| `Mapping` | 2 | mapping container |
| `Sequence` | 2 | ordered collection |
| `ResourceBlock` | 2 | declarative block (HCL, K8s, CFN) |
| `Attribute` | 2 | attribute inside a resource block |

Markup and documents use `Element` and `Attribute` (XML, HTML, JSX), `Section` and `Heading`,
`Paragraph`, `ListItem`, `CodeBlock` and `Text`:

- An element owns its attributes and its ordered children. Its opening tag is scaffolding, so XML,
  HTML and JSX give one shape. An `Attribute` is not a `KeyValuePair`, because an element is not a
  `Mapping`.
- `Text` is a run of text between tags or commands, in JSX, Vue, Svelte, Astro and LaTeX. The LaTeX
  parser gives commands it does not know as text too. The XML and HTML parsers give no text nodes.
- A Markdown `Section` holds one `Heading`, its content and its subsections. The parser already
  nests sections by heading level; the MDX, AsciiDoc and LaTeX parsers do not, and there a
  `Section` is the heading line alone.
- The same document in JSON and YAML gives one tree. In TOML the parser puts a pair's key in its
  label, not in a node, so a TOML pair has one child where a JSON pair has two.

### References
| Category | Tier | Covers |
|---|---|---|
| `Identifier` | 2 | name reference |
| `TypeReference` | 3 | a type used, not declared |
| `Annotation` | 3 | decorator, attribute, annotation |

### Other
| Category | Tier | Covers |
|---|---|---|
| `Comment` | 3 | comment, docstring |
| `Unknown` | **1** | no category applies; native type retained |

## Node shape

```jsonc
{
  "category": "Conditional",
  "native_type": "if_statement",   // provenance: what the grammar called it
  "language": "python",
  "children": [ /* UastNode */ ],
  "props": { "negated": true }     // category-specific, structural only
}
```

`native_type` is kept deliberately: Babelfish's most-copied decision was retaining the
native AST *alongside* the universal one, so a consumer that needs grammar detail is never
forced back to re-parsing.

## Early exits

A `Return` has the role `EarlyExit` when something in its own function would still have run:

- each function, lambda and method has its own control flow, so code around a definition never
  makes a return inside it early;
- the branches of an `if`, `switch` or `try` are alternatives, so code in another branch does not
  count as following;
- a return inside a loop is early, because it skips the remaining iterations;
- comments, `catch` and `finally` do not count as following code.

Where a parser lists a function's statements beside the function instead of inside it (Kotlin, in
part), nothing is claimed.

## Source text

A UAST carries no names and no source text unless a `TokenPolicy` permits it. Under a policy:

- a node carries its token only if its category is permitted;
- a token that contains the text of a denied node beneath it is withheld, so permitting assignments
  and denying literals does not disclose the literal inside an assignment;
- denying a category from `TokenPolicy::all()` also stops `Unknown` nodes, because a node the
  vocabulary cannot name may be exactly what was denied.

Categories, roles and structure are the same under every policy. Where a grammar has no syntax for
declarations (Elixir, Clojure), the first word of a form is read to categorise it, and is not kept.

## Stability

Two files that differ only by formatting MUST produce identical UAST. That is the property
every consumer relies on — it is what makes a UAST diff mean "the code changed" rather than
"the file moved". It is also why wrapper collapse is a rule and not an optimisation.
