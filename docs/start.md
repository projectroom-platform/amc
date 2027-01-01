# 처음부터 따라 하기

[English](start.en.md) · [처음으로](../README.md) · [코드 블록 소개](blocks.md) · [언어 명세](../SPEC.md)

미용실 예약 프로그램을 받아서 Rust로 바꾸고, 내 컴퓨터에서 실행합니다. 그다음 업무 규칙을 하나 더하고, 마지막에는 AI에게 시켜 봅니다. DB나 계정은 따로 필요 없습니다.

```
.am과 SQL  ──amc check──▶  규칙 통과  ──amc build──▶  Rust (generated/)  ──cargo run──▶  실행
```

## 준비

- **Git**과 **Rust**(1.100에서 확인)가 필요합니다. Rust는 [rustup.rs](https://rustup.rs)의 안내대로 설치합니다. Mac은 Xcode 명령줄 도구, Windows는 Visual Studio C++ 빌드 도구, Linux는 C 컴파일러(`gcc` 등)도 필요합니다.
- `amc`는 이 저장소에 들어 있어 설치하지 않습니다.

## 1. 받기

```sh
git clone https://github.com/projectroom-platform/amc.git
cd amc
```

내 컴퓨터에 맞는 실행 파일을 `amc`라는 이름으로 복사합니다. 아래에서 맞는 한 줄만 실행하세요.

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

Windows에서는 PowerShell에서 `copy bin\windows\amc-windows-amd64.exe amc.exe`를 실행하고, 이 글의 `./amc`를 `.\amc`로 바꿔 읽으면 됩니다. 결과를 파일로 저장할 때 한글이 깨지면 먼저 `[Console]::OutputEncoding = [Text.Encoding]::UTF8`을 실행하세요.

## 2. 읽기

프로그램은 [example/salon](../example/salon)에 있습니다. 실행하기 전에 예약 업무를 먼저 읽어 보세요.

| 파일 | 내용 | 쓴 언어 |
|---|---|---|
| [src/controller/slot.am](../example/salon/src/controller/slot.am) | 열린 문 세 개: 목록, 예약, 취소 | .am |
| [src/service/slot.am](../example/salon/src/service/slot.am) | 업무 규칙 | .am |
| [src/model/slot.am](../example/salon/src/model/slot.am) | 자료의 모양 | .am |
| [sql/slots.sql](../example/salon/sql/slots.sql) | 읽고 쓰는 SQL | SQL |
| [src/main.rs](../example/salon/src/main.rs), [src/local.rs](../example/salon/src/local.rs) | 웹 서버, 로컬 DB와 손님 연결 | Rust |
| [src/page.html](../example/salon/src/page.html) | 화면 | HTML |

업무 규칙만 .am이고 나머지는 평범한 Rust와 HTML입니다.

## 3. 검사하기

```sh
./amc check example/salon
```

`통과`와 함께 밖에서 부를 수 있는 문이 모두 나옵니다.

```
통과

열린 곳
  GET    /slots  (로그인 필요)  slot.list_slots
  POST   /slots/{slot_id}/reserve  (로그인 필요)  slot.reserve
  POST   /slots/{slot_id}/cancel  (로그인 필요)  slot.cancel
```

그 아래의 "사람이 확인할 것"에 예약 주소가 나옵니다. 내 자료인지 확인하는 조건을 찾지 못했다는 뜻입니다. 빈 시간은 누구나 예약할 수 있어야 하므로 여기서는 맞습니다.

## 4. Rust로 바꾸기

```sh
./amc build example/salon
```

`example/salon/generated/`에 Rust 프로젝트와 보증서(`certificate.json`)가 생깁니다. [slot.am](../example/salon/src/service/slot.am)과 `generated/src/service/slot.rs`를 나란히 열어 보면, Rust의 주석에 `.am`의 줄 번호가 적혀 있습니다.

## 5. 컴파일하고 실행하기

```sh
cd example/salon/generated
cargo test
cargo run
```

처음에는 라이브러리를 받느라 시간이 걸립니다. 시험 5개가 통과합니다. 쓰지 않는 변수(`gates`, `args`)에 대한 경고 2개는 괜찮습니다.

브라우저에서 <http://localhost:3000>을 엽니다.

![미용실 예약 화면](salon.png)

- **Mina**로 한 시간을 예약하고, **Junho**로 바꿔 같은 시간을 눌러 보세요. `409 {"code":"SLOT_TAKEN"}`이 나옵니다.
- **Sora**는 정지된 손님이라 `AUTH_FORBIDDEN`이 나옵니다.
- 터미널에는 어느 규칙에서 거절됐는지 `.am`의 줄 번호로 나옵니다.

```
  slot.reserve rolled back: SLOT_TAKEN at slot.am:30
```

끝내려면 터미널에서 Ctrl+C를 누르고, `cd ../../..`로 저장소의 맨 위로 돌아옵니다.

## 6. 규칙 하나 더하기

지금은 한 손님이 모든 시간을 다 잡을 수 있습니다. **"한 손님은 예약을 2개까지만"** 이라는 규칙을 넣어 봅니다.

`example/salon/sql/slots.sql`의 맨 아래에 더합니다.

```sql
-- name: count_mine
-- in: customer_id text, from_time datetime
-- out: count number
SELECT COUNT(*) AS count
FROM slots
WHERE booked_user_id = :customer_id
    AND starts_at > :from_time;
```

`example/salon/src/service/slot.am`의 맨 위, `DAYS_SHOWN` 아래에 더합니다.

```python
MAX_BOOKINGS: number = 2
```

같은 파일의 `reserve`에서 `booked: number = write`로 시작하는 줄 바로 위에 더합니다.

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

저장하고 다시 바꾼 뒤 실행합니다.

```sh
./amc build example/salon
cd example/salon/generated
cargo run
```

Mina로 세 번째 시간을 누르면 `TOO_MANY_BOOKINGS`가 나옵니다. 앞에서 해 둔 예약도 개수에 들어갑니다. 처음부터 다시 하려면 `generated/target/salon.db`를 지우고 실행합니다.

## 7. 일부러 틀려 보기

저장소의 맨 위로 돌아와(`cd ../../..`) 두 가지를 해 봅니다.

**실패했을 때 할 일을 빠뜨리기.** 방금 넣은 `fail:`부터 `end fail`까지 세 줄을 지우고 `./amc check example/salon`을 실행합니다. 확인했으면 되돌려 놓으세요.

```
src/service/slot.am:34: 바로 뒤에 fail: ... end fail이 있어야 합니다
```

**만든 Rust를 손으로 고치기.** `generated/src/service/slot.rs`에서 아무 숫자나 바꾸고 `./amc verify example/salon`을 실행합니다.

```
다름: src/service/slot.rs

불일치
```

`cargo test`도 실패합니다. 읽은 `.am`과 실행되는 Rust가 어긋나면 이렇게 드러납니다. 되돌리려면 `generated/src/service/slot.rs`를 지우고 `./amc build example/salon`을 실행합니다.

## 8. AI에게 시켜 보기

위에서는 원리를 보려고 직접 고쳤지만, .am은 개발자가 직접 코드를 작성하기 위해 만들어진 언어가 아닙니다. AI가 쓰고, 사람은 읽고 확인합니다. 저장소의 맨 위에 있는 [AGENTS.md](../AGENTS.md)는 AI가 읽는 작업 안내입니다. 어떤 문서를 읽고, 어디에 무엇을 쓰고, 어떤 순서로 검사하고 빌드하는지 적혀 있습니다.

이 폴더에서 Claude Code나 Codex 같은 코딩 AI를 열고 이렇게 말해 보세요.

> AGENTS.md를 읽고, example/salon에 규칙을 하나 더해 줘. 시작하기 24시간 안쪽으로 남은 예약은 취소할 수 없어. 시험도 더하고, 다 되면 바뀐 .am을 보여 줘.

AI는 `.am`과 SQL을 고치고, `amc check`가 거부하면 메시지를 보고 다시 고치고, 빌드와 시험까지 돌립니다. **사람은 바뀐 `.am`과 SQL만 읽으면 됩니다.**

## 내 업무로 시작하기

1. `example/salon`을 복사해 이름을 바꿉니다. `Cargo.toml`의 `name`과 Rust 파일의 `salon::`도 함께 바꿉니다.
2. AI에게 업무를 설명하고 [AGENTS.md](../AGENTS.md)대로 작업하게 합니다.
3. 실제로 운영할 때는 `src/local.rs`를 내 DB와 로그인으로 바꿉니다. SQL은 MySQL 기준입니다.
4. `generated/`도 Git에 함께 커밋합니다. 이 예제는 직접 만들어 보도록 빼 두었습니다. Git이 줄바꿈을 바꾸지 않게 `.gitattributes`에 `* -text`를 적으세요.

다른 모듈 부르기, `unknown:`, 외부 라이브러리까지 쓰는 예는 [example/rental](../example/rental)에 있습니다.
