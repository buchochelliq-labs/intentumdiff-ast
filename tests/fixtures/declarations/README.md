# Declaration fixtures

The sources were written for this repository. Nothing here is copied from another project.

| File | What it is |
| --- | --- |
| `X` | The source |
| `X.json` | What the pinned parser component's `process` returned for it |
| `X.full.json` | The complete tree from the same grammar, anonymous nodes included |
| `*_reformatted.*` | The source after a formatter with other settings: black 26.12.0 (`-l 40`), google-java-format 1.24.0, prettier 3.10.2 (width 40, tabs, no semicolons, no trailing commas), rustfmt (width 40, tabs) |
| `X.expected` | The declarations, checked by hand against the source |

Trees are reduced to `node_type`, `position` and `children`, the only parts the crate reads.

Components, by the SHA-256 that `intentumdiff-registry` pins at `eb02686b`:

| Component | Commit | SHA-256 |
| --- | --- | --- |
| `python_parser.wasm` | `baba9a61` | `c968d83e7638b026e4d0d0867131fff143abe3520eb34bfc8453aee458a67e08` |
| `java_parser.wasm` | `ca221ebe` | `580021fc83c32f3fc11711eace069aeefa30c5b81ab0440dd93d05ab5eb1fcb6` |
| `js_ts_parser.wasm` | `c3994ce0` | `9a60003b5ac5fdef7170648ccc97edc94ed7d6fb8473c3f76e4e74769958aa1e` |
| `rust_parser.wasm` | `973ce6ec` | `c1595c174ebb33d9186826c1763386772f992051a034bd6eb1daea7c7f331346` |

Full trees: `tree-sitter-python` 0.25.0, `tree-sitter-java` 0.23.5, `tree-sitter-typescript` 0.23.2, `tree-sitter-rust` 0.23.3.
