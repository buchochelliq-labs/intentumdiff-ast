# Type edit fixtures

Written for this repository. `old.*` and `new.*` are the same file before and after changing the type of one field, one parameter and one result per row.

| File | What it is |
| --- | --- |
| `*.edits` | The rows: old type, new type (`null` when none is written), and what changed: `same`, `core`, `operators` or `core + operators`. Written before the first run |
| `*.structure` | The structure of the old types, checked by hand |
| `X.json` | What the pinned parser component returned for `X`, reduced as in `../declarations` |
| `X.full.json` | The complete tree from the same grammar |

Components and checksums are listed in `../declarations/README.md`.
