# .am and amc

.am is short for **A**I **M**arkup and is pronounced "dot A-M". `amc` is the converter that turns .am into Rust. This repository holds the language specification, a guide to the blocks, an example, and the `amc` executables.

**.am was not made for developers to write code in directly. It was made to be easy for AI to write, and it is a language for auditing that is good for people to read and check.**

[한국어](README.md) · [Technical documentation](https://www.projectroom.io/docs/am?lang=en)

> **This is preview v0.1.0.** The syntax may change. v0.1.0 is the number of this published bundle, and the converter inside it is `amc` 0.1.30.

## What it looks like

This task books an open time at a hair salon. There are some reserved words in it, but focus on the flow and see whether it reads well.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/reserve-dark.png">
  <img src="docs/reserve.png" width="811" alt="The .am code for booking a salon time. It checks the customer, then whether the time exists, has passed or is taken, and saves the booking.">
</picture>

The source is in [example/salon/src/service/slot.am](example/salon/src/service/slot.am).

- Anyone who is not an active member is refused.
- A time that does not exist, has already passed, or was taken by someone else is refused.
- If everything passes, the booking is saved. If the time turns out to be taken at the moment of saving, it is refused with `SLOT_TAKEN`.

## Why we made it

We wanted fewer moments where someone checks AI-written code by asking AI to explain it. So the source is text that is easy to read, and the code that runs is produced from it mechanically.

**.am is very effective when it is used only for core business logic.** It is not meant for writing a whole system.

| | Written in | Examples |
|---|---|---|
| Core business logic | .am | late fees, conditions for approval and refusal, saving and undoing |
| Everything else | existing languages and libraries | screens, connections to external libraries, performance-critical work |

## How it works

1. AI writes the requirement as `.am` and SQL files.
2. People read them and check that the business work is right. The aim is that anyone who knows at least one programming language can read it.
3. `amc` checks the rules and produces the Rust and a certificate. It does not use AI, and it rejects any expression it does not know instead of guessing.
4. The build checks that the Rust is exactly what the source produces. If the Rust was edited by hand, it stops.

The certificate says only that **the conversion matches**. Whether the business logic is right is checked by people reading it and by tests.

## The blocks at a glance

| Block | Description | Corresponding Rust |
|---|---|---|
| `router` | A code block that describes the URLs of a web project | `axum::Router` |
| `task` | A code block that describes one piece of business work. Runs as one transaction | `async fn` with `commit` and `rollback` handling |
| `def` | A function called from inside the work | `async fn` |
| `type` | A code block that sets the fields of data and their types | `struct` |
| `request def` | A code block that calls another, remote system | a `Gates::request` call and a `struct` for the answer |
| `rust` | A function written directly in Rust to use an external library | `fn` or `async fn`, with the body as written |
| `none:` | What to do when there is no result | `Ok(None)` in a `match`; for a write, 0 rows changed |
| `fail:` | What to do when it fails | `Err` in a `match` |
| `unknown:` | What to do when it is not known whether the remote system did it | `Err(GateError::Unknown)` in a `match` |
| `if` `for` | Conditions and repetition | `if`, `for` |
| `after commit:` `after rollback:` | Work to do after saving or undoing | a separate `async fn` called after `commit` or `rollback` |

[.am code blocks](docs/blocks.en.md) shows the code for each block and how to read it. For more, see the [technical documentation](https://www.projectroom.io/docs/am?lang=en).

## Try it

The [salon example](example/salon) runs the booking above on your own computer. You only need Git and Rust. The commands below are for a Mac with Apple Silicon.

```sh
git clone https://github.com/projectroom-platform/amc.git
cd amc
cp bin/macos/amc-macos-arm64 amc && chmod +x amc

./amc check example/salon      # 1. check the rules
./amc build example/salon      # 2. turn it into Rust
cd example/salon/generated
cargo run                      # 3. compile and run: http://localhost:3000
```

**[Start here, step by step](docs/start.en.md)** covers other computers, adding a business rule, and asking AI to do it.

- **Asking AI:** AI has never learned .am, so the specification alone is not enough. [AGENTS.md](AGENTS.md) gives it the order of work and the rules that are easy to get wrong. Open your AI in this repository and start with "Read AGENTS.md".
- **Mac:** the executables are not signed with Apple yet, so macOS may block one downloaded in a browser. Use `git clone`, or run `xattr -d com.apple.quarantine amc` once.
- **Windows:** it needs 64-bit Windows 10 or later. The executable is not signed, so opening it in Explorer may show a warning. Run it in PowerShell or Command Prompt.
- **Checking the files:** run `sha256sum -c SHA256SUMS` in `bin/` (`shasum -a 256 -c SHA256SUMS` on macOS).

The generated Rust reaches the DB, the login and other modules only through fixed connection points (`Gates` and `Host`). The salon example connects them to [a local database and three customers](example/salon/src/local.rs). To run it for real, replace this file with your own database and login, or use Projectroom, where the connections are ready.

## Using it on Projectroom

[Projectroom](https://www.projectroom.io) is the first commercial platform to officially adopt .am. You can create, build and deploy .am modules there, with the DB, login and KV connections provided. The [technical documentation](https://www.projectroom.io/docs/am?lang=en) explains how.

## You can always leave for Rust

`generated/` is a complete Rust project by itself. If .am cannot take you further, you can move the whole module to Rust.

1. Take the contents of `generated/` as the new source and leave out the `.am` files.
2. Remove `certificate.json`, `am_map.json` and `tests/am_certificate.rs`. If they stay, the tests fail once you edit the Rust.

Moved this way, the rental example passes all 34 business tests without a change to the Rust. After the move, the comparison with the certificate ends, and there is no automatic way back to .am. Move the whole module, not a single file.

## What does not work yet

- The executables for macOS and Windows are not signed.
- Messages from `amc` are in Korean only.
- A list cannot be passed to `IN (...)` in SQL, and `read many` has no limit on the number of records.
- Whether the values in `-- out:` match the actual columns is not checked in advance.
- SQL is based on MySQL, and date calculations use Korean time.
- We have not measured the size of the effect yet.

## Files

```
README.md, README.en.md            this page
docs/blocks.md, blocks.en.md       the code blocks
docs/start.md, start.en.md         start here, step by step
AGENTS.md, CLAUDE.md               work guide for AI
SPEC.md, SPEC.en.md                Language Specification 0.1 (the English version is the original)
example/salon/                     the salon example; runs on your computer
example/rental/                    the rental example; more syntax; generated/ is the Rust made by amc
bin/linux/, macos/, windows/       amc 0.1.30 executables and third-party notices
bin/SHA256SUMS                     hashes of the executables
LICENSE                            amc License Terms (Korean, English)
```

Files with `.en` in the name are in English. The others are in Korean.

## License

`amc` is free to use, but it is not open source, and its source code is not in this repository.

- **You may:** use it free of charge for personal or business purposes, and install and copy it on your own computers and build servers.
- **You may not, without written permission:** modify `amc`, create other programs based on it, or distribute, sell, rent or lend it to third parties.
- **Your code is yours.** The .am you give to `amc`, and the Rust, test code and certificates it produces, belong to the code owner. You may also freely modify and use the examples in this repository and the common code in the output as part of your output.
- **Third-party open source:** the open source software inside the executables is under its own licenses. The full texts are in `THIRD-PARTY-NOTICES` beside each executable.

[LICENSE](LICENSE) takes precedence over this summary. © 2026 CloudQuest Inc.
