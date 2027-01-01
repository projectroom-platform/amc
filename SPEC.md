# .am (닷 에이엠) 언어명세 0.1

[English](SPEC.en.md) · [소개](README.md) · [블록 하나씩 보기](docs/blocks.md)

> 원본은 영문판 [SPEC.en.md](SPEC.en.md)입니다. 두 글이 다르면 영문판을 따릅니다.

.am(AI Markup)은 개발자가 직접 코드를 작성하기 위해 만들어진 언어가 아니라, AI가 쓰고 사람이 읽고 확인하는 감사용 업무 언어입니다. 변환기 `amc`가 AI 없이 Rust로 바꿉니다. 이 문서는 `amc 0.1.30`가 실제로 검사하는 규칙을 적은 것입니다. 여기에 없는 문법은 거부됩니다.

## 1. 원칙

- 스크립트는 AI가 쓰고 사람은 읽기만 합니다. 쓰기 편함보다 읽기 쉬움이 먼저입니다.
- 뜻은 글자로 적습니다. 생략으로 뜻을 만들지 않습니다.
- 뜻이 다르면 모양도 다릅니다.
- `.am`의 한 문장은 정해진 Rust 모양 하나로만 바뀝니다.

## 2. 파일과 폴더

| 위치 | 담는 것 |
| --- | --- |
| `src/controller/*.am` | 밖에서 `task`를 부르는 문을 적은 `router` |
| `src/service/*.am` | 상수, `task`, `def` |
| `src/model/*.am` | 이름 붙인 자료형 `type` |
| `src/common/*.am` | 다른 모듈의 입출력을 적은 `request def` |
| `src/util/*.am` | 외부 라이브러리를 감싼 `rust` 함수 |
| `sql/*.sql` | 이름이 붙은 완전한 SQL 문장 |
| `tests/` | 직접 쓴 시험 |

`src/`, `sql/`, `tests/`는 나란히 둡니다. `src/` 안의 다른 위치에 있는 `.am`과 SQL 파일은 거부합니다. 직접 쓴 Rust 파일은 그대로 복사합니다. `test/`처럼 코드가 있는데 읽지 않는 폴더가 옆에 있으면 `amc check`와 `amc build`가 알려 줍니다(`--json`에서는 `not_read`). 막지는 않습니다.

`amc`는 `src/controller`의 `.am` 파일에 적힌 주소만 엽니다. 컨트롤러를 Rust로 직접 썼다면 그 라우터를 앱의 라우터에 직접 합쳐야 합니다. 합치지 않으면 그 주소만 404가 되고, 다른 오류는 나지 않습니다. `src/controller`에 다른 Rust가 쓰지 않는 Rust 파일이 있으면 `amc check`와 `amc build`가 알려 줍니다(`--json`에서는 `not_opened`). 막지는 않습니다. 놓치는 경우도 있으므로, 알림이 없다고 주소가 모두 열렸다는 뜻은 아닙니다.

## 3. 읽는 법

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

- 들여쓰기는 공백 4칸이고, 블록은 `end 이름`으로 닫습니다. 둘 다 맞아야 합니다.
- 주석은 `#`로 시작하는 한 줄 전체로만 씁니다. `task`나 `def` 바로 위의 주석은 Rust 주석으로 옮겨집니다. 주석의 내용은 보증하지 않습니다.
- 이름은 소문자, 숫자, `_`로 씁니다. 상수만 모두 대문자이고 파일 맨 위에 둡니다. 이름 붙인 자료형은 `Submitted`처럼 첫 글자를 대문자로 씁니다.
- 같은 이름을 다시 만들 수 없고, 받은 값, 상수, `for` 변수는 바꿀 수 없습니다.

## 4. task와 def

| | `task` | `def` |
| --- | --- | --- |
| 뜻 | 밖에서 부르는 업무 하나, 트랜잭션 하나 | 안에서만 부르는 함수 |
| 끝내는 법 | `commit 값` 또는 `rollback "CODE"` | `return 값` 또는 `rollback "CODE"` |
| 부르는 법 | `router`에서만 부름 | `x: number = call name(...)` |

- 둘 다 반드시 값을 돌려줍니다. 끝나지 않는 길이 하나라도 있으면 거부합니다.
- 다른 파일의 `def`는 `call 파일.이름(...)`으로 부릅니다. 자기 자신을 부르는 재귀는 없습니다.
- `def` 안의 `rollback`은 그 `def`를 부른 `task` 전체를 되돌립니다.
- `task`가 돌려주는 `map`의 항목은 `commit`한 값으로 정해집니다. `commit`이 여러 개면 모양이 같아야 합니다.

### login과 now

`task` 안에서는 두 말을 선언하거나 받지 않고 바로 씁니다. 변수 이름으로는 쓸 수 없습니다.

| 말 | 뜻 |
| --- | --- |
| `login` | 로그인한 사용자. `login.user_id`, `session_id`, `email`, `email_verified`, `display_name`, `status`, `role` |
| `now` | 서버의 지금 시각. `task`를 시작할 때 한 번 정해지고 끝날 때까지 같습니다 |

- `def`에서는 쓸 수 없습니다. 필요한 값을 받아서 씁니다.
- `login`을 쓰는 `task`는 `with login`인 주소로만 열 수 있습니다.
- 로그인했다는 것과 그 자료의 주인이라는 것은 다릅니다. 주인만 볼 수 있는 자료는 `login.user_id`를 SQL에 넘겨 함께 찾습니다.

### 끝난 뒤

`after commit:`과 `after rollback:`은 `task`의 맨 끝에 이 순서로 둡니다. 필요한 것만 씁니다.

| 결과 | 실행되는 것 |
| --- | --- |
| commit 성공 | `after commit` |
| `rollback`, 계산 실패, commit 실패 | `after rollback` |
| commit 결과를 알 수 없음 | 둘 다 실행하지 않고 "미확정"으로 끝남 |

- 안에서는 `request`와 `rust.` 호출만 되고, SQL, `def`, `commit`, `rollback`은 쓸 수 없습니다.
- 여기서 난 실패는 결과를 바꾸지 않으므로 `fail:`에는 `ignore`만 씁니다.
- 받은 값과 상수를 쓸 수 있습니다. `after commit`에서는 `task` 본문의 변수도 쓸 수 있고, 값은 `commit`할 때의 것입니다. `task`의 맨 바깥에서 만들어 모든 `commit`에서 값이 있는 변수여야 합니다. 여기서는 바꿀 수 없습니다.

`def`에도 `after commit:`을 둘 수 있습니다. `return` 뒤, `def`의 맨 끝에 씁니다. 할 일이 생기는 곳에 그 뒤처리를 함께 적기 위한 것입니다.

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

- `def`가 끝날 때가 아니라 **부른 `task`가 commit된 뒤에** 실행됩니다. `task`가 `rollback`으로 끝나거나 미확정이면 실행되지 않습니다.
- 여러 번 부르면 부른 만큼 실행됩니다. 순서는 `def`가 끝난 순서이고, `task` 자신의 `after commit`이 마지막입니다. 하나가 실패해도 다음 것은 실행됩니다.
- 쓸 수 있는 것은 `task`의 `after commit`과 같고, 본문의 변수는 모든 `return`에서 값이 있어야 합니다. `login`과 `now`는 `def`이므로 쓸 수 없습니다.
- `after rollback:`은 `task`에만 둡니다.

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

`router`에 적지 않은 `task`는 밖에서 부를 수 없습니다. 여러 파일의 `router`는 라우터 하나로 합쳐집니다.

| 문 | 부르는 쪽 | 로그인 |
| --- | --- | --- |
| `get`, `post`, `put`, `delete` | 화면이나 외부 | `with login` 또는 `without login`을 반드시 적음 |
| `module "이름"` | 같은 앱의 다른 모듈 | 적지 않음 |

- 문 하나는 필요하면 `read body`로 받고, `task` 하나를 `call`하고, 그 결과를 `return`합니다. 계산, `if`, SQL은 둘 수 없습니다.
- 주소의 `{이름}`은 `text`입니다. 겹치는 주소와 이름은 파일이 달라도 거부합니다.
- `get`은 값을 바꾸는 `task`를 부를 수 없습니다.
- `read body`는 함께 온 값을 받습니다. `post`, `put`, `module`에서만 쓰고 항목을 모두 적습니다. 모양이 다르면 `task`를 부르지 않고 `JSON_INVALID`로 거절합니다. 적지 않은 항목은 버립니다.
- `read body`의 `datetime`에는 시간대가 있어야 합니다(`2026-12-20T10:00:00+09:00`). 날짜만 있으면 한국의 그 날짜입니다.
- JSON의 이름은 `rentalId`, 스크립트의 이름은 `rental_id`입니다. `amc`가 바꿉니다.
- `module`의 이름은 `"rental.check"`나 `"invoice.markPaid"`처럼 두 마디로, 부르는 쪽이 쓰는 그대로 적습니다.

| `task`의 결과 | 주소로 불렀을 때 | `module`로 불렀을 때 |
| --- | --- | --- |
| commit | 200과 결과 | 결과 |
| 업무상 거절: 그냥 쓴 `rollback "CODE"` | 409와 `{"code": "CODE"}` | 오류 `CODE` |
| 없는 자료: `read one`이나 `request`의 `none:` 안에서 `rollback` | 404 | 오류 `CODE` |
| 장애: `fail:` 안에서 `rollback`, commit 실패 | 503 | 오류 `CODE`, `COMMIT_FAILED` |
| 바깥 일이 됐는지 모름: `unknown:` 안에서 `rollback` | 504 | 오류 `CODE` (다른 모듈에는 `OUTCOME_UNKNOWN`) |
| 계산 실패 | 500과 `CALC_ERROR` | 오류 `CALC_ERROR` |
| 미확정 | 504와 `OUTCOME_UNKNOWN` | 오류 `OUTCOME_UNKNOWN` |

`amc check`는 받은 값을 SQL에 넘기는 주소 가운데 로그인한 사용자의 자료인지 확인하는 모양을 찾지 못한 것을 "사람이 확인할 것"으로 보여 줍니다. 막지는 않습니다. 아래 모양만 확인으로 치고, 나머지는 맞게 쓴 것이라도 모두 보여 줍니다.

| 확인으로 치는 모양 | 예 |
| --- | --- |
| 맨 바깥 `WHERE`의 `AND` 항목 하나가 정확히 `컬럼 = 값`. 그 컬럼은 읽거나 바꾸는 표의 것 | `AND member_id = :member_id` |
| 한 줄을 넣는 `INSERT ... VALUES`가 그 값을 그대로 저장. 함께 저장하는 받은 `..._id`도 모두 확인된 것 | `VALUES (:rental_id, :member_id)` |
| `read one` 뒤에 `login.user_id`와 다르면 `rollback`하는 `if`. 그 사이에 `commit`, `request`, `call`이 없어야 함 | `if rental.member_id != login.user_id:` |
| 위 방법으로 내 것임이 확인된 `id`를 같은 표를 가리키는 컬럼에 다시 씀. `rentals`의 번호는 `rentals.id`나 `rental_id`에만 | `read many sql.rentals.find_items(rental_id)` |

- 여러 표를 읽을 때는 모든 표가 `rental_items.rental_id = rentals.id`처럼 번호로 내 표와 이어져야 합니다. 같은 표를 두 번 읽거나 다르게 이어지면 확인으로 치지 않습니다.
- 내 것이라는 뜻은 번호를 가진 표에서 그 번호를 가리키는 표로만 넘어갑니다. 내 대여의 항목은 내 것이지만, 내 찜이 가리키는 대여는 남의 것일 수 있어 `r.id = :rental_id AND f.member_id = :member_id`로 대여를 읽으면 보여 줍니다.
- `COUNT(*)` 같은 집계는 맞는 행이 없어도 한 줄이 나와 `none:`으로 가지 않으므로, 번호를 확인한 것으로 치지 않습니다.
- 맞게 써도 보여 주는 것: 여러 표를 바꾸는 SQL, `WITH`, 연결된 `EXISTS`와 `IN`, `<=>`, `INSERT ... SET`, `ON DUPLICATE KEY UPDATE`.
- 알려진 한계: 내 행에서 읽은 다른 사람의 번호(`rental.friend_id`)로 조회하는 것과, 남에게 넘긴 뒤 같은 번호로 다시 바꾸는 것은 보여 주지 못합니다.
- 알려진 한계: 내 찜 번호로 골라 매장(`shops`)을 읽을 때, 매장의 주인 컬럼이 `owner_id`처럼 찜의 `member_id`와 이름이 다르면 보여 주지 못합니다.
- 목록에 없다고 안전하다는 뜻이 아닙니다. 컬럼이 정말 주인을 뜻하는지는 사람이 읽어야 합니다. 받은 값 없이 모두를 조회하는 주소, `module`, `request`로 가져온 자료는 보지 않습니다.
- 보증서에는 주소마다 `owner_check_not_found`, `task`마다 `login.user_id`를 쓰는 SQL이 `sql_by_user`로 남습니다.

`rollback` 코드는 `MODULE_`로 시작할 수 없습니다. 플랫폼이 쓰는 이름입니다.

## 6. 자료형

| 자료형 | 뜻 |
| --- | --- |
| `number` | 십진수. 유효숫자 28자리까지 정확하고, 넘는 곱셈과 나눗셈의 결과는 반올림됩니다 |
| `text`, `bool`, `datetime` | 글자, 참거짓, 날짜와 시각 |
| `map<이름: 자료형, ...>` | 항목이 정해진 묶음 하나 |
| `list<이름: 자료형, ...>` | 같은 모양의 `map` 여러 개 |

- 변수에는 `map`, `list`만 적어도 됩니다. `def`가 받고 돌려주는 값과 빈 목록에는 `< >` 안에 항목을 적습니다.
- 필요한 항목이 모두 있으면 항목이 더 많은 값도 넘길 수 있습니다.
- NULL은 없습니다. SQL에서 없애고 가져옵니다.

### 이름 붙인 자료형

여러 곳에 나오는 긴 모양에는 `src/model/*.am`에서 이름을 붙입니다.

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

- `type`은 한 건의 모양입니다. 항목을 한 줄에 하나씩 적고 `end type`으로 닫습니다. 함수나 상속은 없습니다.
- 여러 건은 쓰는 자리에서 `list<이름>`으로 적습니다. 리스트형 `type`은 없고, `type 이름 = ...`도 거부합니다.
- `import` 없이 모든 `.am` 파일에서 자료형 자리에 씁니다. 항목은 모두 적고, 다른 이름을 안에 쓸 수 있습니다. 자기 자신은 가리킬 수 없습니다.
- 줄여 쓰는 이름일 뿐입니다. `Submitted`와 `map<id: text, status: text, total: number>`는 같은 자료형입니다.
- 한 번만 나오는 짧은 모양에는 붙이지 않습니다. 읽는 사람이 찾아가야 할 곳이 늘어납니다.

## 7. 문장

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

- 연산자는 `+ - * /`, `== != < <= > >=`, `and or not`입니다. `+`는 숫자에만 씁니다.
- 괄호 안에 괄호를 쓰지 않습니다. 중간 값을 변수로 받습니다. 부르는 값에 `date_text(now)`를 바로 넣을 수 없습니다.
- `map`과 `list`는 먼저 변수로 만듭니다. `{...}`와 `[...]`는 `=`의 오른쪽에만 쓰고, `commit`, `return`과 부르는 값에는 그 변수를 적습니다.
- `call`, `read`, `write`, `request`의 결과는 언제나 자료형을 적은 새 변수로 받습니다. 이미 있는 변수를 바꾸려면 새 변수로 받은 뒤 다음 줄에서 옮겨 담습니다.

```python
day: text = date_text(now)
found: map = read one sql.plans.find(day)
...
limit = found.limit
result: map = {"limit": limit}
return result
```

- 0으로 나누기처럼 계산이 안 되면 `rollback "CALC_ERROR"`로 끝납니다.
- `while`, `break`, `try`, `import`, 클래스, 오버로딩은 없습니다.

## 8. 바깥 호출

| 문장 | 받는 것 | `none:` (없음) | `fail:` (실패) |
| --- | --- | --- | --- |
| `read one sql.파일.이름(...)` | `map` 하나, 항목이 하나면 값 하나도 됨 | 필수 | 필수 |
| `read many sql.파일.이름(...)` | `list`, 0건이면 빈 목록 | 쓰지 않음 | 필수 |
| `write sql.파일.이름(...)` | 바뀐 건수 `number` | 필수 | 필수 |
| `request 대상.이름(...)` | `request def`나 `or fail`이 있는 `rust` 함수에 적은 자료형 | `or none`이 있으면 필수, 없으면 쓰지 않음 | 필수. `or unknown`이 있으면 `unknown:`도 필수 |

- `none:`은 `rollback` 등으로 끝내거나, 받을 변수에 기본값을 넣습니다.
- SQL의 `fail:`은 `rollback` 등으로 끝냅니다. `request`의 `fail:`은 받을 변수에 기본값을 넣고 계속할 수도 있습니다. 이때도 실패는 원본의 줄과 함께 로그에 남습니다.
- `task` 하나는 트랜잭션 하나입니다. 실제로는 첫 SQL에서 열리고 `commit`이나 `rollback`에서 닫힙니다. 여는 데 실패하면 그 SQL의 `fail:`로 갑니다. 첫 SQL보다 위에 적은 `request`는 DB 상태와 상관없이 이미 실행된 뒤입니다.
- 트랜잭션을 여는 `task`에서 첫 SQL 뒤, `commit` 전의 `request`는 답을 기다리는 동안 DB 연결 하나를 잡습니다. 막지는 않고 `amc check`가 목록으로 보여 줍니다. 보증서의 `request_before_commit`에는 `commit` 전의 `request`가 모두 남습니다.
- 조회만 하는 것이 분명한 `task`는 트랜잭션을 시작하지 않습니다. 바꾸는 SQL, 줄을 잠그는 조회(`FOR UPDATE` 등), `amc`가 모르는 함수를 부르는 조회가 하나라도 있으면 시작합니다. 시작하지 않을 때 조회끼리는 서로 다른 시점의 자료를 볼 수 있습니다. 한 시점의 자료가 꼭 필요하면 SQL 하나로 읽습니다. 부르는 `def`까지 보고 정하며, 보증서에 `transaction`으로 남습니다.
- `read one`에 두 건 이상 오거나 결과가 선언한 자료형과 다르면 `fail:`입니다.

```python
discount: number = read one sql.members.find_discount(member_id)
none:
    discount = 0
end none
fail:
    rollback "DISCOUNT_READ_FAILED"
end fail
```

`none:`과 `fail:` 안에서 다른 곳을 다시 읽어도 됩니다. 0이나 표시용 변수를 먼저 넣어 둘 필요가 없고, 그 안의 `none:`에서 거절하면 똑같이 "없는 자료"가 됩니다.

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

### 답을 받지 못한 호출: `unknown:`

부탁은 보냈는데 답을 받지 못하면, 상대가 했는지 안 했는지 알 수 없습니다. 선언에 `or unknown`을 적으면 부르는 쪽이 이 경우를 `fail:`과 따로 적습니다.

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

| 블록 | 뜻 |
| --- | --- |
| `none:` | 답이 왔고, 없다고 합니다 |
| `fail:` | 하지 않은 것이 확실합니다 |
| `unknown:` | 답을 받지 못했거나 읽을 수 없어 모릅니다 |

- **두 질문이 모두 "그렇다"일 때만 붙입니다.** (1) `rollback`으로 되돌릴 수 없는 곳의 무언가를 바꾸는가? (2) 두 번 실행되면 곤란한가? 청구서 만들기, 결제, 메일 보내기가 그렇습니다. 조회, 같은 값으로 덮어쓰는 저장, 삭제에는 붙이지 않습니다.
- SQL에는 쓰지 않습니다. `commit` 전이면 `rollback`으로 함께 취소되고, `commit`의 답을 받지 못한 것은 이미 "미확정"으로 끝납니다.
- `request def`와 `rust` 함수에 모두 씁니다. `rust` 함수에서는 `or none or fail or unknown`의 차례로 적고, 블록도 `none:`, `fail:`, `unknown:`의 차례입니다.
- `unknown:`은 `fail:`처럼 `rollback` 등으로 끝내거나 값을 넣습니다. `after` 안에서는 `ignore`만 씁니다.
- 그 안의 `rollback`은 주소로 부르면 504, 다른 모듈에는 `OUTCOME_UNKNOWN`으로 나갑니다. 적은 코드는 로그에 남습니다. 부른 쪽도 `.am`이고 `or unknown`이라고 적었으면 그쪽의 `unknown:`으로 이어집니다.
- 어떤 오류 코드가 "확실한 실패"인지는 `src/common/gates.rs`가 정합니다. 분명하지 않은 코드는 모두 `unknown:`입니다.
- 중복을 막아 주지는 않습니다. 같은 부탁이 두 번 와도 한 번만 하는 것은 상대가 `rental_id` 같은 값으로 걸러야 합니다.
- `or unknown`이 없는 호출은 답을 받지 못해도 `fail:`로 갑니다. 보증서의 `no_answer_is_fail`에 그런 호출의 이름이 남으므로, 읽는 사람은 여기에 두 번 실행되면 곤란한 것이 없는지 봅니다.

### SQL 파일

```sql
-- name: mark_returned
-- in: rental_id text, returned_at datetime
UPDATE rentals
SET returned_at = :returned_at
WHERE id = :rental_id
    AND returned_at IS NULL;
```

- 이름 하나에 문장 하나입니다. `SELECT`(또는 `WITH`), `INSERT`, `UPDATE`, `DELETE`, `REPLACE`만 됩니다.
- `-- in:`에는 받는 값을, 조회의 `-- out:`에는 돌려주는 값을 `이름 자료형`으로 적습니다. 호출하는 값의 순서는 `-- in:`의 순서입니다.
- `-- in:`의 이름과 문장 안의 `:이름`은 정확히 같아야 합니다. `-- out:`이 실제 컬럼과 맞는지는 0.1에서 미리 검사하지 않습니다.
- DB의 시각은 UTC로 읽고 씁니다. 날짜만 있는 `DATE` 값은 한국의 그 날짜로 읽고, 저장할 때는 `date_text`로 바꾼 `text`를 넘깁니다.
- `IN (...)`에 목록을 넘기는 것은 아직 안 됩니다.

### 다른 모듈

```python
request def billing.invoice.create(rental_id: text, amount: number) -> map<invoice_id: text>
```

`src/common/*.am`에 한 줄로 적습니다. 스크립트에는 `mark_paid`, `rental_id`처럼 쓰고, 부를 때 `amc`가 `markPaid`, `rentalId`로 바꿉니다. `map`과 `list` 안쪽의 이름도 바꿉니다. 돌아온 값의 이름은 반대로 바꿉니다. 맨 앞의 모듈 이름은 바꾸지 않습니다. 이름의 `_` 뒤에는 글자가 와야 합니다(`line_1` 대신 `line1`).

### 외부 라이브러리

#### 반드시 지킬 `rust` 함수의 작성 규칙

**`rust` 함수에는 SDK가 요구하는 기술 규격만 씁니다. 업무 결정은 부르는 쪽의 업무 코드에 둡니다.** `or fail`이 있든 없든 같습니다. 속의 내용은 `amc`가 검사하지 못하므로 쓰는 AI와 읽는 사람이 지킵니다.

1. 그 SDK나 라이브러리가 요구하는 기술 규격만 적습니다. Client 만들기, 기다리기, 옵션의 모양, 값 바꾸기, 오류 올리기가 여기에 듭니다.
2. 업무 결정은 적지 않습니다. 누구의 자료인지 정하는 키, 금액과 한도, 기간, 덮어쓸지 여부, 실패했을 때 어떻게 할지는 업무 코드에서 정해 넘기거나 함수 이름에 드러냅니다. 단, 누구의 자료인지 정하는 키와 금액은 이름으로 대신할 수 없으니 반드시 넘깁니다.
3. 결과가 달라지는 동작은 이름에 드러냅니다. `fill_policy`가 아니라 `fill_policy_if_absent`입니다.
4. 실패를 빈 값이나 "없음"으로 바꾸지 않습니다. 반드시 부르는 쪽의 `fail:`로 보냅니다.
5. 속은 짧을수록 좋습니다. 길이 제한은 없지만, 업무 규칙은 `def`에 적습니다.
6. 함수가 많아지는 것은 괜찮습니다. 하는 일마다 하나씩 감싸 여러 곳에서 부르고, 사람이 읽는 `.am`이 더 정돈되는 쪽을 고릅니다.

확인하는 질문: "업무 담당자가 이 줄에 다른 의견을 낼 수 있는가?" 그렇다면 밖으로 뺍니다.

누구의 자료인지 정하는 키는 업무 코드에서 `join_key(login.user_id, draft_id)`로 만들어 넘깁니다. 예제는 아래의 `find_draft`입니다.

#### 모양

```python
from strsim "0.11.1"

rust distance(a: text, b: text) -> number:
    Decimal::from(strsim::levenshtein(&a, &b))
end rust
```

- `src/util/*.am`에 라이브러리 하나당 파일 하나를 두고, `call rust.파일.이름(...)`으로 부릅니다.
- 속은 Rust 그대로입니다. 정확한 버전이 필수이고, 버전이 서로 다르면 거부합니다.
- 속의 내용은 보증 밖이며 보증서에 이름과 버전이 적힙니다.

KV처럼 밖에 다녀와서 실패할 수 있는 함수는 돌려주는 자리에 `or fail`을 적고, `request`로 부릅니다.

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

- 돌려주는 자리에 적은 것이 부르는 쪽의 블록과 짝입니다. `or none`은 `none:`, `or fail`은 `fail:`, `or unknown`은 `unknown:`이고, 적었으면 그 블록이 필수입니다. 이 차례로 적습니다. `or none`과 `or unknown`은 `or fail`과 함께만 씁니다.
- `or fail`이 없는 함수는 밖에 다녀오지 않고 실패하지 않는 계산이며, `call rust.파일.이름(...)`으로 부릅니다. `request def`는 언제나 실패할 수 있어 `or fail`을 적지 않습니다.
- `request`로 부르는 이름은 `파일.이름`입니다. 속에서는 `Ok(None)`이 없음입니다.
- 속에서는 요청의 `ctx`, 기다리는 `.await`, 실패를 올리는 `?`를 씁니다. `shared(...)`는 Client를 한 번만 만들어 다시 쓰고, `camel(&값)`은 이름을 `spentOn` 모양으로 바꾼 JSON을, `whole_number(값)`은 정수를 줍니다. `Err("CODE".into())`로 실패를 직접 알릴 수도 있습니다. 이것은 하지 않은 것이 확실하다는 뜻입니다. 모르면 `Err(GateError::Unknown("CODE".into()))`입니다.
- 실패의 원래 코드는 로그에만 남습니다. 돌아온 `map`과 `list`가 적은 자료형과 다르면 `fail:`입니다.
- 받는 값과 돌려주는 값의 이름에는 다른 모듈을 부를 때와 같은 규칙을 씁니다.
- 트랜잭션 밖의 일이라 `rollback`해도 되돌아가지 않습니다. 보증서의 `outside_calls`에 이름, 라이브러리, 버전이 적힙니다.
- DB는 SQL 파일로, 다른 모듈은 `request def`로 부릅니다. 이것으로 감싸지 않습니다.

## 9. 기본 제공 함수

| 분야 | 함수 |
| --- | --- |
| 숫자 | `round_half_up(값, 자릿수)`, `round_up`, `round_down`, `min(a, b)`, `max(a, b)`, `abs(값)`, `remainder(a, b)` |
| 글자 | `len`, `concat(a, b)`, `join_key(a, b)`, `substring(값, 시작, 개수)`, `contains`, `starts_with`, `upper`, `lower`, `trim` |
| 바꾸기 | `number_to_text`, `text_to_number` |
| 날짜 | `days_between(앞, 뒤)`, `add_days`, `add_months`, `start_of_day`, `start_of_month`, `date_text` |
| 목록 | `count(목록)`, `append(목록, map)` |

- `len`은 글자 수입니다. `substring`의 시작은 0입니다.
- `join_key`는 두 값을 `a/b`로 이어 KV의 키를 만듭니다. 앞 값의 `/`는 `%2F`로, `%`는 `%25`로 바꾸므로 값이 다르면 키도 다릅니다. `concat`은 이것을 보장하지 않습니다.
- `round_up`은 0에서 먼 쪽, `round_down`은 0에 가까운 쪽입니다.
- 날짜 계산은 한국 시간의 날짜로 합니다.

## 10. 변환과 보증서

| 명령 | 하는 일 |
| --- | --- |
| `amc check 폴더` | 규칙을 검사하고 고칠 줄을 알려 줍니다. 통과하면 열린 곳을 모두 보여 줍니다 |
| `amc build 폴더 --out 폴더` | 완전한 Rust 프로젝트와 `certificate.json`을 만듭니다. `--out`이 없으면 `generated/`에 만들고, 폴더가 없으면 새로 만듭니다 |
| `amc verify 폴더 --out 폴더` | 만든 Rust가 지금 원본에서 나온 그대로인지 확인합니다 |
| `amc verify 폴더 --out 폴더 --record 파일` | 확인하고, 그 결과를 `amc`가 파일에 직접 적습니다 |
| `amc trace 폴더` | 오류나 로그에 나온 Rust의 줄을 원본의 줄로 보여 줍니다 |
| `amc version` | 버전, 해시, 제공자를 보여 줍니다. `amc --version`도 같습니다 |
| `amc license` | 라이선스를 보여 줍니다 |

`--json`을 붙이면 결과를 JSON 하나로 보여 줍니다(`trace` 제외). 끝날 때의 종료 코드는 다음과 같습니다.

| 코드 | `result` | 뜻 |
| --- | --- | --- |
| 0 | `ok` | 통과 |
| 1 | `rejected` | 원본에 고칠 곳이 있음. `problems`에 파일, 줄, 이유 |
| 2 | `different` | 만든 Rust가 지금 원본에서 나온 것과 다름. `files`에 다른 파일, `same_converter`에 같은 변환기로 만들었는지 |
| 3 | `stopped` | 손으로 고쳤거나 `amc`가 만들지 않은 파일이 있어 덮어쓰지 않고 멈춤 |
| 4 | `usage` | 명령이나 폴더가 잘못됨 |
| 5 | `error` | 파일을 읽거나 쓰지 못했거나 `amc` 자체의 오류 |

보증서의 `converter_source`는 변환기 원본의 해시입니다. 맥과 Linux의 `amc`가 같은 값을 가지므로 어디서 만들어도 보증서가 같습니다. 실행 파일의 해시는 컴퓨터마다 달라 보증서에 넣지 않고, `amc version`과 `--json`의 `executable_sha256`으로 보여 줍니다.

같은 원본과 같은 `amc`는 항상 같은 결과를 만듭니다. 만든 Rust는 원본과 함께 Git에 커밋합니다. 함께 생기는 시험 `tests/am_certificate.rs`가 `cargo test` 때 보증서와 대조하므로, Rust를 손으로 고쳤거나 스크립트만 고치고 다시 변환하지 않았으면 빌드가 실패합니다. 보증서까지 함께 고친 경우는 `amc verify`가 찾아냅니다.

`amc verify`는 원본에 없는 파일도 다름(2)으로 알립니다. 따로 둔 폴더(`generated/`)에서는 모든 파일을 보고, `--out .`처럼 원본을 품은 폴더에서는 `src/`, `sql/`, `tests/`와 cargo의 동작을 바꾸는 `build.rs`, `.cargo/`, `rust-toolchain`을 봅니다. 이런 파일이 필요하면 원본 폴더(`am/`)에 둡니다. `Cargo.lock`, `target/`, `.git`, `.gitignore`는 보지 않습니다.

`--record`를 붙이면 맞았을 때도 틀렸을 때도 결과를 적습니다. 판정한 쪽이 직접 적어야 증빙이 되기 때문입니다. 이 파일은 고치지 않고 그대로 보관합니다.

| 항목 | 뜻 |
| --- | --- |
| `same` | 만든 Rust가 원본에서 나온 그대로이면 `true` |
| `result`, `exit`, `message` | 위 표의 결과와 종료 코드, 화면에 보인 글 |
| `certificate_sha256` | 지금 원본에서 다시 만든 보증서의 해시. `same`이 `true`이면 폴더에 있는 `certificate.json`의 해시와 같습니다 |
| `converter`, `converter_source`, `executable_sha256` | 확인한 `amc`의 버전과 해시 |
| `files`, `problems` | 다른 파일이나 원본에서 고칠 곳이 있을 때만 |

시각, 커밋, 배포 번호는 `amc`가 알 수 없어 적지 않습니다. 빌드가 자기 기록에 따로 적습니다. 기록은 원본 폴더와 만든 Rust가 있는 곳 밖에 둡니다. 앞선 기록은 시작할 때 지우고, 종료 코드가 4이면 새로 적지 않습니다. 파일 이름을 빠뜨리면 지울 곳도 알 수 없으므로, 종료 코드가 0, 1, 2, 5일 때의 기록만 믿습니다. `amc`의 기록이 아닌 파일은 덮어쓰지 않습니다.

| 보증서가 말하는 것 | 말하지 않는 것 |
| --- | --- |
| 모든 `.am`이 규칙을 통과했음 | 스크립트가 업무 의도와 맞는지 |
| 어느 원본에서 어느 Rust가 나왔는지 (파일별 해시) | 변환기와 공통 라이브러리 자체의 정확성 |
| `task`마다 쓰는 로그인 정보, 지금 시각, SQL, 외부 호출, 라이브러리 목록. 밖에서 부를 수 있는 곳의 목록 | SQL의 뜻, `rust` 함수의 속, 직접 쓴 Rust(로그인 확인 포함) |

보증서의 `review_by_human`은 사람이 Rust로 따로 읽어야 하는 것을 한 목록으로 모은 것입니다. `rust` 함수는 함수마다, 그 밖의 파일은 파일마다 해시가 있습니다. 직접 쓴 `.rs`뿐 아니라 `Cargo.toml`, `.cargo/`의 설정, Rust가 끌어다 쓰는 조각처럼 실행되는 코드를 바꿀 수 있는 파일이 모두 들어갑니다. `.am`과 SQL은 그대로 읽는 것이라 넣지 않습니다. 앞선 보증서와 견주어 `sha256`이나 라이브러리의 `version`이 달라진 것만 다시 읽으면 됩니다. 함수의 해시는 `rust`로 시작하는 줄부터 `end` 줄까지의 해시이므로, 자리가 바뀌거나 위의 주석만 고치면 그대로입니다. `tests/`의 파일은 배포되지 않으므로 이 목록에 없고 `hand_written_rust`에만 있습니다.

### 오류가 난 줄 찾기

| 언제 | 보이는 것 |
| --- | --- |
| 컴파일 오류, panic, 빌드 로그 | `amc trace 폴더`에 넣으면 Rust의 줄 아래에 원본의 줄을 붙입니다. 예: `cargo check --message-format=json \| amc trace .` |
| 실행 중에 `commit`하지 못한 `task` | 로그에 `task` 이름, 코드, 원본의 줄(`rental.am:34`)이 남습니다. `fail:`이면 처음 실패한 코드도, `def` 안이면 부른 줄도 남습니다 |
| `ignore`로 넘어간 실패 | 로그에 부른 곳, 원본의 줄, 실패한 코드가 남습니다 |

- 원본의 줄은 `.am`, SQL 파일, `rust` 함수의 속까지 가리킵니다. 직접 쓴 Rust의 오류는 그대로 보여 줍니다.
- 줄의 대응은 `am_map.json`에 있고, 그 해시가 보증서에 들어갑니다. 만든 뒤에 파일이 바뀌었으면 `amc trace`가 알려 줍니다.
- commit 실패와 미확정은 `task`가 시작하는 줄로 남습니다.
- 부른 쪽이 받는 답에는 줄과 처음 실패한 코드를 넣지 않습니다.

## 11. 0.1에서 정해지지 않은 것

- `-- in:` 선언과 `none:`의 기본값은 제안한 모양으로 넣었습니다. 바뀔 수 있습니다.
- JSON으로 나가는 `number`는 정확도를 지키려고 글자(`"302"`)로 나갑니다. 받을 때는 숫자와 글자를 모두 받지만, 소수점까지 15자리가 넘으면 글자로 보내야 정확합니다.
- `write`의 0건은 MySQL이 알려 주는 건수를 따릅니다. 설정에 따라 값이 그대로인 행은 세지 않을 수 있습니다.
- 상대 모듈의 업무상 거절도 `fail:`입니다. 상대가 거절하기 전에 이미 한 KV 저장이나 또 다른 모듈의 일은 남아 있을 수 있습니다. `amc`는 이것을 알려 주지 못합니다.
- `read many`의 최대 건수 제한은 아직 없습니다.
