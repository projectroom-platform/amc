# Working with .am in this repository

.am (AI Markup) is a small business language for auditing. It was made for you, the AI, to write and for people to read and check, and `amc` turns it into Rust by fixed rules. The language is not in your training data, so do not guess the syntax from Python.

## Read first

1. `SPEC.en.md`: the whole language. Anything not written there is rejected.
2. `example/salon/`: a complete program that runs locally. Copy its shapes.
3. `example/rental/`: calls to other modules, `unknown:`, and a wrapped Rust library.

## What goes where

| Location | Contents |
|---|---|
| `src/controller/*.am` | `router`: addresses, `with login` or `without login`. One `task` per door |
| `src/service/*.am` | constants, `task`, `def`: every business rule |
| `src/model/*.am` | `type` |
| `src/common/*.am` | `request def` |
| `src/util/*.am` | `rust` functions: technical code only, as short as possible. Business rules go in a `def` |
| `sql/*.sql` | named, complete SQL statements for MySQL |
| `src/*.rs` | hand-written Rust: server, database and login connections. No business rules |
| `tests/*.rs` | hand-written tests |
| `generated/` | made by `amc`. Never edit it |

## The order of work

If there is no `./amc` at the top of the repository, copy the one for this computer from `bin/` (see step 1 of `docs/start.en.md`). Then, for the project `example/salon`:

```sh
./amc check example/salon                      # 1. fix the .am until it passes
./amc build example/salon                      # 2. writes example/salon/generated
(cd example/salon/generated && cargo test)     # 3. compiles and tests the Rust
./amc verify example/salon                     # 4. the Rust is exactly what the source produces
(cd example/salon/generated && cargo run)      # 5. http://localhost:3000; it keeps running until stopped
```

- After every change to `.am`, SQL, hand-written Rust or tests, start again from 1. Edit the source, never the copy in `generated/`.
- `amc check` prints `file:line: reason` in Korean. Read the reason, look up that rule in `SPEC.en.md`, and fix that line. `--json` gives the same as JSON.
- Exit codes: 0 passed, 1 fix the source, 2 the Rust differs from the source, 3 a file in `generated/` was edited by hand, 4 wrong command or folder, 5 a file could not be read or written, or an error in `amc`.
- After exit code 3, move anything worth keeping to the source, delete the named files in `generated/`, and build again.
- If the Rust does not compile, `cargo check --message-format=json | ../../../amc trace .` inside `generated/` shows the line of the source.

## Rules that are easy to get wrong

- Every block closes with `end <name>`, and the indent is 4 spaces.
- `read one` and `write` need `none:` and then `fail:`. `read many` needs only `fail:`. `write` changing 0 rows goes to `none:`.
- The result of `call`, `read`, `write` and `request` goes into a new variable with its type.
- `commit`, `return` and arguments take a variable, not `{...}` or `[...]`. Make the `map` first.
- No parentheses inside parentheses. Give the inner result a name.
- `login` and `now` exist only in a `task`. Pass them to a `def` as values.
- SQL arguments follow the order of `-- in:`. There is no NULL: remove it in the SQL with `COALESCE`.
- For data that only its owner may see or change, put `login.user_id` in the `WHERE` of the SQL.
- For "only the first one gets it", check again in the `WHERE` of the write, and treat 0 rows as the refusal.

## When you are done

Show the person the changed `.am` and SQL, not the Rust. Say which business rules changed, which decisions you made that they did not mention, and what `amc check` lists under "사람이 확인할 것" (for a person to check).
