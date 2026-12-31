# JSON reports from `luxpath check`

```sh
luxpath check examples/corridor.toml --json > report.json
```

The command writes one UTF-8 JSON document to stdout. The flag can also precede the scene path.
Without it, `check` prints text. Library callers can use `luxpath_report::json(&scene, &evaluation)`.
See the [complete corridor report](../apps/luxpath-cli/tests/fixtures/corridor.json).

**A computed illuminance does not establish compliance.** Read `verdict` and `findings` for that.
Until M4 verifies the requirement values, the examples produce a report and exit with 3.
This is a calculation, not a certificate. A competent designer remains responsible for the design.

| Exit code | Meaning |
|---|---|
| 0 | `pass` |
| 1 | `fail` |
| 2 | Invalid arguments, unreadable input or a report error. A diagnostic goes to stderr and stdout stays empty. JSON output is limited to 64 MiB. |
| 3 | `cannot verify` |

## Format 1

Check `format` before reading the rest. Readers should ignore additional fields they do not use.
Object keys are sorted for reproducible comparisons. Arrays follow the same order as the text report.

| Field | Meaning |
|---|---|
| `format` | Integer schema version, currently `1`. |
| `scene` | Project name from the [scene file](scene-format.md). |
| `mode`, `edition` | Calculation mode (`emergency`) and standard with its edition (`EN 1838:2024`). |
| `results` | One entry per route, area and point, in that order. |
| `findings` | One entry per applicable requirement on each element. |
| `verdict`, `verdict_reason` | Overall decision (`pass`, `fail` or `cannot verify`) and its explanation. |
| `assumptions` | Strings describing direct light, obstacles, maintenance factor, grid and declared emergency output. |
| `warnings` | Diagnostic strings, or an empty array. |
| `disclaimer` | The same statement of the designer's responsibility as in the text report. |

## Results and findings

Each result has the scene element's `id`, `name` (possibly empty) and `kind` (`route`, `area` or `point`).
For areas and points, `subtype` gives the scene's kind, such as `high-risk` or `exit`.
`horizontal` describes the floor for a route or area and the horizontal plane at a point.
Only points with a facing direction also have `vertical`, for the facing surface.

Each plane has one of two outcomes.

- `"status": "computed"` includes `min_lx`, `mean_lx`, `max_lx`, the integer count `points` and
  `max_to_min`. Illuminances are rounded to two decimal places and the ratio to one, as in the text.
  JSON numbers may omit trailing zeros. The ratio uses the original values and is `null` when
  the minimum is zero (unbounded).
- `"status": "cannot verify"` includes a `reason` and omits the statistics.

Each finding links to a result by `element` (the element ID). It carries the `requirement` ID from
[`parity/features.toml`](../parity/features.toml), a `clause` string for the stated edition, a `title`,
a `verdict` using the same three values as the overall decision, and its `reason`.
