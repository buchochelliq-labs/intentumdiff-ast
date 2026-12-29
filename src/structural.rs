//! Context-derived roles: the ones a node type alone cannot prove.
//!
//! [`roles_for_native`](crate::roles_for_native()) handles what the TYPE proves —
//! `arrow_function` is `Anonymous`, full stop. This module handles what needs the
//! surrounding tree: whether a condition is negated, and whether a return exits early.
//!
//! # Why this seam exists
//!
//! Before this, `Negated` was set only where the GRAMMAR spelled it (`unless_statement`,
//! `guard_statement`). So guard-clause detection worked in Ruby and Swift and failed in
//! Python, Go, Java, JavaScript and Rust — which is to say it failed. `if not x: return`
//! and `if x: return` were indistinguishable, and that distinction is the whole difference
//! between an explainer saying *"added a guard clause"* and *"added a conditional"*.
//!
//! # Reading source is not the same as carrying it
//!
//! Negation detection inspects operator text (`!`, `not`) via
//! [`SourceTree::token`]. That is deliberate and is NOT governed
//! by [`TokenPolicy`](crate::TokenPolicy):
//!
//! - **Deriving** structure from source is always allowed — the result is a boolean role.
//! - **Carrying** source into the output is what the policy governs.
//!
//! Conflating the two would make role accuracy depend on a privacy setting, so a
//! cloud-safe UAST would silently become a worse UAST. Roles are structural facts; they
//! must not vary with disclosure.

#[cfg(doc)]
use crate::Role;
use crate::{Category, SourceTree};

/// Operator spellings that negate, across the grammars.
///
/// Token-based because node types are ambiguous here: C-family grammars emit
/// `unary_expression` for both `!x` and `-x`, so the type alone cannot decide.
const NEGATION_TOKENS: [&str; 6] = ["!", "not", "NOT", "Not", "!=", "isnt"];

/// Node types that are inherently a negation, whatever their operator text.
const NEGATION_TYPES: [&str; 4] = ["not_operator", "negated_expression", "not", "unless"];

fn is_negation<T: SourceTree>(node: &T) -> bool {
    if NEGATION_TYPES.contains(&node.node_type()) {
        return true;
    }
    // `!=` and `is not` negate a comparison; a bare `-` does not. Only trust the token when
    // the node is operator-shaped, so an identifier literally named "not" cannot trip it.
    let operator_shaped = node.node_type().contains("unary")
        || node.node_type().contains("operator")
        || node.node_type().contains("comparison");
    operator_shaped
        && node
            .token()
            .is_some_and(|t| NEGATION_TOKENS.contains(&t.trim()))
}

/// True when a conditional's test is negated.
///
/// Scans only the condition side. Descending the whole subtree would find any `!` in the
/// body and call the guard negated, which is worse than not detecting it — a wrong role is
/// indistinguishable from a right one downstream.
pub(crate) fn condition_is_negated<T: SourceTree>(conditional: &T) -> bool {
    // The test is whatever precedes the body; grammars vary, so scan children shallowly and
    // stop at the first block-like child rather than assuming a field name.
    for child in conditional.children() {
        let t = child.node_type();
        if crate::is_wrapper_type(t) {
            break; // reached the body — everything after this is not the condition
        }
        if is_negation(child) {
            return true;
        }
        // One level down: `not (a and b)` wraps the negation in a parenthesised expression.
        for grandchild in child.children() {
            if is_negation(grandchild) {
                return true;
            }
        }
    }
    false
}

/// Which children are in tail position: nothing in the enclosing function runs after them.
///
/// A `Return` that is NOT in tail position skips something, which is exactly what makes it
/// an [`EarlyExit`](Role::EarlyExit).
///
/// ```text
/// def f(x):          children = [if, return]
///     if not x:        `return work(x)` follows  -> not tail -> its return is early
///         return None
///     return work(x)   nothing follows           -> tail     -> not early
/// ```
///
/// A conditional return with nothing after it is deliberately NOT an early exit: it skips
/// nothing, so calling it "early" would overstate what the code does.
///
/// This is decided on the SOURCE tree, while branch bodies are still separate nodes. Once
/// `if (x) { return a } else { return b }` has collapsed to `[x, return, return]`, nothing
/// says the two returns are alternatives.
pub(crate) fn tail_positions<T: SourceTree>(
    parent: &T,
    category: Option<Category>,
    children: &[&T],
    language: &str,
    in_tail: bool,
) -> Vec<bool> {
    // Some hand-written parsers list a function's statements beside it instead of inside it
    // (Kotlin, and the generic fallback). Which function such a return belongs to is lost, so
    // nothing is claimed about it. A return directly in a class body can mean nothing else.
    let owner_lost = match category {
        Some(Category::ClassDeclaration) => true,
        Some(Category::File) => matches!(language, "kotlin" | "generic"),
        _ => false,
    };
    if owner_lost {
        return vec![true; children.len()];
    }
    let base = match category {
        // A function has its own control flow. What follows its DEFINITION does not run
        // after its last statement, so nothing outside may make an inner return early.
        Some(Category::FunctionDeclaration) => true,
        _ if parent.node_type() == "async_block" => true,
        // A return inside a loop skips the remaining iterations.
        Some(Category::Loop) => false,
        _ => in_tail,
    };
    let whole_branch = |child: &T| {
        let native = child.node_type();
        let body = crate::is_wrapper_type(native);
        match category {
            // In `if`, `try` and `switch`, whatever comes after a body is another branch. A
            // bare `return` is a whole branch too: `if (x) return a; else return b;`.
            Some(Category::Conditional | Category::TryBlock | Category::Switch) => {
                body || crate::categorize(native, language) == Category::Return
            }
            // Nothing runs after a function's body. Lua lists the `local` of
            // `local function` there.
            Some(Category::FunctionDeclaration) => {
                body && !matches!(native, "expression_statement" | "statement")
            }
            _ => false,
        }
    };
    let mut out = vec![false; children.len()];
    let mut nothing_follows = base;
    for (i, child) in children.iter().enumerate().rev() {
        out[i] = nothing_follows || (base && whole_branch(child));
        if !runs_nothing(*child, language) {
            nothing_follows = false;
        }
    }
    out
}

/// True for a sibling that does not run after the code before it: another branch or handler
/// of the same construct, a comment, or empty scaffolding such as PL/SQL's `END name;`.
fn runs_nothing<T: SourceTree>(node: &T, language: &str) -> bool {
    let native = node.node_type();
    match crate::categorize(native, language) {
        Category::Comment | Category::CatchClause | Category::FinallyClause => return true,
        // Bash calls the whole `case … esac` a `case_statement`; C calls one arm that.
        Category::Switch => return false,
        _ => {}
    }
    matches!(
        native,
        "else"
            | "else_clause"
            | "else_statement"
            | "else_if_clause"
            | "elif_clause"
            | "elsif"
            | "elseif_clause"
            | "else_directive"
            | "elsif_directive"
            | "else_command"
            | "elseif_command"
            | "exception_section"
            | "case_statement"
            | "case_clause"
            | "case_item"
            | "switch_case"
            | "switch_default"
            | "expression_case"
            | "type_case"
            | "communication_case"
            | "default_case"
            | "default_statement"
            | "switch_section"
            | "switch_block_statement_group"
            | "switch_rule"
            | "switch_expression_arm"
            | "match_arm"
            | "when"
            | "when_entry"
            | "end_statement"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{normalize, Role, Span, UastNode};

    struct T {
        t: &'static str,
        tok: Option<&'static str>,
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
        fn token(&self) -> Option<&str> {
            self.tok
        }
    }
    fn n(t: &'static str, c: Vec<T>) -> T {
        T { t, tok: None, c }
    }
    fn leaf(t: &'static str) -> T {
        n(t, vec![])
    }
    fn op(t: &'static str, tok: &'static str) -> T {
        T {
            t,
            tok: Some(tok),
            c: vec![],
        }
    }

    #[test]
    fn python_style_not_operator_is_negation() {
        let cond = n(
            "if_statement",
            vec![n("not_operator", vec![leaf("identifier")])],
        );
        assert!(condition_is_negated(&cond));
    }

    #[test]
    fn c_family_bang_is_negation_via_the_operator_token() {
        // `unary_expression` alone cannot decide - it covers `-x` too - so the token is
        // what distinguishes them.
        let negated = n("if_statement", vec![op("unary_expression", "!")]);
        let negative = n("if_statement", vec![op("unary_expression", "-")]);
        assert!(condition_is_negated(&negated));
        assert!(
            !condition_is_negated(&negative),
            "negation is not arithmetic negation"
        );
    }

    #[test]
    fn an_identifier_named_not_does_not_trip_detection() {
        // Only operator-shaped nodes are trusted, or a variable called `not` would make
        // every condition look negated.
        let cond = n("if_statement", vec![op("identifier", "not")]);
        assert!(!condition_is_negated(&cond));
    }

    #[test]
    fn negation_in_the_body_is_not_a_negated_condition() {
        // The bug this guards: descending the whole subtree would find the `!` inside the
        // body and wrongly call the conditional negated.
        let cond = n(
            "if_statement",
            vec![
                leaf("identifier"),
                n("block", vec![n("call", vec![op("unary_expression", "!")])]),
            ],
        );
        assert!(!condition_is_negated(&cond));
    }

    #[test]
    fn a_return_with_code_after_it_is_an_early_exit() {
        //   if not x: return None
        //   return work(x)
        let f = n(
            "function_definition",
            vec![n(
                "block",
                vec![
                    n("if_statement", vec![leaf("return_statement")]),
                    leaf("return_statement"),
                ],
            )],
        );
        let u = normalize(&f, "python");

        let returns: Vec<&UastNode> = u
            .descendants()
            .into_iter()
            .filter(|n| n.category == Category::Return)
            .collect();
        assert_eq!(returns.len(), 2);
        assert!(
            returns[0].has_role(Role::EarlyExit),
            "the guarded return exits early"
        );
        assert!(
            !returns[1].has_role(Role::EarlyExit),
            "the final return does not"
        );
    }

    #[test]
    fn a_conditional_return_with_nothing_after_it_is_not_early() {
        // It skips nothing, so calling it "early" would overstate the code.
        let f = n(
            "function_definition",
            vec![n(
                "block",
                vec![n("if_statement", vec![leaf("return_statement")])],
            )],
        );
        let u = normalize(&f, "python");
        let r = u.find(Category::Return).expect("a return");
        assert!(!r.has_role(Role::EarlyExit));
    }

    #[test]
    fn early_exit_and_negation_are_independent() {
        // `if x: return` then more code -> EarlyExit but NOT Negated. Conflating them would
        // make every early return look like a guard.
        let cond = n("if_statement", vec![leaf("identifier")]);
        assert!(!condition_is_negated(&cond));
        let f = n(
            "function_definition",
            vec![n(
                "block",
                vec![
                    n("if_statement", vec![leaf("return_statement")]),
                    leaf("call"),
                ],
            )],
        );
        let u = normalize(&f, "python");
        assert!(u.find(Category::Return).unwrap().has_role(Role::EarlyExit));
    }

    /// EarlyExit for every return, in source order.
    fn exits(tree: &T, language: &str) -> Vec<bool> {
        let u = normalize(tree, language);
        std::iter::once(&u)
            .chain(u.descendants())
            .filter(|n| n.category == Category::Return)
            .map(|n| n.has_role(Role::EarlyExit))
            .collect()
    }

    #[test]
    fn a_sibling_function_does_not_make_a_final_return_early() {
        // The two fixtures from issue 10.
        let siblings = n(
            "module",
            vec![
                n("function_definition", vec![leaf("return_statement")]),
                n("function_definition", vec![leaf("return_statement")]),
            ],
        );
        assert_eq!(exits(&siblings, "python"), [false, false]);
        let nested = n(
            "function_definition",
            vec![
                n("function_definition", vec![leaf("return_statement")]),
                leaf("return_statement"),
            ],
        );
        assert_eq!(exits(&nested, "python"), [false, false]);
    }

    #[test]
    fn a_method_of_a_local_class_has_its_own_tail() {
        let f = n(
            "function_definition",
            vec![
                n(
                    "class_definition",
                    vec![
                        n("function_definition", vec![leaf("return_statement")]),
                        n("function_definition", vec![leaf("return_statement")]),
                    ],
                ),
                leaf("call"),
            ],
        );
        assert_eq!(exits(&f, "python"), [false, false]);
    }

    #[test]
    fn an_early_return_inside_a_nested_function_is_still_early() {
        // Resetting at the boundary must not hide a real guard inside it.
        let f = n(
            "function_definition",
            vec![n(
                "lambda",
                vec![
                    n("if_statement", vec![leaf("return_statement")]),
                    leaf("call"),
                ],
            )],
        );
        assert_eq!(exits(&f, "python"), [true]);
    }

    #[test]
    fn two_branches_that_end_a_function_are_both_final() {
        // if (x) { return a; } else { return b; }   with and without braces
        let braces = n(
            "if_statement",
            vec![
                leaf("identifier"),
                n("block", vec![leaf("return_statement")]),
                n("block", vec![leaf("return_statement")]),
            ],
        );
        let bare = n(
            "if_statement",
            vec![
                leaf("identifier"),
                leaf("return_statement"),
                leaf("return_statement"),
            ],
        );
        for tree in [braces, bare] {
            let f = n("method_declaration", vec![n("block", vec![tree])]);
            assert_eq!(exits(&f, "java"), [false, false]);
        }
    }

    #[test]
    fn a_comment_after_a_return_is_not_code() {
        let f = n(
            "function_definition",
            vec![n("block", vec![leaf("return_statement"), leaf("comment")])],
        );
        assert_eq!(exits(&f, "python"), [false]);
    }

    #[test]
    fn a_return_in_an_async_block_leaves_the_block_not_the_function() {
        let f = n(
            "function_item",
            vec![n(
                "block",
                vec![
                    n(
                        "async_block",
                        vec![n("block", vec![leaf("return_expression")])],
                    ),
                    leaf("call_expression"),
                ],
            )],
        );
        assert_eq!(exits(&f, "rust"), [false]);
    }
}
