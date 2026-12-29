# Real parser trees

`real_trees.jsonl` holds one tree per line, exactly as the released parser components returned it
on 29 December 2026 (the 70 components of `intentumdiff-python` 0.0.3b6, each checked against the
SHA-256 in intentumdiff-registry `eb878ef`). The sources are small and were written for these tests.

| Field | Meaning |
| --- | --- |
| `name` | Which test uses it |
| `file`, `lang`, `source` | What was parsed |
| `tree` | `t` node type, `s` the parser's label where it differs from the type, `r` first row, `c` children |

Hand-made trees elsewhere in this crate show one idea each. These show what the parsers really
emit, which is where the two have disagreed before.
