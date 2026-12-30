# Declarations, types and refactorings: draft spec v1

Status: draft for review, 25 December 2026. Sections 4 and 5 are implemented for Python, Java, TypeScript and Rust in `src/declarations`. Nothing else is. Extends [SPEC.md](SPEC.md) (UAST Schema v0).

## 1. Purpose

Describe what the engine must know about code to recognise a refactoring as well as [RefactoringMiner](https://github.com/tsantalis/RefactoringMiner) does, in more languages, and to say when a refactoring also changes behaviour.

"In line with", "compatible" and "better" mean:

| Word | Meaning here |
| --- | --- |
| In line | On the same commits, precision and recall for a refactoring type are no more than 2 points below RefactoringMiner's |
| Compatible | Our results can be exported in RefactoringMiner's JSON shape, with its type names |
| Better | A result it does not offer, or a higher measured score on cases neither tool was tuned on |

None of these is claimed today.

## 2. What RefactoringMiner provides

No formal specification of its tree was found in the 3.2.1 repository. The facts below come from its source, README and design notes. It is MIT licensed, so its design can be studied and reused with attribution.

| Part | RefactoringMiner | IntentumDiff today |
| --- | --- | --- |
| Shared tree | `LangASTNode` types, used for some languages. Others go straight to its declaration model | UAST: 32 categories in code, 47 planned |
| Declarations | Classes, methods, attributes, parameters, modifiers, annotations | A function or class category, plus facts. No declaration model |
| Types | One `UMLType`. Its own notes record type changes it loses, and a redesign | Raw parser nodes, not modelled |
| Mapping | Many-to-many between old and new nodes | One-to-one |
| Refactorings | 115 types listed in its README | Four kinds produced within a file: `RENAME_SYMBOL`, `RENAME_VARIABLE`, `CHANGE_SIGNATURE`, `EXTRACT_FUNCTION`. Moves, splits and renames across files are separate |
| Purity | Checks 9 method refactorings for overlapping behaviour changes | No verdict |
| Languages | Java, Kotlin, Python, JavaScript, TypeScript, C, C++ | About 75 parsers, at very different depth |

## 3. Layers

Each layer builds on the ones before it. Declarations and types also read the native tree and the source text, because the UAST holds no names. The structures they produce stay separate from the UAST.

Missing detail in one language must not produce a wrong answer in the next layer.

1. **Native tree.** What the parser emits. Unchanged.
2. **UAST.** Categories and roles. Unchanged rule: no names or literals, so it stays safe to share.
3. **Declarations.** Named things, their owner and their signature. **Contains names**, so it is a separate structure and is never added to the UAST.
4. **Types.** The types used by declarations.
5. **Mapping.** Which old parts correspond to which new parts.
6. **Refactorings.** Named, evidenced conclusions drawn from the mapping.

## 4. Declarations

```jsonc
{
  "kind": "method",               // module | class | interface | enum | enum_member | record |
                                  // function | method | constructor | field | parameter |
                                  // variable | type_alias
  "name": "get",                  // null when it has no single name
  "owner": "Store",               // qualified name of the container, or null
  "parent": 4,                    // index of the container in the list; overloads share a name
  "visibility": "public",         // public | protected | internal | private | unknown
  "modifiers": ["static"],        // sorted, from a fixed list
  "annotations": [{ "name": "Override", "arguments": null }],  // null: no parentheses
  "type_parameters": [ /* types */ ],
  "parameters": [ /* declarations, in order */ ],
  "type": { /* section 5; the return type of a callable */ },
  "supertypes": [ /* types */ ],
  "throws": [ /* types */ ],
  "implements": { /* type */ },   // the trait whose impl block holds this member
  "body": { "start_line": 3, "start_col": 4, "end_line": 6, "end_col": 5 },
  "function": null,               // the function a field or variable is bound to
  "position": { "start_line": 2, "start_col": 2, "end_line": 6, "end_col": 5 },
  "name_position": { },
  "known": ["visibility", "type"] // the fields that were determined
}
```

Rules:

1. A field that cannot be filled is absent from `known`. Absent means "not known", never "none".
2. Free functions belong to a `module` declaration, so moves between modules and classes use one rule. The first declaration in a list is always the file.
3. An `impl` block, extension or partial class adds members to the type it names, wherever the block is. `implements` tells members of the same name apart.
4. Positions keep the engine's convention: rows from 0, columns in UTF-8 bytes from 0.
5. The text of a type is normalised. Layout, comments, trailing commas and quote style do not change it. Anything else does.
6. Default values are not carried. The modifier `defaulted` says that there is one.
7. Where the parser reported a syntax error, its position is listed in `syntax_errors`. Declarations near it may be incomplete.

### What each language can fill

| Field | Python | Java | TypeScript | Rust |
| --- | --- | --- | --- | --- |
| `visibility` | By naming convention. Not for `__x__` names or locals | Yes, with the language's defaults. Not for local classes | Yes. Not for locals, or the top level of a file without imports or exports | Yes. Not in traits or their `impl` blocks, where the trait decides, nor for locals |
| `modifiers` | Functions and parameters | Yes | Yes | Functions, parameters, constants and traits |
| `annotations` | Classes and functions | Yes | Classes, members and parameters | Yes: attributes |
| `type_parameters` | Yes | Yes | Yes | Yes, without `where` clauses |
| `parameters` | Yes | Yes. Not for a compact constructor | Yes | Yes |
| `type` | Yes | Yes | Yes. Not for a name inside a typed pattern | Yes |
| `supertypes` | Yes, without keyword arguments | Yes | Yes | Traits only. A type can be given a trait in any file |
| `throws` | Never: the language cannot say | Yes | Never: the language cannot say | Never: errors are in the return type |
| `function` | Lambdas | No | Function and arrow expressions | No |

In Rust a struct or union is a `class`, a trait is an `interface`, and an associated constant is a `field`. The fields of a tuple are named `0`, `1` and so on, as in the language.

Not listed: local variables, unbound lambdas, members of object literals and object types, TypeScript call, construct and index signatures, Python attributes assigned through `self`, and in Rust macros, `where` clauses, the parameters of an `impl` block and the name of a calling convention.

## 5. Types

A type is a **core** inside zero or more **operators**. RefactoringMiner's December 2026 design note reached the same shape after text comparison lost real changes.

```jsonc
{
  "text": "List<String>[]",
  "position": { },
  "operators": ["array"],              // outermost first: nullable | optional | readonly |
                                       // array | variadic | reference | pointer | mutable |
                                       // const | dynamic | opaque |
                                       // { "lifetime": "'a" } | { "length": "4" }
  "core": {
    "kind": "named",                   // named | tuple | function | union | intersection |
                                       // literal | unknown
    "name": "List",
    "arguments": [ /* types */ ],      // members, elements or parameters, by kind
    "result": { /* type */ }           // of a function
  }
}
```

`&'a mut [T; 4]` is `reference`, `lifetime`, `mutable`, `array` and `length` around `T`. `volatile` is an operator for languages that are not implemented yet.

Rules:

1. Build types from parser nodes, never by splitting text. Where a component dropped a leaf, its token is read back only if it is one plain name.
2. Compare the **cores** to decide whether two declarations match. Compare **everything** to decide whether the type changed.
3. An `unknown` core keeps its normalised source text. Two different texts are a change.
4. Spellings are equal only within one language, and only by these rules:
   - Python: `Optional[X]`, `X | None` and `Union[X, None]`, also with `typing.` in front. A quoted name such as `"Item"` equals `Item`.
   - TypeScript: the place of `null` and `undefined` in a union. Labels in tuples and parameter names in function types do not count.
   - Rust: names of parameters in function types do not count.
   - Python and TypeScript: a union inside a union.
   - All: parentheses that only group.
   - The order of the other members of a union counts. So do names: `List` and `list` differ, and so do `Date` and `java.util.Date`.

### What stays unknown

| Language | Unknown |
| --- | --- |
| Python | Calls and other expressions, quoted text that is more than a name, the values in `Annotated` |
| Java | Arrays of a primitive type other than `boolean`, until a component is pinned that keeps them. Annotated types |
| TypeScript | Object types, `keyof`, `typeof`, indexed, conditional and mapped types, type predicates, template strings with a type in them, functions with type parameters |
| Rust | Qualified paths such as `<T as X>::Y`, `for<'a>` types, function pointers with a calling convention or `unsafe`, macros, `?Sized` |

## 6. Mapping

```jsonc
{
  "old": ["0.2.1", "0.4.1"],   // one or more old nodes
  "new": ["0.1.1"],            // one or more new nodes
  "relation": "same",          // same | changed
  "replacements": [            // what differs inside a changed pair
    { "kind": "variable", "old": "i", "new": "k" }
  ]
}
```

Rules:

1. Both sides may hold several nodes. Two duplicates replaced by one extracted function is a two-to-one mapping.
2. The existing one-to-one result stays available, so current consumers do not change.
3. Work is bounded. When the limit is reached the result says so.
4. The same input always gives the same mapping.

## 7. Refactoring records

```jsonc
{
  "type": "EXTRACT_FUNCTION",
  "old": [{ "path": "a.py", "position": { }, "role": "source" }],
  "new": [{ "path": "a.py", "position": { }, "role": "extracted" }],
  "mappings": [0, 3],
  "behaviour": "changed",      // unchanged_by_rule | changed | unknown
  "behaviour_evidence": ["literal 2 became 3 inside the moved code"],
  "changes": [4]               // the ordinary changes this record explains
}
```

Rules:

1. **A refactoring never hides a change.** Every difference inside the moved or extracted code is still reported.
2. `unchanged_by_rule` needs a named rule for every replacement. It is not a claim that the whole program behaves the same.
3. If any replacement has no rule, the answer is `unknown`.
4. No record is better than a doubtful one. Show the plain changes instead.

### Order of work

| Tier | Types | Needs |
| --- | --- | --- |
| 1 | Extract and inline function, extract and inline variable, rename function, parameter, field, class and variable, move function | Declarations, mapping |
| 2 | Pull up, push down, extract and move, move and rename, add, remove and reorder parameter, change of parameter, return, field and variable type | Types, class hierarchy |
| 3 | Extract, split and merge of classes and functions, modifier and annotation changes, thrown types | Many-to-many mapping |
| 4 | Loop to pipeline, conditional to ternary, split and merge conditionals, other rewrites | A rule for each rewrite |
| Later | Test-framework types, and types that exist only in Java | Demand |

## 8. Compatibility export

| RefactoringMiner JSON | Source here |
| --- | --- |
| `type` | A fixed name table, such as `EXTRACT_FUNCTION` to `Extract Method` |
| `leftSideLocations`, `rightSideLocations` | `old`, `new` |
| `startLine`, `endLine` | Row plus 1 |
| `startColumn`, `endColumn` | Converted from UTF-8 bytes. The exact convention must be checked against real output, including non-ASCII lines |
| `codeElementType` | A fixed table from `kind` |
| `description`, `codeElement` | Generated here. Wording is not promised to be identical |

A type with no RefactoringMiner name is left out of the export and counted in a summary. `behaviour` is an extra field.

## 9. Conformance

A language supports a layer only when all of these hold:

- Reformatting a file does not change its declarations, types or mapping
- Every declaration position selects the declaration's own text
- `known` is documented for the language
- Each tier 1 type has at least five true cases and five look-alikes that must not be reported
- Precision and recall are published with their denominators

## 10. Open questions

1. Should the declaration model live in intentumdiff-ast or in core? This draft assumes intentumdiff-ast, with core as the user.
2. Should `behaviour` start as experimental in the public output?
3. Which languages come first? This draft assumes Python, Java and TypeScript.

## Out of scope

Diffs between two languages, such as Java to Kotlin. C# and Rust, where RefactoringMiner has design work under way but does not list support.
