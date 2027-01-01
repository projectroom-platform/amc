# .am Language Specification 0.1

[한국어](SPEC.md) · [Introduction](README.en.md) · [Blocks one by one](docs/blocks.en.md)

.am (AI Markup) is a business language for auditing. It was not made for developers to write code in directly: AI writes it, and people read and check it. The converter `amc` turns it into Rust without AI. This document states the rules that `amc 0.1.30` actually checks. Any syntax not listed here is rejected.

## 1. Principles

- AI writes the scripts; people only read them. Easy to read comes before easy to write.
- Meaning is written out in words. Leaving something out never carries meaning.
- Different meanings have different shapes.
- One `.am` statement becomes exactly one fixed Rust shape.

## 2. Files and folders

| Location | Contents |
| --- | --- |
| `src/controller/*.am` | `router`: the doors through which the outside calls a `task` |
| `src/service/*.am` | constants, `task`, `def` |
| `src/model/*.am` | named types, `type` |
| `src/common/*.am` | `request def`: the inputs and outputs of other modules |
| `src/util/*.am` | `rust` functions that wrap external libraries |
| `sql/*.sql` | complete, named SQL statements |
| `tests/` | hand-written tests |

`src/`, `sql/`, and `tests/` sit side by side. `.am` and SQL files anywhere else inside `src/` are rejected. Hand-written Rust files are copied as they are. If a folder beside them holds code but is not read, such as `test/`, `amc check` and `amc build` report it (`not_read` in `--json`). This does not block.

`amc` opens only the addresses written in the `.am` files of `src/controller`. If a controller is written in Rust instead, merge its router into the app's router by hand. Without that, its addresses answer 404 and nothing else fails. `amc check` and `amc build` report a Rust file in `src/controller` that no other Rust uses (`not_opened` in `--json`). This does not block. The report can miss some cases, so no report does not mean that every address is open.

## 3. How to read a script

```python
MAX_LATE_FEE: number = 30000

# REQ-012 Return a rental
task return_rental(rental_id: text) -> map:
    rental: map = read one sql.rentals.find_for_update(rental_id, login.user_id)
    none:
        rollback "RENTAL_NOT_FOUND"
    end none
    fail:
        rollback "RENTAL_READ_FAILED"
    end fail

    late_fee: number = call calc_late_fee(rental.due_at, now)
    result: map = {"rental_id": rental_id, "late_fee": late_fee}
    commit result

    after commit:
        deleted: bool = request kv.delete("rentals", rental_id)
        fail:
            ignore
        end fail
    end after commit
end task
```

- Indent with 4 spaces and close each block with `end <name>`. Both must be right.
- A comment is a whole line that starts with `#`. A comment directly above a `task` or `def` is carried over as a Rust comment. The content of comments is not guaranteed.
- Names use lowercase letters, digits, and `_`. Only constants are all uppercase, and they go at the top of the file. Named types start with an uppercase letter, as in `Submitted`.
- A name cannot be declared twice. Parameters, constants, and `for` variables cannot be changed.

## 4. task and def

| | `task` | `def` |
| --- | --- | --- |
| Meaning | one business operation called from outside, one transaction | a function called only from inside |
| How it ends | `commit value` or `rollback "CODE"` | `return value` or `rollback "CODE"` |
| How it is called | only from a `router` | `x: number = call name(...)` |

- Both must return a value. If any path does not end, the script is rejected.
- Call a `def` in another file with `call file.name(...)`. There is no recursion.
- `rollback` inside a `def` rolls back the whole `task` that called it.
- The fields of the `map` a `task` returns are set by the committed value. If there are several `commit`s, their shapes must be the same.

### login and now

Inside a `task`, use these two words directly, without declaring or receiving them. They cannot be variable names.

| Word | Meaning |
| --- | --- |
| `login` | the logged-in user: `login.user_id`, `session_id`, `email`, `email_verified`, `display_name`, `status`, `role` |
| `now` | the server's current time, set once when the `task` starts and the same until it ends |

- They cannot be used in a `def`. A `def` receives the values it needs.
- A `task` that uses `login` can be opened only through a `with login` address.
- Being logged in is not the same as owning the data. For data that only its owner may see, pass `login.user_id` to the SQL and search with it.

### After the end

`after commit:` and `after rollback:` go at the very end of a `task`, in this order. Write only the ones you need.

| Result | What runs |
| --- | --- |
| commit succeeded | `after commit` |
| `rollback`, failed calculation, failed commit | `after rollback` |
| the result of the commit is unknown | neither runs; it ends as "outcome unknown" |

- Only `request` and `rust.` calls are allowed inside. SQL, `def`, `commit`, and `rollback` are not.
- A failure here does not change the result, so `fail:` holds only `ignore`.
- Parameters and constants can be used. `after commit` can also use variables of the `task` body, with the values they had at `commit`. Such a variable must be created at the outermost level of the `task` and have a value at every `commit`. It cannot be changed here.

A `def` can also have `after commit:`. It goes after `return`, at the very end of the `def`. Its purpose is to keep follow-up work next to the place that causes it.

```python
def read_policy(company_id: text) -> Policy:
    stored: Policy = read one sql.members.find_policy(company_id)
    none:
        rollback "POLICY_NOT_FOUND"
    end none
    fail:
        rollback "POLICY_READ_FAILED"
    end fail
    return stored

    after commit:
        filled: bool = request kv.fill_policy_if_absent(company_id, stored, POLICY_SECONDS)
        fail:
            ignore
        end fail
    end after commit
end def
```

- It runs **after the calling `task` has committed**, not when the `def` ends. If the `task` ends with `rollback` or with an unknown outcome, it does not run.
- It runs once per call. The order is the order in which the `def`s ended, and the `task`'s own `after commit` comes last. If one fails, the next ones still run.
- It may use the same things as a `task`'s `after commit`, and a body variable must have a value at every `return`. `login` and `now` cannot be used, because this is a `def`.
- `after rollback:` is allowed only in a `task`.

## 5. router

```python
router rentals:
    put "/rentals/{rental_id}/due" with login:
        input: map<days: number> = read body
        result: map = call rental.extend_rental(rental_id, input.days)
        return result
    end put

    module "rental.check":
        input: map<rental_id: text> = read body
        result: map = call rental.check_rental(input.rental_id)
        return result
    end module
end router
```

A `task` that is not in a `router` cannot be called from outside. The `router`s of all files are merged into one.

| Door | Caller | Login |
| --- | --- | --- |
| `get`, `post`, `put`, `delete` | screens or the outside | `with login` or `without login` is required |
| `module "name"` | another module of the same app | not written |

- A door receives input with `read body` if needed, `call`s one `task`, and `return`s its result. Calculations, `if`, and SQL are not allowed.
- `{name}` in an address is `text`. Overlapping addresses and names are rejected, even across files.
- `get` cannot call a `task` that changes data.
- `read body` receives the values sent with the call. Use it only in `post`, `put`, and `module`, and list every field. If the shape differs, the call is refused with `JSON_INVALID` and the `task` is not called. Fields that are not listed are dropped.
- A `datetime` in `read body` must have a time zone (`2026-12-20T10:00:00+09:00`). A date alone means that date in Korea.
- JSON uses `rentalId`; scripts use `rental_id`. `amc` converts between them.
- A `module` name has two parts, such as `"rental.check"` or `"invoice.markPaid"`, written exactly as the caller writes it.

| Result of the `task` | Called by address | Called by `module` |
| --- | --- | --- |
| commit | 200 and the result | the result |
| business refusal: a plain `rollback "CODE"` | 409 and `{"code": "CODE"}` | error `CODE` |
| missing data: `rollback` inside `none:` of `read one` or `request` | 404 | error `CODE` |
| fault: `rollback` inside `fail:`, failed commit | 503 | error `CODE`, `COMMIT_FAILED` |
| not known whether outside work was done: `rollback` inside `unknown:` | 504 | error `CODE` (`OUTCOME_UNKNOWN` to another module) |
| failed calculation | 500 and `CALC_ERROR` | error `CALC_ERROR` |
| outcome unknown | 504 and `OUTCOME_UNKNOWN` | error `OUTCOME_UNKNOWN` |

Among addresses that pass received values to SQL, `amc check` lists under "사람이 확인할 것" (for a person to check) those where it found no shape that checks that the data belongs to the logged-in user. This does not block. Only the shapes below count as a check; everything else is listed, even when it is correct.

| Shape that counts as a check | Example |
| --- | --- |
| One `AND` term of the outermost `WHERE` is exactly `column = value`, and the column belongs to the table being read or changed | `AND member_id = :member_id` |
| An `INSERT ... VALUES` of one row stores the value as it is, and every received `..._id` stored with it has also been checked | `VALUES (:rental_id, :member_id)` |
| After `read one`, an `if` that does `rollback` when the value differs from `login.user_id`, with no `commit`, `request`, or `call` in between | `if rental.member_id != login.user_id:` |
| An `id` already shown to be the user's by one of the above is used again on a column that points to the same table. An id of `rentals` counts only on `rentals.id` or `rental_id` | `read many sql.rentals.find_items(rental_id)` |

- When several tables are read, every table must be linked to the user's table by id, as in `rental_items.rental_id = rentals.id`. Reading the same table twice or linking in another way does not count as a check.
- Ownership passes only from the table that has the id to tables that point to that id. The items of my rental are mine, but the rental my favorite points to may be somebody else's, so reading rentals with `r.id = :rental_id AND f.member_id = :member_id` is listed.
- An aggregate such as `COUNT(*)` returns one row even when nothing matches, so it does not go to `none:` and does not count as checking the id.
- Listed even when correct: SQL that changes several tables, `WITH`, correlated `EXISTS` and `IN`, `<=>`, `INSERT ... SET`, `ON DUPLICATE KEY UPDATE`.
- Known limit: a lookup by another person's id read from the user's own row (`rental.friend_id`), and a second change by the same id after the row was handed to somebody else, are not listed.
- Known limit: when a shop (`shops`) is read by way of the user's own favorite id, and the shop's owner column has a different name from the favorite's `member_id`, such as `owner_id`, it is not listed.
- Not being listed does not mean it is safe. A person must read whether the column really means the owner. Addresses that query everything without a received value, `module`, and data fetched with `request` are not examined.
- The certificate records `owner_check_not_found` for each address, and for each `task` the SQL that uses `login.user_id` as `sql_by_user`.

A `rollback` code cannot start with `MODULE_`. The platform uses those names.

## 6. Types

| Type | Meaning |
| --- | --- |
| `number` | decimal, exact up to 28 significant digits; products and quotients beyond that are rounded |
| `text`, `bool`, `datetime` | text, true or false, date and time |
| `map<name: type, ...>` | one group with fixed fields |
| `list<name: type, ...>` | many `map`s of the same shape |

- A variable may say just `map` or `list`. The parameters and return value of a `def`, and an empty list, must list the fields inside `< >`.
- A value with more fields can be passed as long as it has every field that is needed.
- There is no NULL. Remove it in the SQL.

### Named types

Give a name in `src/model/*.am` to a long shape that appears in several places.

```python
type Submitted:
    id: text
    status: text
    total: number
end type
```

```python
def submit_draft(member_id: text, draft_id: text, submitted_at: datetime) -> Submitted:

expense: Submitted = read one sql.expenses.find_mine(expense_id, member_id)
expenses: list<Submitted> = read many sql.expenses.list_mine(member_id)
```

- A `type` is the shape of one record. Write one field per line and close with `end type`. It has no functions and no inheritance.
- For many records, write `list<Name>` where it is used. There is no list `type`, and `type Name = ...` is rejected.
- Use it wherever a type goes, in any `.am` file, without `import`. List every field. A type may use other names inside, but not itself.
- It is only a short name. `Submitted` and `map<id: text, status: text, total: number>` are the same type.
- Do not name a short shape that appears only once. It gives the reader one more place to look up.

## 7. Statements

```python
total: number = 0
total = total + 1

if total > 10:
    grade = "HIGH"
else if total > 5:
    grade = "MIDDLE"
else:
    grade = "LOW"
end if

for item in items:
    if item.is_free:
        continue
    end if
end for
```

- The operators are `+ - * /`, `== != < <= > >=`, and `and or not`. `+` is for numbers only.
- Do not put parentheses inside parentheses. Put the intermediate value in a variable. `date_text(now)` cannot be passed directly as an argument.
- Create a `map` or `list` as a variable first. `{...}` and `[...]` appear only on the right side of `=`; `commit`, `return`, and arguments take the variable.
- The result of `call`, `read`, `write`, and `request` always goes into a new variable with its type. To change an existing variable, receive into a new one and assign it on the next line.

```python
day: text = date_text(now)
found: map = read one sql.plans.find(day)
...
limit = found.limit
result: map = {"limit": limit}
return result
```

- If a calculation cannot be done, such as division by zero, it ends with `rollback "CALC_ERROR"`.
- There is no `while`, `break`, `try`, `import`, class, or overloading.

## 8. Calls to the outside

| Statement | What it receives | `none:` (nothing there) | `fail:` (failed) |
| --- | --- | --- | --- |
| `read one sql.file.name(...)` | one `map`, or one plain value if there is a single field | required | required |
| `read many sql.file.name(...)` | a `list`, empty when there are 0 rows | not used | required |
| `write sql.file.name(...)` | the number of changed rows, `number` | required | required |
| `request target.name(...)` | the type written in the `request def` or in the `rust` function with `or fail` | required with `or none`, otherwise not used | required; with `or unknown`, `unknown:` is required too |

- `none:` either ends, with `rollback` for example, or puts a default into the receiving variable.
- `fail:` of SQL ends, with `rollback` for example. `fail:` of a `request` may also put a default into the receiving variable and go on. The failure is still logged with its source line.
- One `task` is one transaction. In practice it opens at the first SQL and closes at `commit` or `rollback`. If it cannot be opened, control goes to that SQL's `fail:`. A `request` written above the first SQL has already run, whatever the state of the DB.
- In a `task` that opens a transaction, a `request` after the first SQL and before `commit` holds one DB connection while it waits for the answer. This does not block; `amc check` lists it. The certificate's `request_before_commit` records every `request` before `commit`.
- A `task` that clearly only reads does not start a transaction. It starts one if there is any SQL that changes data, any read that locks rows (`FOR UPDATE` and the like), or any read that calls a function `amc` does not know. Without a transaction, separate reads may see data from different moments. If the data must come from one moment, read it with one SQL statement. The decision includes the `def`s that are called, and the certificate records it as `transaction`.
- If `read one` gets two or more rows, or the result does not match the declared type, control goes to `fail:`.

```python
discount: number = read one sql.members.find_discount(member_id)
none:
    discount = 0
end none
fail:
    rollback "DISCOUNT_READ_FAILED"
end fail
```

Inside `none:` and `fail:` you may read again from another place. There is no need to put in a 0 or a flag variable first, and a refusal in the inner `none:` is "missing data" just the same.

```python
policy: map = request kv.find_policy(company_id)
none:
    stored: map = call read_policy(company_id)
    policy = stored
end none
fail:
    stored: map = call read_policy(company_id)
    policy = stored
end fail
```

### Calls without an answer: `unknown:`

When a request was sent but no answer came, there is no way to know whether the other side did it. With `or unknown` in the declaration, the caller writes this case separately from `fail:`.

```python
request def billing.invoice.create(rental_id: text, member_id: text, amount: number) -> map<invoice_id: text> or unknown
```

```python
invoice: map = request billing.invoice.create(rental_id, login.user_id, late_fee)
fail:
    rollback "INVOICE_FAILED"
end fail
unknown:
    rollback "INVOICE_UNKNOWN"
end unknown
```

| Block | Meaning |
| --- | --- |
| `none:` | an answer came, and it says there is nothing |
| `fail:` | it was certainly not done |
| `unknown:` | not known, because no answer came or it could not be read |

- **Add it only when the answer to both questions is yes.** (1) Does it change something that `rollback` cannot undo? (2) Is it a problem if it runs twice? Creating an invoice, taking a payment, and sending mail are such calls. Do not add it to reads, saves that overwrite with the same value, or deletes.
- Do not use it for SQL. Before `commit`, `rollback` cancels it too, and a `commit` without an answer already ends as "outcome unknown".
- It is used in both `request def` and `rust` functions. In a `rust` function the order is `or none or fail or unknown`, and the blocks follow the same order: `none:`, `fail:`, `unknown:`.
- Like `fail:`, `unknown:` ends, with `rollback` for example, or puts in a value. Inside `after`, use only `ignore`.
- A `rollback` inside it goes out as 504 when called by address, and as `OUTCOME_UNKNOWN` to another module. The written code stays in the log. If the caller is also `.am` and declared `or unknown`, it continues into the caller's `unknown:`.
- `src/common/gates.rs` decides which error codes mean "certainly failed". Every code that is not clear goes to `unknown:`.
- It does not prevent duplicates. Doing the same request only once when it arrives twice is up to the other side, which must filter by a value such as `rental_id`.
- A call without `or unknown` goes to `fail:` even when no answer came. The certificate lists the names of such calls in `no_answer_is_fail`, so the reader checks that nothing there would be a problem if it ran twice.

### SQL files

```sql
-- name: mark_returned
-- in: rental_id text, returned_at datetime
UPDATE rentals
SET returned_at = :returned_at
WHERE id = :rental_id
    AND returned_at IS NULL;
```

- One name, one statement. Only `SELECT` (or `WITH`), `INSERT`, `UPDATE`, `DELETE`, and `REPLACE` are allowed.
- `-- in:` lists the received values, and `-- out:` of a read lists the returned values, each as `name type`. Arguments are passed in the order of `-- in:`.
- The names in `-- in:` and the `:name`s in the statement must match exactly. Whether `-- out:` matches the real columns is not checked in advance in 0.1.
- DB times are read and written in UTC. A `DATE` value, which has no time, is read as that date in Korea. To store one, pass the `text` made by `date_text`.
- Passing a list to `IN (...)` is not possible yet.

### Other modules

```python
request def billing.invoice.create(rental_id: text, amount: number) -> map<invoice_id: text>
```

Write it on one line in `src/common/*.am`. Scripts use `mark_paid` and `rental_id`; when calling, `amc` changes them to `markPaid` and `rentalId`, including names inside `map` and `list`. Names in the returned value are changed the other way. The module name at the front is not changed. A letter must follow `_` in a name (`line1`, not `line_1`).

### External libraries

#### Rules every `rust` function must follow

**A `rust` function holds only the technical requirements of the SDK. Business decisions stay in the business code that calls it.** This holds with or without `or fail`. `amc` cannot check the body, so the AI that writes it and the person who reads it must keep these rules.

1. Write only the technical requirements of that SDK or library: creating the Client, awaiting, the shape of options, converting values, passing errors up.
2. Do not write business decisions. The key that decides whose data it is, amounts and limits, durations, whether to overwrite, and what to do on failure are decided in the business code and passed in, or shown in the function name. The key that decides whose data it is and amounts cannot be replaced by a name, so they must always be passed in.
3. Show behavior that changes the result in the name: `fill_policy_if_absent`, not `fill_policy`.
4. Do not turn a failure into an empty value or "nothing there". Always send it to the caller's `fail:`.
5. The shorter the body, the better. There is no limit on its length, but write business rules in a `def`.
6. Having many functions is fine. Wrap each piece of work once, call it from many places, and choose whatever makes the `.am` that people read tidier.

The question to ask: "Could the person in charge of the business disagree with this line?" If so, move it out.

Build the key that decides whose data it is in the business code, as in `join_key(login.user_id, draft_id)`, and pass it in. For an example, see `find_draft` below.

#### Shape

```python
from strsim "0.11.1"

rust distance(a: text, b: text) -> number:
    Decimal::from(strsim::levenshtein(&a, &b))
end rust
```

- Keep one file per library in `src/util/*.am`, and call it with `call rust.file.name(...)`.
- The body is plain Rust. An exact version is required, and conflicting versions are rejected.
- The body is outside the guarantee. The certificate records the name and version.

For a function that goes outside and can fail, such as KV, write `or fail` in the return position and call it with `request`.

```python
from projectroom-kv "0.1.0-preview.9"

# Reads a draft
rust find_draft(key: text) -> map<title: text, amount: number> or none or fail:
    let kv = shared(projectroom_kv::Client::new)?;
    let entry = kv.get(ctx, "expense-draft", &key).await?;
    Ok(entry.map(|e| e.value))
end rust
```

```python
key: text = join_key(login.user_id, draft_id)
draft: map = request kv.find_draft(key)
none:
    rollback "DRAFT_NOT_FOUND"
end none
fail:
    rollback "DRAFT_READ_FAILED"
end fail
```

- What is written in the return position pairs with the caller's blocks: `or none` with `none:`, `or fail` with `fail:`, `or unknown` with `unknown:`. If it is written, that block is required. Write them in this order. `or none` and `or unknown` are used only together with `or fail`.
- A function without `or fail` is a calculation that does not go outside and does not fail; call it with `call rust.file.name(...)`. A `request def` can always fail, so it does not say `or fail`.
- The name called with `request` is `file.name`. In the body, `Ok(None)` means nothing there.
- The body may use the request's `ctx`, `.await` to wait, and `?` to pass a failure up. `shared(...)` creates the Client once and reuses it, `camel(&value)` gives JSON with names in the `spentOn` style, and `whole_number(value)` gives an integer. `Err("CODE".into())` reports a failure directly and means it was certainly not done. If that is not known, use `Err(GateError::Unknown("CODE".into()))`.
- The original code of a failure stays only in the log. If a returned `map` or `list` does not match the written type, control goes to `fail:`.
- Names of parameters and returned values follow the same rules as calls to other modules.
- This work is outside the transaction, so `rollback` does not undo it. The certificate's `outside_calls` records the name, library, and version.
- Call the DB through SQL files and other modules through `request def`. Do not wrap them this way.

## 9. Built-in functions

| Area | Functions |
| --- | --- |
| Numbers | `round_half_up(value, digits)`, `round_up`, `round_down`, `min(a, b)`, `max(a, b)`, `abs(value)`, `remainder(a, b)` |
| Text | `len`, `concat(a, b)`, `join_key(a, b)`, `substring(value, start, count)`, `contains`, `starts_with`, `upper`, `lower`, `trim` |
| Conversion | `number_to_text`, `text_to_number` |
| Dates | `days_between(earlier, later)`, `add_days`, `add_months`, `start_of_day`, `start_of_month`, `date_text` |
| Lists | `count(list)`, `append(list, map)` |

- `len` is the number of characters. `substring` starts at 0.
- `join_key` joins two values as `a/b` to make a KV key. In the first value, `/` becomes `%2F` and `%` becomes `%25`, so different values give different keys. `concat` does not guarantee this.
- `round_up` rounds away from 0, and `round_down` rounds toward 0.
- Date calculations use the date in Korean time.

## 10. Conversion and certificate

| Command | What it does |
| --- | --- |
| `amc check <folder>` | checks the rules and reports the lines to fix; when it passes, shows every open door |
| `amc build <folder> --out <folder>` | makes a complete Rust project and `certificate.json`; without `--out` it builds into `generated/`, and it creates the folder if it is missing |
| `amc verify <folder> --out <folder>` | checks that the generated Rust is exactly what the current source produces |
| `amc verify <folder> --out <folder> --record <file>` | checks, and `amc` itself writes the result to the file |
| `amc trace <folder>` | shows Rust lines from errors or logs as lines of the source |
| `amc version` | shows the version, hashes, and provider; `amc --version` is the same |
| `amc license` | shows the license |

`--json` gives the result as one JSON object (except `trace`). The exit codes are:

| Code | `result` | Meaning |
| --- | --- | --- |
| 0 | `ok` | passed |
| 1 | `rejected` | the source needs fixing; `problems` has the file, line, and reason |
| 2 | `different` | the generated Rust differs from what the current source produces; `files` has the differing files, and `same_converter` says whether the same converter made it |
| 3 | `stopped` | stopped without overwriting, because a file was edited by hand or not made by `amc` |
| 4 | `usage` | wrong command or folder |
| 5 | `error` | a file could not be read or written, or an error in `amc` itself |

The certificate's `converter_source` is the hash of the converter's source. `amc` on Mac and on Linux has the same value, so the certificate is the same wherever it is made. The hash of the executable differs between computers, so it is not in the certificate; `amc version` and `executable_sha256` in `--json` show it.

The same source and the same `amc` always give the same result. Commit the generated Rust to Git together with the source. The generated test `tests/am_certificate.rs` compares against the certificate during `cargo test`, so the build fails if the Rust was edited by hand, or if a script was changed and not converted again. If the certificate was edited as well, `amc verify` finds it.

`amc verify` also reports files that are not in the source as different (2). In a separate folder (`generated/`) it looks at every file. In a folder that contains the source, as with `--out .`, it looks at `src/`, `sql/`, `tests/`, and the files that change how cargo works: `build.rs`, `.cargo/`, and `rust-toolchain`. If you need such a file, put it in the source folder (`am/`). It does not look at `Cargo.lock`, `target/`, `.git`, or `.gitignore`.

With `--record`, the result is written whether it matched or not. It is evidence only if the one that judged writes it. Keep this file as it is, without editing.

| Field | Meaning |
| --- | --- |
| `same` | `true` if the generated Rust is exactly what the source produces |
| `result`, `exit`, `message` | the result and exit code from the table above, and the text shown on the screen |
| `certificate_sha256` | hash of the certificate made again from the current source; if `same` is `true`, it equals the hash of `certificate.json` in the folder |
| `converter`, `converter_source`, `executable_sha256` | version and hashes of the `amc` that checked |
| `files`, `problems` | only when there are differing files or places to fix in the source |

`amc` cannot know the time, commit, or deployment number, so it does not write them. The build writes them in its own record. Keep the record outside the source folder and outside the place where the generated Rust is. The previous record is removed at the start, and nothing new is written when the exit code is 4. If the file name is left out, `amc` cannot know what to remove either, so trust a record only when the exit code is 0, 1, 2, or 5. A file that is not a record of `amc` is not overwritten.

| What the certificate says | What it does not say |
| --- | --- |
| every `.am` passed the rules | whether the script matches the business intent |
| which Rust came from which source (hash per file) | the correctness of the converter and the common library themselves |
| for each `task`, the login information, current time, SQL, outside calls, and libraries it uses; the list of places that can be called from outside | the meaning of the SQL, the body of `rust` functions, hand-written Rust (including the login check) |

The certificate's `review_by_human` gathers in one list everything a person must read separately as Rust. Each `rust` function has its own hash, and so does each other file. The list includes every file that can change the code that runs: not only hand-written `.rs`, but also `Cargo.toml`, settings in `.cargo/`, and pieces that Rust includes. `.am` and SQL are read as they are, so they are not in it. Compared with an earlier certificate, only the entries whose `sha256` or library `version` changed need to be read again. The hash of a function covers the lines from the one that starts with `rust` to the `end` line, so it stays the same if the function moves or only the comment above it changes. Files in `tests/` are not deployed, so they are not in this list, only in `hand_written_rust`.

### Finding the line of an error

| When | What you see |
| --- | --- |
| compile error, panic, build log | give it to `amc trace <folder>`, which adds the source line below the Rust line. Example: `cargo check --message-format=json \| amc trace .` |
| a `task` that could not `commit` while running | the log has the `task` name, the code, and the source line (`rental.am:34`). For `fail:` it also has the code that failed first, and inside a `def` also the calling line |
| a failure passed over with `ignore` | the log has the call, the source line, and the code that failed |

- Source lines reach into `.am`, SQL files, and the body of `rust` functions. Errors in hand-written Rust are shown as they are.
- The line mapping is in `am_map.json`, and its hash is in the certificate. If a file changed after it was made, `amc trace` says so.
- A failed commit and an unknown outcome are logged with the line where the `task` starts.
- The answer the caller receives does not include the line or the code that failed first.

## 11. Not settled in 0.1

- The `-- in:` declaration and defaults in `none:` were added in their proposed shape. They may change.
- A `number` goes out in JSON as text (`"302"`) to keep it exact. Both numbers and text are accepted on the way in, but beyond 15 digits, decimals included, it must be sent as text to be exact.
- 0 rows of a `write` follows the count that MySQL reports. Depending on settings, rows whose values stay the same may not be counted.
- A business refusal by the other module is also `fail:`. What it did before refusing, such as a KV save or work in yet another module, may remain. `amc` cannot tell you this.
- There is no limit yet on the number of rows of `read many`.
