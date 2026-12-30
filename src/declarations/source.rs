//! Reading a node together with the source tokens its parser dropped.

use super::{Annotation, Declaration, DeclarationError, Language, Position, PositionedTree};

/// A tree node with byte offsets.
pub(super) struct Node<'t> {
    pub kind: &'t str,
    pub start: usize,
    pub end: usize,
    pub children: Vec<Node<'t>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TokenKind {
    Word,
    Number,
    String,
    Punctuation,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Token<'s> {
    pub kind: TokenKind,
    pub text: &'s str,
    pub start: usize,
    pub end: usize,
}

/// One step through a node: a child that has structure, or a token.
#[derive(Clone, Copy)]
pub(super) enum Item<'n, 't, 's> {
    Node(&'n Node<'t>),
    Token(Token<'s>),
}

impl<'n, 't, 's> Item<'n, 't, 's> {
    pub fn start(&self) -> usize {
        match self {
            Item::Node(n) => n.start,
            Item::Token(t) => t.start,
        }
    }

    pub fn end(&self) -> usize {
        match self {
            Item::Node(n) => n.end,
            Item::Token(t) => t.end,
        }
    }

    pub fn node(&self) -> Option<&'n Node<'t>> {
        match self {
            Item::Node(n) => Some(n),
            Item::Token(_) => None,
        }
    }

    pub fn is_kind(&self, kinds: &[&str]) -> bool {
        self.node().is_some_and(|n| kinds.contains(&n.kind))
    }

    pub fn word(&self) -> Option<&'s str> {
        match self {
            Item::Token(t) if t.kind == TokenKind::Word => Some(t.text),
            _ => None,
        }
    }

    pub fn is(&self, punctuation: &str) -> bool {
        matches!(self, Item::Token(t) if t.kind == TokenKind::Punctuation && t.text == punctuation)
    }
}

pub(super) struct Reader<'s> {
    source: &'s str,
    language: Language,
    line_starts: Vec<usize>,
}

const COMMENTS: &[&str] = &["comment", "line_comment", "block_comment"];

impl<'s> Reader<'s> {
    pub fn new(source: &'s str, language: Language) -> Self {
        let mut line_starts = vec![0];
        line_starts.extend(source.match_indices('\n').map(|(i, _)| i + 1));
        Reader {
            source,
            language,
            line_starts,
        }
    }

    pub fn load<'t, T: PositionedTree>(&self, tree: &'t T) -> Result<Node<'t>, DeclarationError> {
        let position = tree.position();
        let (Some(start), Some(end)) = (
            self.offset(position.start_line, position.start_col),
            self.offset(position.end_line, position.end_col),
        ) else {
            return Err(DeclarationError::PositionOutsideSource(position));
        };
        if start > end {
            return Err(DeclarationError::PositionOutsideSource(position));
        }
        let children = tree
            .children()
            .into_iter()
            .filter(|c| !COMMENTS.contains(&c.node_type()))
            .map(|c| self.load(c))
            .collect::<Result<Vec<Node>, _>>()?;
        // Some nodes end after the comment that follows them. That comment is not part of the
        // declaration, and moves when the file is reformatted. After a `/` the rest may be the
        // inside of a regular expression, where `//` is not a comment.
        let end = match children.last() {
            Some(last) if last.end <= end => {
                let tail = self.tokens(last.end, end);
                if tail.iter().any(|t| t.text == "/") {
                    end
                } else {
                    tail.last().map_or(last.end, |t| t.end)
                }
            }
            _ => end,
        };
        Ok(Node {
            kind: tree.node_type(),
            start,
            end,
            children,
        })
    }

    pub fn syntax_errors(&self, root: &Node) -> Vec<Position> {
        let mut found = Vec::new();
        let mut stack = vec![root];
        while let Some(node) = stack.pop() {
            if node.kind == "ERROR" {
                found.push(self.position(node.start, node.end));
            } else {
                stack.extend(node.children.iter().rev());
            }
        }
        found
    }

    fn offset(&self, line: u32, col: u32) -> Option<usize> {
        let line = line as usize;
        let offset = self.line_starts.get(line)? + col as usize;
        // The line's end includes its newline; one past that belongs to the next line.
        let limit = match self.line_starts.get(line + 1) {
            Some(next) => next - 1,
            None => self.source.len(),
        };
        (offset <= limit && self.source.is_char_boundary(offset)).then_some(offset)
    }

    fn point(&self, offset: usize) -> (u32, u32) {
        let line = self.line_starts.partition_point(|s| *s <= offset) - 1;
        (line as u32, (offset - self.line_starts[line]) as u32)
    }

    pub fn position(&self, start: usize, end: usize) -> Position {
        let (start_line, start_col) = self.point(start);
        let (end_line, end_col) = self.point(end);
        Position {
            start_line,
            start_col,
            end_line,
            end_col,
        }
    }

    /// The children of `node` and the tokens around them, in order.
    ///
    /// A child that is a single token becomes that token, so it does not matter whether the
    /// parser kept `static` or `int` as a node or dropped it. Kinds in `open` are replaced by
    /// their own items.
    pub fn items<'n, 't>(&self, node: &'n Node<'t>, open: &[&str]) -> Vec<Item<'n, 't, 's>> {
        let mut out = Vec::new();
        self.push_items(node, open, &mut out);
        out
    }

    fn push_items<'n, 't>(
        &self,
        node: &'n Node<'t>,
        open: &[&str],
        out: &mut Vec<Item<'n, 't, 's>>,
    ) {
        let mut at = node.start;
        for child in &node.children {
            if child.start > at {
                out.extend(self.tokens(at, child.start).into_iter().map(Item::Token));
            }
            at = at.max(child.end);
            if open.contains(&child.kind) {
                self.push_items(child, open, out);
                continue;
            }
            let keyword = self.is_keyword(child)
                || matches!(child.children.as_slice(), [only] if self.is_keyword(only)
                    && (only.start, only.end) == (child.start, child.end));
            if child.children.is_empty() || keyword {
                let tokens = self.tokens(child.start, child.end);
                if tokens.len() == 1 || keyword {
                    out.extend(tokens.into_iter().map(Item::Token));
                    continue;
                }
            }
            out.push(Item::Node(child));
        }
        if node.end > at {
            out.extend(self.tokens(at, node.end).into_iter().map(Item::Token));
        }
    }

    /// Whether this is a keyword or punctuation, which grammars name after its own text.
    fn is_keyword(&self, node: &Node) -> bool {
        node.children.is_empty() && self.source[node.start..node.end] == *node.kind
    }

    /// Split `start..end` into tokens, without comments and white space.
    pub fn tokens(&self, start: usize, end: usize) -> Vec<Token<'s>> {
        let text = &self.source[start..end];
        let mut out = Vec::new();
        let mut at = 0;
        while let Some(c) = text[at..].chars().next() {
            let rest = &text[at..];
            let (kind, len) = if c.is_whitespace() || c == '\u{feff}' {
                at += c.len_utf8();
                continue;
            } else if let Some(len) = self.comment(rest) {
                at += len;
                continue;
            } else if self.language == Language::Python && rest.starts_with('\\') {
                // A line continuation.
                at += 1;
                continue;
            } else if let Some(len) = self.rust_word(rest) {
                (TokenKind::Word, len)
            } else if let Some(len) = self.string(rest) {
                (TokenKind::String, len)
            } else if c.is_ascii_digit() {
                (TokenKind::Number, number(rest))
            } else if is_word(c) || (c == '#' && rest[1..].chars().next().is_some_and(is_word)) {
                let tail = rest[c.len_utf8()..]
                    .find(|c| !is_word(c))
                    .unwrap_or(rest.len() - c.len_utf8());
                (TokenKind::Word, c.len_utf8() + tail)
            } else {
                let len = ["...", "=>", "->", "**", "::"]
                    .iter()
                    .find(|p| rest.starts_with(**p))
                    .map_or(c.len_utf8(), |p| p.len());
                (TokenKind::Punctuation, len)
            };
            out.push(Token {
                kind,
                text: &rest[..len],
                start: start + at,
                end: start + at + len,
            });
            at += len;
        }
        out
    }

    fn comment(&self, rest: &str) -> Option<usize> {
        let line = || Some(rest.find('\n').unwrap_or(rest.len()));
        if self.language == Language::Python {
            return if rest.starts_with('#') { line() } else { None };
        }
        if rest.starts_with("//") {
            return line();
        }
        if !rest.starts_with("/*") {
            return None;
        }
        if self.language != Language::Rust {
            return Some(rest[2..].find("*/").map_or(rest.len(), |i| i + 4));
        }
        // Rust's block comments nest.
        let (mut at, mut depth) = (2, 1);
        while depth > 0 {
            let open = rest[at..].find("/*").unwrap_or(usize::MAX);
            let Some(close) = rest[at..].find("*/") else {
                return Some(rest.len());
            };
            if open < close {
                depth += 1;
                at += open + 2;
            } else {
                depth -= 1;
                at += close + 2;
            }
        }
        Some(at)
    }

    /// A lifetime, or a raw identifier such as `r#type`.
    fn rust_word(&self, rest: &str) -> Option<usize> {
        if self.language != Language::Rust {
            return None;
        }
        let word = |text: &str| text.find(|c| !is_word(c)).unwrap_or(text.len());
        if let Some(name) = rest.strip_prefix('\'') {
            let len = word(name);
            // `'a'` is a character.
            return (len > 0 && !name[len..].starts_with('\'')).then_some(1 + len);
        }
        let name = rest.strip_prefix("r#")?;
        let len = word(name);
        (len > 0).then_some(2 + len)
    }

    fn string(&self, rest: &str) -> Option<usize> {
        if self.language == Language::Rust {
            // `r"…"` and `r#"…"#`, also as bytes or a C string.
            let raw = rest.trim_start_matches(['b', 'c']);
            if let Some(body) = raw.strip_prefix('r') {
                let hashes = body.bytes().take_while(|b| *b == b'#').count();
                if rest.len() - raw.len() <= 1 && body[hashes..].starts_with('"') {
                    let close = format!("\"{}", "#".repeat(hashes));
                    let from = rest.len() - body.len() + hashes + 1;
                    let end = rest[from..].find(&close);
                    return Some(end.map_or(rest.len(), |i| from + i + close.len()));
                }
            }
        }
        let prefix = if self.language == Language::Python {
            let n = rest
                .bytes()
                .take_while(|b| b"rRbBuUfFtT".contains(b))
                .count();
            if n <= 2 {
                n
            } else {
                0
            }
        } else if self.language == Language::Rust {
            usize::from(rest.starts_with(['b', 'c']))
        } else {
            0
        };
        let body = &rest[prefix..];
        let quote = body.chars().next()?;
        let allowed = match self.language {
            Language::TypeScript => "'\"`",
            _ => "'\"",
        };
        if !allowed.contains(quote) {
            return None;
        }
        let triple: String = [quote; 3].iter().collect();
        let close = if !matches!(self.language, Language::TypeScript | Language::Rust)
            && body.starts_with(&triple)
        {
            triple
        } else {
            quote.to_string()
        };
        let mut at = close.len();
        while at < body.len() {
            if body[at..].starts_with(&close) {
                return Some(prefix + at + close.len());
            }
            let c = body[at..].chars().next()?;
            at += c.len_utf8();
            if c == '\\' {
                at += body[at..].chars().next().map_or(0, char::len_utf8);
            }
        }
        Some(rest.len())
    }

    pub fn starts_line(&self, previous_end: usize, start: usize) -> bool {
        self.source[previous_end..start].contains('\n')
    }

    pub fn language(&self) -> Language {
        self.language
    }

    /// The normalised text of a type.
    pub fn type_text(&self, start: usize, end: usize) -> String {
        let tokens = self.tokens(start, end);
        self.normalised_tokens(without_parentheses(&tokens))
    }

    /// The offset of a position that this reader produced.
    pub fn offset_of(&self, line: u32, col: u32) -> usize {
        self.line_starts[line as usize] + col as usize
    }

    /// Source text reduced to what a formatter leaves alone.
    ///
    /// Comments and layout go, and so does punctuation that formatters add or remove freely:
    /// a comma before a closing bracket, a leading `|`, the quote character of a plain string,
    /// the separators between the members of an object type. Everything else stays, so two
    /// different texts are still two different types.
    pub fn normalised(&self, start: usize, end: usize) -> String {
        self.normalised_tokens(&self.tokens(start, end))
    }

    fn normalised_tokens(&self, tokens: &[Token]) -> String {
        let script = self.language == Language::TypeScript;
        let mut kept: Vec<(TokenKind, String)> = Vec::with_capacity(tokens.len());
        // Where each open bracket is in `kept`.
        let mut open: Vec<usize> = Vec::new();
        let mut previous_end = tokens.first().map_or(0, |t| t.start);
        for token in tokens {
            let first_on_line = self.starts_line(previous_end, token.start);
            previous_end = token.end;
            let innermost = open.last().map(|i| kept[*i].1.clone());
            let punctuation = token.kind == TokenKind::Punctuation;
            let after_operand = kept.last().is_some_and(|(kind, text)| {
                *kind != TokenKind::Punctuation
                    || matches!(text.as_str(), ")" | "]" | "}" | ">" | "?")
            });
            if script {
                // `{ a: A \n b: B }` separates its members by lines alone.
                let begins_member =
                    !punctuation || matches!(token.text, "[" | "+" | "-" | "(" | "<");
                if first_on_line
                    && innermost.as_deref() == Some("{")
                    && after_operand
                    && begins_member
                    && !matches!(token.text, "extends" | "is" | "in" | "as")
                {
                    kept.push((TokenKind::Punctuation, ",".into()));
                }
                // `|` and `&` join two types, so one with nothing before it only starts a line.
                let joins = after_operand
                    && !kept
                        .last()
                        .is_some_and(|(_, t)| matches!(t.as_str(), "?" | "extends" | "is"));
                if punctuation && matches!(token.text, "|" | "&") && !joins {
                    continue;
                }
                if punctuation && token.text == "=>" {
                    // `(x) => x` and `x => x`.
                    if let [.., (_, a), (TokenKind::Word, _), (_, b)] = kept.as_slice() {
                        if a == "(" && b == ")" {
                            kept.pop();
                            let at = kept.len() - 2;
                            kept.remove(at);
                        }
                    }
                }
            }
            if punctuation {
                let opener = match token.text {
                    "(" | "[" | "{" | "<" => {
                        open.push(kept.len());
                        None
                    }
                    ")" => Some("("),
                    "]" => Some("["),
                    "}" => Some("{"),
                    ">" => Some("<"),
                    _ => None,
                };
                // `<` is also a comparison, so close the nearest bracket that fits.
                let matched = opener.and_then(|o| open.iter().rposition(|i| kept[*i].1 == o));
                if let Some(level) = matched {
                    let at = open[level];
                    open.truncate(level);
                    if kept.last().is_some_and(|(_, t)| t == ",") {
                        // In Python and Rust `(1,)` is a tuple and `(1)` is not, so a lone element
                        // keeps its comma unless this is the argument list of a call.
                        let call = token.text == ")" && at > 0 && kept[at - 1].0 == TokenKind::Word;
                        let several = kept[at + 1..kept.len() - 1].iter().any(|(_, t)| t == ",");
                        let tuples = match self.language {
                            Language::Python => true,
                            Language::Rust => token.text == ")",
                            _ => false,
                        };
                        if !tuples || call || several {
                            kept.pop();
                        }
                    }
                }
            }
            let text = match token.kind {
                TokenKind::String
                    if matches!(self.language, Language::Python | Language::TypeScript) =>
                {
                    requote(token.text)
                }
                // Object types separate members with either, and formatters pick one.
                _ if script && token.text == ";" && innermost.as_deref() == Some("{") => ",".into(),
                _ => token.text.to_owned(),
            };
            kept.push((token.kind, text));
        }
        let mut out = String::new();
        let mut last = TokenKind::Punctuation;
        for (kind, text) in kept {
            if kind != TokenKind::Punctuation && last != TokenKind::Punctuation {
                out.push(' ');
            }
            out.push_str(&text);
            last = kind;
        }
        out
    }

    /// Read `@name(arguments)`.
    pub fn annotation(&self, node: &Node) -> Annotation {
        let tokens = self.tokens(node.start, node.end);
        let tokens = match tokens.first() {
            Some(t) if t.text == "@" => &tokens[1..],
            _ => &tokens[..],
        };
        let named = tokens
            .iter()
            .take_while(|t| t.kind == TokenKind::Word || t.text == ".")
            .count();
        let (first, last) = match (tokens.first(), tokens.last()) {
            (Some(first), Some(last)) => (first, last),
            _ => {
                return Annotation {
                    name: String::new(),
                    arguments: None,
                }
            }
        };
        if named > 0 && named < tokens.len() && tokens[named].text == "(" {
            let mut depth = 0usize;
            let close = tokens[named..].iter().position(|t| {
                if t.kind == TokenKind::Punctuation {
                    match t.text {
                        "(" => depth += 1,
                        ")" => depth -= 1,
                        _ => {}
                    }
                }
                depth == 0
            });
            // `@a(1)(2)` is not a name with arguments, so it stays whole below.
            if close == Some(tokens.len() - named - 1) {
                let call = self.normalised(tokens[named].start, last.end);
                // Always a call here, so a comma before `)` never makes a tuple.
                let inner = call[1..call.len() - 1].trim_end_matches(',').to_owned();
                return Annotation {
                    name: self.normalised(first.start, tokens[named - 1].end),
                    arguments: Some(inner),
                };
            }
        }
        Annotation {
            name: self.normalised(first.start, last.end),
            arguments: None,
        }
    }

    pub fn set_name(&self, declaration: &mut Declaration, item: &Item) {
        let (start, end) = (item.start(), item.end());
        let text = &self.source[start..end];
        let quoted = text.len() >= 2 && text.starts_with(['"', '\'']);
        declaration.name = Some(if quoted {
            text[1..text.len() - 1].to_owned()
        } else if item.word().is_some() {
            text.to_owned()
        } else {
            self.normalised(start, end)
        });
        declaration.name_position = Some(self.position(start, end));
    }

    /// Where a `{ … }` body starts and ends: a node in `kinds`, or, for a body the parser
    /// dropped because nothing in it was worth keeping, the braces themselves.
    pub fn body(&self, items: &[Item], kinds: &[&str]) -> Option<Position> {
        let at = items.iter().position(|i| i.is_kind(kinds) || i.is("{"))?;
        let end = match &items[at] {
            Item::Node(n) => n.end,
            Item::Token(_) => items[matching(items, at)].end(),
        };
        Some(self.position(items[at].start(), end))
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$' || (!c.is_ascii() && !c.is_whitespace())
}

fn number(rest: &str) -> usize {
    rest.char_indices()
        .find(|(i, c)| !(is_word(*c) || (*c == '.' && !rest[*i..].starts_with(".."))))
        .map_or(rest.len(), |(i, _)| i)
}

/// Write a string the way it would be with double quotes, since `'a'` and `"a"` are the same
/// string in Python and TypeScript. Raw strings that contain a quote stay as they are: there a
/// backslash is part of the value.
fn requote(text: &str) -> String {
    let at = text.find(['\'', '"', '`']).unwrap_or(0);
    let (prefix, body) = text.split_at(at);
    let inner = body
        .strip_prefix('\'')
        .and_then(|t| t.strip_suffix('\''))
        .or_else(|| body.strip_prefix('"').and_then(|t| t.strip_suffix('"')));
    let Some(inner) = inner else {
        return text.to_owned();
    };
    let quotes = inner.contains(['\'', '"']);
    let triple = inner.len() >= 4 && (inner.starts_with("\"\"") || inner.starts_with("''"));
    if triple || (quotes && prefix.contains(['r', 'R'])) {
        return text.to_owned();
    }
    let mut out = format!("{prefix}\"");
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => match chars.next() {
                Some('\'') => out.push('\''),
                Some(escaped) => out.extend(['\\', escaped]),
                None => out.push('\\'),
            },
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Drop parentheses around a whole type, which only group. `(a, b)` is a tuple and stays.
fn without_parentheses<'i, 's>(mut tokens: &'i [Token<'s>]) -> &'i [Token<'s>] {
    while let [first, inner @ .., _] = tokens {
        if first.text != "(" {
            break;
        }
        let mut depth = 0;
        let mut comma = false;
        let close = tokens.iter().position(|t| {
            if t.kind == TokenKind::Punctuation {
                match t.text {
                    "(" | "[" | "{" => depth += 1,
                    ")" | "]" | "}" => depth -= 1,
                    "," if depth == 1 => comma = true,
                    _ => {}
                }
            }
            depth == 0
        });
        if comma || inner.is_empty() || close != Some(tokens.len() - 1) {
            break;
        }
        tokens = inner;
    }
    tokens
}

/// Angle brackets are not counted: outside a node of their own they are comparisons.
fn depth_change(item: &Item) -> i32 {
    match item {
        Item::Token(t) if t.kind == TokenKind::Punctuation => match t.text {
            "(" | "[" | "{" => 1,
            ")" | "]" | "}" => -1,
            _ => 0,
        },
        _ => 0,
    }
}

/// Index of the bracket that closes the one at `open`, or the last item.
pub(super) fn matching(items: &[Item], open: usize) -> usize {
    let mut depth = 0;
    for (i, item) in items.iter().enumerate().skip(open) {
        depth += depth_change(item);
        if depth == 0 {
            return i;
        }
    }
    items.len() - 1
}

/// The first `punctuation` that is not inside brackets.
pub(super) fn find(items: &[Item], punctuation: &str) -> Option<usize> {
    let mut depth = 0;
    items.iter().position(|item| {
        if depth == 0 && item.is(punctuation) {
            return true;
        }
        depth += depth_change(item);
        false
    })
}

/// The runs between separators that are not inside brackets, without empty ones.
pub(super) fn split<'i, 'n, 't, 's>(
    mut items: &'i [Item<'n, 't, 's>],
    separator: &str,
) -> Vec<&'i [Item<'n, 't, 's>]> {
    let mut out = Vec::new();
    while let Some(at) = find(items, separator) {
        out.push(&items[..at]);
        items = &items[at + 1..];
    }
    out.push(items);
    out.retain(|part| !part.is_empty());
    out
}

/// The items inside a node's own outer brackets.
pub(super) fn inside<'i, 'n, 't, 's>(items: &'i [Item<'n, 't, 's>]) -> &'i [Item<'n, 't, 's>] {
    let bracketed = items
        .first()
        .is_some_and(|i| depth_change(i) == 1 || i.is("<"));
    if bracketed && items.len() >= 2 {
        &items[1..items.len() - 1]
    } else {
        items
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(language: Language, source: &str) -> String {
        Reader::new(source, language).normalised(0, source.len())
    }

    #[test]
    fn layout_does_not_change_the_text() {
        use Language::*;
        for (language, a, b) in [
            (
                Java,
                "Map<String,List<int[]>>",
                "Map< String,\n  /* c */ List<int[]> >",
            ),
            (Java, "a = 1, b = 2", "a=1, // first\n b=2"),
            (
                Python,
                "Dict[str, 'Item']",
                "Dict[\n    str,  # key\n    \"Item\",\n]",
            ),
            (Python, "f(1)", "f(1,)"),
            (Python, "b'it\\'s'", "b\"it's\""),
            (Python, "(1, 2)", "(1, 2,)"),
            (TypeScript, "A | B", "\n  | A\n  | B"),
            (
                TypeScript,
                "T extends X ? A | B : C",
                "T extends\n | X ? | A | B : C",
            ),
            (TypeScript, "{ a: A; b: B }", "{\n  a: A\n  b: B\n}"),
            (TypeScript, "{ a: A, b: B }", "{ a: A; b: B; }"),
            (
                TypeScript,
                "{ <T>(a: T): T; (): X }",
                "{\n<T>(a: T): T\n(): X\n}",
            ),
            (TypeScript, "f(x => x)", "f((x) => x)"),
            (TypeScript, "['a']", "[\"a\",]"),
        ] {
            assert_eq!(text(language, a), text(language, b), "{a:?} and {b:?}");
        }
    }

    #[test]
    fn different_code_keeps_different_text() {
        use Language::*;
        for (language, a, b) in [
            // A tuple and a parenthesised value.
            (Python, "x == (1,)", "x == (1)"),
            (Python, "A[(int,)]", "A[int]"),
            (Python, "r'\\d'", "'\\d'"),
            (Python, "'a b'", "'ab'"),
            (Java, "'a'", "\"a\""),
            (Java, "int[]", "int"),
            (Java, "? extends A", "? super A"),
            (TypeScript, "A | B", "A & B"),
            (TypeScript, "{ a?: A }", "{ a: A }"),
            (TypeScript, "(A | B)[]", "A | B[]"),
            (TypeScript, "`a`", "'a'"),
            (TypeScript, "readonly A", "readonlyA"),
        ] {
            assert_ne!(text(language, a), text(language, b), "{a:?} and {b:?}");
        }
    }

    #[test]
    fn only_grouping_parentheses_are_dropped_from_a_type() {
        let ty = |source: &str| {
            let reader = Reader::new(source, Language::TypeScript);
            let node = Node {
                kind: "type",
                start: 0,
                end: source.len(),
                children: Vec::new(),
            };
            reader.type_ref(&reader.items(&node, &[])).unwrap().text
        };
        assert_eq!(ty("((A | B))"), "A|B");
        assert_eq!(ty("(A) | (B)"), "(A)|(B)");
        assert_eq!(ty("(a: A, b: B)"), "(a:A,b:B)");
    }

    #[test]
    fn rust_has_its_own_strings_comments_and_lifetimes() {
        let tokens = |source: &str| -> Vec<String> {
            let reader = Reader::new(source, Language::Rust);
            let tokens = reader.tokens(0, source.len());
            tokens.iter().map(|t| t.text.to_owned()).collect()
        };
        assert_eq!(tokens("&'a str"), ["&", "'a", "str"]);
        assert_eq!(tokens(r"'a' '\'' b'x' , "), ["'a'", r"'\''", "b'x'", ","]);
        assert_eq!(tokens(r##"r#"a"b"# r"\" br#"x"# ;"##).len(), 4);
        assert_eq!(tokens("r#type: T"), ["r#type", ":", "T"]);
        assert_eq!(tokens("a /* b /* c */ d */ e // f"), ["a", "e"]);
        assert_eq!(tokens("std::io"), ["std", "::", "io"]);
    }

    #[test]
    fn an_unterminated_string_or_comment_ends_the_text() {
        for source in [
            "'abc",
            "/* abc",
            "r#\"abc",
            "/* a /* b */",
            "a 'b\\",
            "@",
            "é'",
        ] {
            for language in [
                Language::Python,
                Language::Java,
                Language::TypeScript,
                Language::Rust,
            ] {
                let reader = Reader::new(source, language);
                let last = reader.tokens(0, source.len()).last().map_or(0, |t| t.end);
                assert!(last <= source.len());
            }
        }
    }
}
