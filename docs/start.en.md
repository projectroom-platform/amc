# Start here, step by step

[한국어](start.md) · [Home](../README.en.md) · [Code blocks](blocks.en.md) · [Language specification](../SPEC.en.md)

You will download a salon booking program, turn it into Rust, and run it on your own computer. Then you will add one business rule, and finally ask AI to do it. No database or account is needed.

```
.am and SQL  ──amc check──▶  rules passed  ──amc build──▶  Rust (generated/)  ──cargo run──▶  running
```

## Before you start

- You need **Git** and **Rust** (checked with 1.100). Install Rust as described at [rustup.rs](https://rustup.rs). A Mac also needs the Xcode command line tools, Windows needs the Visual Studio C++ build tools, and Linux needs a C compiler such as `gcc`.
- `amc` is in this repository, so there is nothing to install for it.

## 1. Download

```sh
git clone https://github.com/projectroom-platform/amc.git
cd amc
```

Copy the executable for your computer under the name `amc`. Run only the line that fits.

```sh
cp bin/macos/amc-macos-arm64 amc    # Mac (Apple Silicon)
cp bin/macos/amc-macos-amd64 amc    # Mac (Intel)
cp bin/linux/amc-linux-amd64 amc    # Linux (Intel, AMD)
cp bin/linux/amc-linux-arm64 amc    # Linux (ARM)
```

```sh
chmod +x amc
./amc version
```

On Windows, run `copy bin\windows\amc-windows-amd64.exe amc.exe` in PowerShell, and read `./amc` on this page as `.\amc`. If the Korean text is garbled when you save the output to a file, run `[Console]::OutputEncoding = [Text.Encoding]::UTF8` first.

## 2. Read

The program is in [example/salon](../example/salon). Before running it, read how a booking works.

| File | Contents | Written in |
|---|---|---|
| [src/controller/slot.am](../example/salon/src/controller/slot.am) | Three open doors: list, reserve, cancel | .am |
| [src/service/slot.am](../example/salon/src/service/slot.am) | The business rules | .am |
| [src/model/slot.am](../example/salon/src/model/slot.am) | The shape of the data | .am |
| [sql/slots.sql](../example/salon/sql/slots.sql) | The SQL that reads and writes | SQL |
| [src/main.rs](../example/salon/src/main.rs), [src/local.rs](../example/salon/src/local.rs) | Web server, local database and customers | Rust |
| [src/page.html](../example/salon/src/page.html) | The screen | HTML |

Only the business rules are in .am. The rest is ordinary Rust and HTML.

## 3. Check

```sh
./amc check example/salon
```

It passes (`통과`) and lists every door that can be called from outside. Messages from `amc` are in Korean for now.

```
통과

열린 곳
  GET    /slots  (로그인 필요)  slot.list_slots
  POST   /slots/{slot_id}/reserve  (로그인 필요)  slot.reserve
  POST   /slots/{slot_id}/cancel  (로그인 필요)  slot.cancel
```

Below that, under "사람이 확인할 것" (for a person to check), it shows the reserve address. It means that no condition was found that checks whether the data belongs to the user. Anyone should be able to book an open time, so this is right here.

## 4. Turn it into Rust

```sh
./amc build example/salon
```

This makes a Rust project and a certificate (`certificate.json`) in `example/salon/generated/`. Open [slot.am](../example/salon/src/service/slot.am) and `generated/src/service/slot.rs` side by side: the comments in the Rust give the line numbers of the `.am`.

## 5. Compile and run

```sh
cd example/salon/generated
cargo test
cargo run
```

The first time takes a while because libraries are downloaded. 5 tests pass. Two warnings about unused variables (`gates`, `args`) are fine.

Open <http://localhost:3000> in a browser.

![Salon booking screen](salon.en.png)

- Book a time as **Mina**, then switch to **Junho** and press the same time. You get `409 {"code":"SLOT_TAKEN"}`.
- **Sora** is a suspended customer, so you get `AUTH_FORBIDDEN`.
- The terminal shows which rule refused it, by the line number of the `.am`.

```
  slot.reserve rolled back: SLOT_TAKEN at slot.am:30
```

To stop, press Ctrl+C in the terminal, and go back to the top of the repository with `cd ../../..`.

## 6. Add a rule

Right now one customer can take every time. Let us add the rule **"a customer can hold at most 2 bookings"**.

Add this at the bottom of `example/salon/sql/slots.sql`.

```sql
-- name: count_mine
-- in: customer_id text, from_time datetime
-- out: count number
SELECT COUNT(*) AS count
FROM slots
WHERE booked_user_id = :customer_id
    AND starts_at > :from_time;
```

Add this at the top of `example/salon/src/service/slot.am`, below `DAYS_SHOWN`.

```python
MAX_BOOKINGS: number = 2
```

In `reserve` in the same file, add this directly above the line that starts with `booked: number = write`.

```python
    mine: number = read one sql.slots.count_mine(login.user_id, now)
    none:
        mine = 0
    end none
    fail:
        rollback "SLOT_READ_FAILED"
    end fail
    if mine >= MAX_BOOKINGS:
        rollback "TOO_MANY_BOOKINGS"
    end if
```

Save, convert again, and run.

```sh
./amc build example/salon
cd example/salon/generated
cargo run
```

Press a third time as Mina and you get `TOO_MANY_BOOKINGS`. Bookings you made earlier count too. To start over, delete `generated/target/salon.db` and run again.

## 7. Get it wrong on purpose

Go back to the top of the repository (`cd ../../..`) and try two things.

**Leave out what to do on failure.** Delete the three lines from `fail:` to `end fail` that you just added, and run `./amc check example/salon`. The message says that `fail: ... end fail` must follow directly. Put the lines back afterwards.

```
src/service/slot.am:34: 바로 뒤에 fail: ... end fail이 있어야 합니다
```

**Edit the generated Rust by hand.** Change any number in `generated/src/service/slot.rs` and run `./amc verify example/salon`. It reports that this file is different.

```
다름: src/service/slot.rs

불일치
```

`cargo test` fails too. This is how you find out when the `.am` you read and the Rust that runs no longer match. To undo it, delete `generated/src/service/slot.rs` and run `./amc build example/salon`.

## 8. Ask AI to do it

You edited the files above to see how it works, but .am was not made for developers to write code in directly. AI writes it, and people read and check it. [AGENTS.md](../AGENTS.md) at the top of the repository is the work guide for AI. It says which documents to read, what to write where, and in which order to check and build.

Open a coding AI such as Claude Code or Codex in this folder and say:

> Read AGENTS.md and add a rule to example/salon. A booking that starts within 24 hours cannot be canceled. Add tests too, and show me the changed .am when you are done.

The AI edits the `.am` and SQL, fixes them when `amc check` rejects them, and runs the build and the tests. **You only read the changed `.am` and SQL.**

## Start your own

1. Copy `example/salon` and rename it. Change `name` in `Cargo.toml` and `salon::` in the Rust files too.
2. Describe your business work to the AI and have it follow [AGENTS.md](../AGENTS.md).
3. For real use, replace `src/local.rs` with your own database and login. The SQL is written for MySQL.
4. Commit `generated/` to Git as well. This example leaves it out so that you can make it yourself. Write `* -text` in `.gitattributes` so that Git does not change the line endings.

For an example that also calls other modules and uses `unknown:` and an external library, see [example/rental](../example/rental).
