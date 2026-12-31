# .am 코드 블록 소개

[English](blocks.en.md) · [처음으로](../README.md) · [언어 명세](../SPEC.md)

.am(AI Markup)은 AI가 쓰고 사람이 읽고 확인하는 감사용 언어입니다. 몇 가지 블록으로만 이루어집니다. 블록마다 맡은 일이 하나이고, 여는 말과 닫는 말(`end 이름`)이 짝을 이룹니다. 이 글은 블록을 하나씩 보여 주고 무슨 일을 맡는지 설명합니다.

코드는 대부분 [대여 예제](../example/rental)에서 그대로 가져왔습니다. `type`, `def`의 `after commit:`, KV를 쓰는 `rust` 함수는 경비 신청 업무에서 가져왔습니다.

## 한눈에 보기

요청 하나는 이렇게 지나갑니다.

```
밖의 요청
  └─ router           어느 주소가 어느 업무를 부르는가
       └─ task        업무 하나. 저장하거나(commit) 되돌린다(rollback)
            ├─ def        업무 안의 계산과 규칙
            ├─ sql/       데이터를 읽고 쓰는 SQL
            ├─ request    다른 '원격' 시스템 호출
            └─ rust       외부 Rust 라이브러리
```

파일에 놓는 블록은 여섯 가지입니다.

| 블록 | 설명 | 대응하는 Rust | 두는 곳 |
|---|---|---|---|
| [`router`](#router-들어오는-문) | Web 프로젝트를 위해 URL을 기술하는 코드 블록 | `axum::Router` | `src/controller/` |
| [`task`](#task-업무-하나) | 업무 하나를 기술하는 코드 블록. 트랜잭션 하나로 실행 | `async fn`과 `commit`, `rollback` 처리 | `src/service/` |
| [`def`](#def-업무-안의-규칙) | 업무 안에서 불러 쓰는 함수 | `async fn` | `src/service/` |
| [`type`](#type-자료의-모양) | 자료의 항목과 자료형을 정하는 코드 블록 | `struct` | `src/model/` |
| [`request def`](#request-def-원격-시스템-호출) | 다른 '원격' 시스템을 호출하는 코드 블록 | `Gates::request` 호출과 응답을 담는 `struct` | `src/common/` |
| [`rust`](#rust-외부-라이브러리) | 외부 라이브러리를 쓰려고 Rust를 직접 적는 함수 | `fn`이나 `async fn`. 속은 적은 그대로 | `src/util/` |

그 안에 들어가는 블록은 다음과 같습니다.

| 블록 | 설명 | 대응하는 Rust |
|---|---|---|
| [`none:`](#none과-fail-없을-때와-실패했을-때) | 결과가 없을 때 할 일 | `match`의 `Ok(None)`. 쓰기는 바뀐 것이 0건일 때 |
| [`fail:`](#none과-fail-없을-때와-실패했을-때) | 실패했을 때 할 일 | `match`의 `Err` |
| [`unknown:`](#unknown-됐는지-모를-때) | 원격 시스템에서 처리됐는지 알 수 없을 때 할 일 | `match`의 `Err(GateError::Unknown)` |
| [`if`, `for`](#if와-for-조건과-반복) | 조건과 반복 | `if`, `for` |
| [`after commit:`, `after rollback:`](#after-commit과-after-rollback-끝난-뒤에-할-일) | 저장하거나 되돌린 뒤에 할 일 | `commit`이나 `rollback` 뒤에 부르는 별도의 `async fn` |

## `router`: 들어오는 문

**역할: Web 프로젝트를 위해 URL을 기술하는 코드 블록입니다. 어느 주소가 어느 업무를 부르는지, 로그인이 필요한지 정합니다.**

```python
router rentals:
    put "/rentals/{rental_id}/due" with login:
        input: map<days: number> = read body
        result: map = call rental.extend_rental(rental_id, input.days)
        return result
    end put
end router
```

읽는 법: `/rentals/{rental_id}/due`로 `put` 요청이 오면, 로그인한 사람에게만, 받은 `days`로 `extend_rental` 업무를 부르고 결과를 돌려줍니다.

- **문은 여기에만 있습니다.** `router`에 없는 `task`는 밖에서 부를 수 없으므로, 열린 곳을 보려면 이 블록만 읽으면 됩니다.
- **로그인 여부를 반드시 적습니다.** `with login`이나 `without login`이 없으면 `amc`가 거부합니다.
- **계산과 SQL은 둘 수 없습니다.** `task` 하나를 부르고 돌려주는 일만 합니다.

주소로 부르는 문은 `get`, `post`, `put`, `delete`입니다. 같은 앱의 다른 모듈이 부르는 문은 `module`로 적습니다.

```python
module "rental.check":
    input: map<rental_id: text> = read body
    result: map = call rental.check_rental(input.rental_id)
    return result
end module
```

## `task`: 업무 하나

**역할: 업무 하나를 기술하는 코드 블록이고, 트랜잭션 하나로 실행합니다. .am의 중심입니다.**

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

읽는 법: 1일보다 짧거나 14일보다 길면 거절합니다. 반납일을 계산해 바꿉니다. 바꿀 대여가 없으면 거절하고, SQL이 실패하면 되돌립니다. 모두 지나면 저장하고 결과를 돌려줍니다.

- **끝은 두 가지뿐입니다.** `commit 값`은 저장하고 끝내고, `rollback "CODE"`는 되돌리고 끝냅니다. 어느 쪽으로도 끝나지 않는 길이 있으면 `amc`가 거부합니다.
- **`login`과 `now`를 바로 씁니다.** `login`은 로그인한 사용자이고, `now`는 업무를 시작한 시각입니다.
- **위의 주석은 요구사항을 적는 자리입니다.** 만든 Rust에도 옮겨집니다. 주석이 코드와 맞는지는 `amc`가 확인하지 않습니다.

## `def`: 업무 안의 규칙

**역할: 업무 안에서 불러 쓰는 함수입니다. 계산과 판단을 떼어 이름을 붙입니다.**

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

`task`에서는 `call`로 부르고, 결과를 이름 붙인 변수에 받습니다.

```python
late_fee: number = call calc_late_fee(items, rental.due_at, now, discount)
```

- **`return 값`으로 끝납니다.** `def` 안에서 `rollback`하면 부른 `task` 전체를 되돌립니다.
- **필요한 값을 모두 받습니다.** `login`과 `now`를 안에서 쓸 수 없으므로, 무엇으로 계산하는지가 첫 줄에 드러납니다.
- **대문자 이름은 상수입니다.** 파일 맨 위에 모아 둡니다.

```python
DAILY_LATE_RATE: number = 0.10
MAX_LATE_FEE: number = 30000
```

## `if`와 `for`: 조건과 반복

**역할: 업무의 갈림길과 되풀이를 적습니다.** 위의 `calc_late_fee`에 둘 다 있습니다.

```python
for item in items:
    if item.is_free:
        continue
    end if
    fee: number = round_half_up(item.price * DAILY_LATE_RATE * late_days, 0)
    total = total + fee
end for
```

읽는 법: 품목을 하나씩 보면서 무료 품목은 건너뛰고, 나머지는 하루 10%의 연체료를 더합니다.

- `if`, `else if`, `else`는 `end if`로, `for`는 `end for`로 닫습니다.
- 반복문은 `for` 하나입니다. `while`은 없습니다.
- 괄호 안에 괄호를 넣지 않습니다. 중간 결과에 이름을 붙이므로 한 줄에서 한 가지만 읽으면 됩니다.

## `none:`과 `fail:`: 없을 때와 실패했을 때

**역할: 바깥을 부른 바로 아래에, 잘되지 않았을 때 할 일을 적습니다.**

```python
rental: map = read one sql.rentals.find_for_update(rental_id, login.user_id)
none:
    rollback "RENTAL_NOT_FOUND"
end none
fail:
    rollback "RENTAL_READ_FAILED"
end fail
```

읽는 법: 내 대여를 읽습니다. 없으면 "없는 대여"로 거절하고, 읽기에 실패하면 "읽기 실패"로 끝냅니다.

`none:`에서 끝내지 않고 기본값을 넣을 수도 있습니다. 할인이 없는 회원은 0으로 계산합니다.

```python
discount: number = read one sql.members.find_discount(login.user_id)
none:
    discount = 0
end none
fail:
    rollback "DISCOUNT_READ_FAILED"
end fail
```

| 문장 | 하는 일 | `none:` | `fail:` |
|---|---|---|---|
| `read one` | 한 건 읽기 | 필수 | 필수 |
| `read many` | 여러 건 읽기. 0건이면 빈 목록 | 쓰지 않음 | 필수 |
| `write` | 저장, 수정, 삭제 | 필수 (바뀐 것이 0건) | 필수 |
| `request` | 다른 '원격' 시스템 호출 | 선언에 `or none`이 있으면 필수 | 필수 |

**빠뜨릴 수 없습니다.** 필요한 블록이 없으면 변환되지 않습니다. `extend_rental`에서 `fail:`을 지우면 이렇게 나옵니다.

```
src/service/rental.am:112: 바로 뒤에 fail: ... end fail이 있어야 합니다
```

## `unknown:`: 됐는지 모를 때

**역할: 요청은 보냈는데 답을 받지 못한 경우를 실패와 따로 다룹니다.**

```python
invoice: map = request billing.invoice.create(rental_id, login.user_id, late_fee)
fail:
    rollback "INVOICE_FAILED"
end fail
unknown:
    rollback "INVOICE_UNKNOWN"
end unknown
```

읽는 법: 청구서 만들기를 부탁합니다. 만들지 않은 것이 확실하면 `INVOICE_FAILED`, 만들었는지 모르면 `INVOICE_UNKNOWN`으로 끝냅니다.

- 청구서, 결제, 메일처럼 되돌릴 수 없고 두 번 실행되면 곤란한 호출에만 씁니다. 선언에 `or unknown`이라고 적으면 이 블록이 필수가 됩니다.
- 중복을 막아 주지는 않습니다. 같은 요청을 거르는 일은 받는 쪽이 합니다.

## `after commit:`과 `after rollback:`: 끝난 뒤에 할 일

**역할: 결과가 정해진 다음의 뒷일을 적습니다. 여기서 실패해도 결과는 바뀌지 않습니다.**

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

읽는 법: 저장이 끝났으면 보관해 둔 값을 지우고, 되돌렸으면 기록을 남깁니다. 어느 쪽이 실패해도 넘어갑니다(`ignore`).

- `task`의 맨 끝에 둡니다. SQL은 쓸 수 없습니다.
- 저장됐는지 알 수 없으면 둘 다 실행하지 않습니다.
- `def`에도 `after commit:`을 둘 수 있습니다. 부른 `task`가 저장된 뒤에 실행되므로, 뒷일을 그 원인 옆에 둘 수 있습니다.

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

## `type`: 자료의 모양

**역할: 자료의 항목과 자료형을 정하는 코드 블록입니다. 여러 곳에 나오는 자료의 모양에 이름을 붙입니다.**

```python
# What a member gets back for a request that was sent
type Submitted:
    id: text
    status: text
    total: number
end type
```

- 한 건의 모양입니다. 여러 건은 쓰는 자리에서 `list<Submitted>`로 적습니다.
- 함수도 상속도 없습니다. 클래스가 아니라 항목의 목록입니다.
- 항목의 자료형은 `number`, `text`, `bool`, `datetime`과 이것들을 묶은 `map`, `list`입니다. NULL은 없습니다.

## `request def`: 원격 시스템 호출

**역할: 다른 '원격' 시스템을 호출하는 코드 블록입니다. 무엇을 보내고 무엇을 받는지 한 줄로 적습니다.**

```python
request def billing.invoice.create(rental_id: text, member_id: text, amount: number) -> map<invoice_id: text> or unknown
```

읽는 법: 청구 모듈의 `invoice.create`에 대여 번호, 회원 번호, 금액을 보내면 청구서 번호를 받습니다. 됐는지 모를 수 있습니다(`or unknown`).

닫는 말이 없는 한 줄짜리 선언입니다. 부르는 쪽은 앞의 `unknown:` 예에 있습니다. 이 파일만 읽으면 어떤 시스템에 기대고 있는지 알 수 있습니다.

## `rust`: 외부 라이브러리

**역할: 외부 라이브러리를 쓰려고 Rust를 직접 적는 함수입니다. .am으로 쓸 수 없는 기술적인 일을 짧게 감쌉니다. 업무 코드에는 이름만 보입니다.**

안에서 계산만 하는 함수는 `call`로 부릅니다.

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

밖에 다녀오는 함수는 `or fail`을 적고 `request`로 부릅니다. 선언의 `or none`, `or fail`, `or unknown`은 부르는 쪽의 `none:`, `fail:`, `unknown:`과 짝입니다.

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

- **기술만 담습니다.** 누구의 자료인지, 얼마까지인지, 실패하면 어떻게 할지 같은 업무 결정은 부르는 쪽에 둡니다.
- **짧을수록 좋습니다.** 길이 제한은 없지만, 업무 규칙은 `def`에 적습니다.
- **사람이 따로 검토합니다.** 속의 Rust는 `amc`가 확인하지 못하므로, 보증서의 `review_by_human`에 이름과 해시를 모아 둡니다.

## SQL 파일

**역할: 데이터를 읽고 쓰는 문장을 업무 코드와 따로 둡니다.** .am의 블록은 아니지만 함께 읽습니다.

```sql
-- name: change_due
-- in: rental_id text, member_id text, due_at datetime
UPDATE rentals
SET due_at = :due_at
WHERE id = :rental_id
    AND member_id = :member_id
    AND returned_at IS NULL;
```

- `sql.rentals.change_due(...)`는 `sql/rentals.sql`의 `change_due`를 부릅니다. 넘기는 값의 순서는 `-- in:`의 순서입니다.
- 문장을 코드에서 조립하지 않으므로, 실행되는 SQL만 모아 검토할 수 있습니다.
- 이 문장은 로그인한 회원의 대여이고 아직 반납하지 않았을 때만 바꿉니다. 이런 조건은 SQL에 있으니 `.am`과 함께 읽어야 합니다.

## 처음 읽는 순서

1. `src/controller/`에서 어떤 문이 열려 있는지 봅니다.
2. 그 문이 부르는 `task`를 위에서 아래로 읽습니다.
3. `call`이 나오면 그 `def`를, `sql.`이 나오면 그 SQL을 봅니다.
4. `rust` 함수가 있으면 Rust를 아는 사람이 그 부분만 검토합니다.

전체 규칙은 [언어 명세](../SPEC.md)에 있습니다.
