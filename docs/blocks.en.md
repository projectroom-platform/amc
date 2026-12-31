# .am code blocks

[한국어](blocks.md) · [Home](../README.en.md) · [Language specification](../SPEC.en.md)

.am (AI Markup) is a language for auditing: AI writes it, and people read and check it. It is made of a small set of blocks. Each block has one job, and each opening word is paired with a closing one (`end <name>`). This page shows the blocks one by one and explains what each is for.

Most of the code is taken as is from the [rental example](../example/rental). `type`, `after commit:` in a `def`, and the `rust` function that uses KV come from an expense request module.

## At a glance

One request travels like this.

```
request from outside
  └─ router           which address calls which piece of business work
       └─ task        one piece of work: it saves (commit) or undoes (rollback)
            ├─ def        calculations and rules inside the work
            ├─ sql/       SQL that reads and writes data
            ├─ request    calls to another, remote system
            └─ rust       an external Rust library
```

Six blocks are placed in files.

| Block | Description | Corresponding Rust | Location |
|---|---|---|---|
| [`router`](#router-the-doors) | A code block that describes the URLs of a web project | `axum::Router` | `src/controller/` |
| [`task`](#task-one-piece-of-business-work) | A code block that describes one piece of business work. Runs as one transaction | `async fn` with `commit` and `rollback` handling | `src/service/` |
| [`def`](#def-rules-inside-the-work) | A function called from inside the work | `async fn` | `src/service/` |
| [`type`](#type-the-shape-of-data) | A code block that sets the fields of data and their types | `struct` | `src/model/` |
| [`request def`](#request-def-calling-a-remote-system) | A code block that calls another, remote system | a `Gates::request` call and a `struct` for the answer | `src/common/` |
| [`rust`](#rust-external-libraries) | A function written directly in Rust to use an external library | `fn` or `async fn`, with the body as written | `src/util/` |

These blocks go inside them.

| Block | Description | Corresponding Rust |
|---|---|---|
| [`none:`](#none-and-fail-when-nothing-is-there-and-when-it-fails) | What to do when there is no result | `Ok(None)` in a `match`; for a write, 0 rows changed |
| [`fail:`](#none-and-fail-when-nothing-is-there-and-when-it-fails) | What to do when it fails | `Err` in a `match` |
| [`unknown:`](#unknown-when-nobody-knows-whether-it-was-done) | What to do when it is not known whether the remote system did it | `Err(GateError::Unknown)` in a `match` |
| [`if`, `for`](#if-and-for-conditions-and-repetition) | Conditions and repetition | `if`, `for` |
| [`after commit:`, `after rollback:`](#after-commit-and-after-rollback-work-after-the-end) | Work to do after saving or undoing | a separate `async fn` called after `commit` or `rollback` |

## `router`: the doors

**Role: a code block that describes the URLs of a web project. It decides which address calls which work, and whether a login is needed.**

```python
router rentals:
    put "/rentals/{rental_id}/due" with login:
        input: map<days: number> = read body
        result: map = call rental.extend_rental(rental_id, input.days)
        return result
    end put
end router
```

How to read it: when a `put` request arrives at `/rentals/{rental_id}/due`, and only for a signed-in user, call `extend_rental` with the received `days` and return its result.

- **Doors exist only here.** A `task` that is not in a `router` cannot be called from outside, so this block alone shows everything that is open.
- **The login rule must be written.** Without `with login` or `without login`, `amc` rejects the door.
- **No calculations and no SQL.** A door only calls one `task` and returns the result.

Doors called by address are `get`, `post`, `put` and `delete`. A door called by another module of the same app is written as `module`.

```python
module "rental.check":
    input: map<rental_id: text> = read body
    result: map = call rental.check_rental(input.rental_id)
    return result
end module
```

## `task`: one piece of business work

**Role: a code block that describes one piece of business work, and runs as one transaction. It is the center of .am.**

```python
# Moves the due date to the given number of days from now, 14 at most
task extend_rental(rental_id: text, days: number) -> map:
    if days < 1 or days > 14:
        rollback "DAYS_INVALID"
    end if

    due_at: datetime = add_days(now, days)
    changed: number = write sql.rentals.change_due(rental_id, login.user_id, due_at)
    none:
        rollback "RENTAL_NOT_FOUND"
    end none
    fail:
        rollback "EXTEND_FAILED"
    end fail
    result: map = {"rental_id": rental_id, "due_at": due_at}
    commit result
end task
```

How to read it: fewer than 1 day or more than 14 is refused. The new due date is calculated and written. If there is no rental to change, it is refused. If the SQL fails, everything is undone. If everything passes, it is saved and the result is returned.

- **There are only two endings.** `commit value` saves and ends. `rollback "CODE"` undoes and ends. If any path reaches neither, `amc` rejects the script.
- **`login` and `now` are ready to use.** `login` is the signed-in user, and `now` is the time the work started.
- **The comment above is the place for the requirement.** It is carried over to the generated Rust. `amc` does not check that the comment matches the code.

## `def`: rules inside the work

**Role: a function called from inside the work. It separates a calculation or a decision and gives it a name.**

```python
def calc_late_fee(items: list<price: number, is_free: bool>, due_at: datetime, returned_at: datetime, discount: number) -> number:
    late_days: number = days_between(due_at, returned_at)
    if late_days <= 0:
        return 0
    end if

    total: number = 0
    for item in items:
        if item.is_free:
            continue
        end if
        fee: number = round_half_up(item.price * DAILY_LATE_RATE * late_days, 0)
        total = total + fee
    end for
    payable: number = max(total - discount, 0)
    return min(payable, MAX_LATE_FEE)
end def
```

A `task` calls it with `call` and receives the result in a named variable.

```python
late_fee: number = call calc_late_fee(items, rental.due_at, now, discount)
```

- **It ends with `return value`.** A `rollback` inside a `def` undoes the whole `task` that called it.
- **It receives every value it needs.** `login` and `now` cannot be used inside, so the first line shows what the calculation depends on.
- **Names in capitals are constants.** They are kept at the top of the file.

```python
DAILY_LATE_RATE: number = 0.10
MAX_LATE_FEE: number = 30000
```

## `if` and `for`: conditions and repetition

**Role: the branches and repetitions of the work.** `calc_late_fee` above has both.

```python
for item in items:
    if item.is_free:
        continue
    end if
    fee: number = round_half_up(item.price * DAILY_LATE_RATE * late_days, 0)
    total = total + fee
end for
```

How to read it: go through the items one by one, skip the free ones, and add a late fee of 10% per day for the rest.

- `if`, `else if` and `else` close with `end if`, and `for` closes with `end for`.
- `for` is the only loop. There is no `while`.
- Parentheses do not go inside parentheses. Intermediate results get names, so each line has one thing to read.

## `none:` and `fail:`: when nothing is there, and when it fails

**Role: directly below a call to the outside, says what to do when it does not go well.**

```python
rental: map = read one sql.rentals.find_for_update(rental_id, login.user_id)
none:
    rollback "RENTAL_NOT_FOUND"
end none
fail:
    rollback "RENTAL_READ_FAILED"
end fail
```

How to read it: read my rental. If there is none, refuse with "not found". If reading fails, end with "read failed".

`none:` can also put in a default instead of ending. A member without a discount is calculated with 0.

```python
discount: number = read one sql.members.find_discount(login.user_id)
none:
    discount = 0
end none
fail:
    rollback "DISCOUNT_READ_FAILED"
end fail
```

| Statement | What it does | `none:` | `fail:` |
|---|---|---|---|
| `read one` | Reads one record | Required | Required |
| `read many` | Reads several records; an empty list if there are none | Not used | Required |
| `write` | Inserts, updates or deletes | Required (0 rows changed) | Required |
| `request` | Calls another, remote system | Required if the declaration has `or none` | Required |

**They cannot be left out.** Without a required block, the script is not converted. Removing `fail:` from `extend_rental` gives the message below. Messages are in Korean for now; this one says that `fail: ... end fail` must follow directly.

```
src/service/rental.am:112: 바로 뒤에 fail: ... end fail이 있어야 합니다
```

## `unknown:`: when nobody knows whether it was done

**Role: treats a request that was sent but never answered separately from a failure.**

```python
invoice: map = request billing.invoice.create(rental_id, login.user_id, late_fee)
fail:
    rollback "INVOICE_FAILED"
end fail
unknown:
    rollback "INVOICE_UNKNOWN"
end unknown
```

How to read it: ask for an invoice to be created. If it was certainly not created, end with `INVOICE_FAILED`. If it is not known, end with `INVOICE_UNKNOWN`.

- Use it only for calls that cannot be undone and cause trouble if they run twice, such as invoices, payments and mail. Once the declaration says `or unknown`, this block is required.
- It does not prevent duplicates. The receiving side filters out repeated requests.

## `after commit:` and `after rollback:`: work after the end

**Role: follow-up work once the result is decided. A failure here does not change the result.**

```python
after commit:
    deleted: bool = request kv.delete("rentals", rental_id)
    fail:
        ignore
    end fail
end after commit
after rollback:
    recorded: bool = request log.write("return_rental", rental_id)
    fail:
        ignore
    end fail
end after rollback
```

How to read it: if it was saved, delete the stored value. If it was undone, leave a log entry. If either one fails, move on (`ignore`).

- They go at the very end of a `task`. SQL cannot be used here.
- If it is not known whether the save happened, neither runs.
- A `def` can have `after commit:` too. It runs after the calling `task` has saved, so follow-up work can sit next to its cause.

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

## `type`: the shape of data

**Role: a code block that sets the fields of data and their types. It gives a name to a shape that appears in several places.**

```python
# What a member gets back for a request that was sent
type Submitted:
    id: text
    status: text
    total: number
end type
```

- It is the shape of one record. Several records are written as `list<Submitted>` where they are used.
- It has no functions and no inheritance. It is a list of fields, not a class.
- Fields are `number`, `text`, `bool` or `datetime`, or a `map` or `list` of these. There is no NULL.

## `request def`: calling a remote system

**Role: a code block that calls another, remote system. It says in one line what is sent and what comes back.**

```python
request def billing.invoice.create(rental_id: text, member_id: text, amount: number) -> map<invoice_id: text> or unknown
```

How to read it: send a rental id, a member id and an amount to `invoice.create` of the billing module, and receive an invoice id. It may end up not known (`or unknown`).

It is a one-line declaration without a closing word. The `unknown:` example above shows the caller. Reading this file alone tells you which systems the code depends on.

## `rust`: external libraries

**Role: a function written directly in Rust to use an external library. It wraps, in a few lines, technical work that .am cannot express. The business code sees only its name.**

A function that only calculates is called with `call`.

```python
from strsim "0.11.1"

# Number of edits needed to turn a into b
rust distance(a: text, b: text) -> number:
    Decimal::from(strsim::levenshtein(&a, &b))
end rust
```

```python
gap: number = call rust.similarity.distance(member.name, name)
```

A function that goes outside says `or fail` and is called with `request`. `or none`, `or fail` and `or unknown` in the declaration pair with `none:`, `fail:` and `unknown:` at the caller.

```python
from projectroom-kv "0.1.0-preview.9"

# The caller makes the key, so that the script shows whose draft it is
rust find_draft(key: text) -> Draft or none or fail:
    let kv = shared(projectroom_kv::Client::new)?;
    let entry = kv.get(ctx, "expense-draft", &key).await?;
    Ok(entry.map(|e| e.value))
end rust
```

```python
key: text = join_key(member_id, draft_id)
draft: Draft = request kv.find_draft(key)
none:
    rollback "DRAFT_NOT_FOUND"
end none
fail:
    rollback "DRAFT_READ_FAILED"
end fail
```

- **It holds only technical details.** Business decisions, such as whose data it is, how much is allowed and what to do on failure, stay with the caller.
- **The shorter, the better.** There is no limit on its length, but business rules go in a `def`.
- **People review it separately.** `amc` cannot check the Rust inside, so the certificate gathers the names and hashes in `review_by_human`.

## SQL files

**Role: keeps the statements that read and write data apart from the business code.** They are not .am blocks, but they are read together.

```sql
-- name: change_due
-- in: rental_id text, member_id text, due_at datetime
UPDATE rentals
SET due_at = :due_at
WHERE id = :rental_id
    AND member_id = :member_id
    AND returned_at IS NULL;
```

- `sql.rentals.change_due(...)` calls `change_due` in `sql/rentals.sql`. Values are passed in the order of `-- in:`.
- Statements are never assembled in code, so the SQL that runs can be gathered and reviewed on its own.
- This statement changes a rental only if it belongs to the signed-in member and has not been returned. Conditions like these live in the SQL, so read it together with the `.am`.

## Where to start reading

1. Look in `src/controller/` to see which doors are open.
2. Read the `task` behind a door from top to bottom.
3. At a `call`, look at that `def`. At `sql.`, look at that SQL.
4. If there are `rust` functions, someone who knows Rust reviews just those.

The full rules are in the [language specification](../SPEC.en.md).
