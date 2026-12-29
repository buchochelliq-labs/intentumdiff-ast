//! List the declarations of files whose parser output was saved as JSON.
//!
//! `cargo run --example declarations -- LANGUAGE TREE.json SOURCE [TREE.json SOURCE ...]`
//! prints one JSON document per file. A tree is what a parser component's `process` returns.
use intentumdiff_ast::declarations::{declarations, Position, PositionedTree};
use intentumdiff_ast::{SourceTree, Span};
use serde::Deserialize;

#[derive(Deserialize)]
struct Tree {
    node_type: String,
    position: Position,
    #[serde(default)]
    children: Vec<Tree>,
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

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let (language, files) = arguments
        .split_first()
        .ok_or("usage: LANGUAGE TREE SOURCE ...")?;
    for pair in files.chunks(2) {
        let [tree, source] = pair else {
            return Err("every tree needs its source".into());
        };
        let json = std::fs::read_to_string(tree)?;
        let mut deserializer = serde_json::Deserializer::from_str(&json);
        // Long expression chains nest deeper than serde_json allows by default.
        deserializer.disable_recursion_limit();
        let root = Tree::deserialize(&mut deserializer).map_err(|e| format!("{tree}: {e}"))?;
        let found = declarations(&root, &std::fs::read_to_string(source)?, language)
            .map_err(|e| format!("{source}: {e}"))?;
        println!("{}", serde_json::to_string(&found)?);
    }
    Ok(())
}

fn main() {
    let worker = std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(|| run().map_err(|e| e.to_string()))
        .expect("start the worker");
    if let Err(message) = worker.join().expect("the worker does not panic") {
        eprintln!("{message}");
        std::process::exit(1);
    }
}
