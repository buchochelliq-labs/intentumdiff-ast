//! Trees recorded from parser components, and where to read them.

use intentumdiff_ast::declarations::{Position, PositionedTree};
use intentumdiff_ast::{SourceTree, Span};
use serde::Deserialize;

#[derive(Clone, Deserialize)]
pub struct Tree {
    pub node_type: String,
    pub position: Position,
    #[serde(default)]
    pub children: Vec<Tree>,
}

impl SourceTree for Tree {
    fn node_type(&self) -> &str {
        &self.node_type
    }
    fn span(&self) -> Span {
        Span::default()
    }
    fn children(&self) -> Vec<&Self> {
        self.children.iter().collect()
    }
}

impl PositionedTree for Tree {
    fn position(&self) -> Position {
        self.position
    }
}

pub fn read(name: &str) -> String {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

pub fn tree(name: &str) -> Tree {
    let json = read(name);
    let mut deserializer = serde_json::Deserializer::from_str(&json);
    deserializer.disable_recursion_limit();
    Tree::deserialize(&mut deserializer).unwrap_or_else(|e| panic!("{name}: {e}"))
}
