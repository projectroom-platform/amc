# .am과 amc

.am은 **A**I **M**arkup의 약자이고 "닷 에이엠"이라고 읽습니다. `amc`는 .am을 Rust로 바꾸는 변환기입니다. 이 저장소에는 언어 명세, 블록 소개, 예제, `amc` 실행 파일이 있습니다.

**.am은 개발자가 직접 코드를 작성하기 위해 만들어진 언어가 아닙니다. AI가 쓰기 좋게 만들어졌고, 사람은 이것을 읽고 확인하는 데 좋은 감사용 언어입니다.**

[English](README.en.md) · [기술 문서](https://www.projectroom.io/docs/am?lang=ko)

> **프리뷰 v0.1.0입니다.** 문법은 바뀔 수 있습니다. v0.1.0은 이 저장소에 게시한 묶음의 번호이고, 그 안에 든 변환기는 `amc` 0.1.30입니다.

## 이렇게 생겼습니다

미용실의 빈 시간을 예약하는 업무입니다. 예약어가 섞여있지만, 흐름에 집중해서 잘 읽히는지 봐주세요.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/reserve-dark.png">
  <img src="docs/reserve.png" width="811" alt="미용실 예약 업무의 .am 코드. 로그인한 손님, 없는 시간, 지난 시간, 이미 잡힌 시간을 차례로 확인하고 예약을 저장합니다.">
</picture>

원본은 [example/salon/src/service/slot.am](example/salon/src/service/slot.am)에 있습니다.

- 활동 중인 회원이 아니면 거절합니다.
- 없는 시간, 이미 지난 시간, 다른 사람이 잡은 시간이면 거절합니다.
- 모두 지나면 예약을 저장합니다. 저장하는 순간에 이미 잡혀 있어도 `SLOT_TAKEN`으로 거절합니다.

## 왜 만들었나

AI가 쓴 코드를 확인하려고 다시 AI에게 설명을 부탁하는 일을 줄이고 싶었습니다. 그래서 읽기 쉬운 글을 원본으로 두고, 실행되는 코드는 그 글에서 기계적으로 만들기로 했습니다.

**.am은 핵심 비즈니스 로직에 국한해서 쓸 때 매우 효과적입니다.** 시스템 전체를 .am으로 쓰자는 것이 아닙니다.

| | 무엇으로 쓰나 | 예 |
|---|---|---|
| 핵심 비즈니스 로직 | .am | 연체료 계산, 승인과 거절 조건, 저장과 되돌리기 |
| 나머지 | 기존 언어와 라이브러리 | 화면, 외부 라이브러리 연결, 빠르기가 중요한 처리 |

## 어떻게 일하나

1. AI가 요구사항을 `.am`과 SQL 파일로 씁니다.
2. 사람이 읽고 업무가 맞는지 확인합니다. 프로그래밍 언어를 하나라도 아는 사람이 읽을 수 있는 정도를 기준으로 합니다.
3. `amc`가 규칙을 검사하고 Rust와 보증서를 만듭니다. AI는 쓰지 않으며, 모르는 표현은 짐작하지 않고 거부합니다.
4. 빌드할 때 Rust가 원본에서 나온 그대로인지 대조합니다. Rust를 손으로 고쳤으면 멈춥니다.

보증서가 말하는 것은 **변환이 일치한다**는 사실까지입니다. 업무 로직이 맞는지는 사람이 읽고 테스트로 확인합니다.

## 블록 한눈에 보기

| 블록 | 설명 | 대응하는 Rust |
|---|---|---|
| `router` | Web 프로젝트를 위해 URL을 기술하는 코드 블록 | `axum::Router` |
| `task` | 업무 하나를 기술하는 코드 블록. 트랜잭션 하나로 실행 | `async fn`과 `commit`, `rollback` 처리 |
| `def` | 업무 안에서 불러 쓰는 함수 | `async fn` |
| `type` | 자료의 항목과 자료형을 정하는 코드 블록 | `struct` |
| `request def` | 다른 '원격' 시스템을 호출하는 코드 블록 | `Gates::request` 호출과 응답을 담는 `struct` |
| `rust` | 외부 라이브러리를 쓰려고 Rust를 직접 적는 함수 | `fn`이나 `async fn`. 속은 적은 그대로 |
| `none:` | 결과가 없을 때 할 일 | `match`의 `Ok(None)`. 쓰기는 바뀐 것이 0건일 때 |
| `fail:` | 실패했을 때 할 일 | `match`의 `Err` |
| `unknown:` | 원격 시스템에서 처리됐는지 알 수 없을 때 할 일 | `match`의 `Err(GateError::Unknown)` |
| `if` `for` | 조건과 반복 | `if`, `for` |
| `after commit:` `after rollback:` | 저장하거나 되돌린 뒤에 할 일 | `commit`이나 `rollback` 뒤에 부르는 별도의 `async fn` |

블록마다 코드와 읽는 법을 [코드 블록 소개](docs/blocks.md)에 적었습니다. 더 궁금한 것은 [기술 문서](https://www.projectroom.io/docs/am?lang=ko)에서 볼 수 있습니다.

## 해 보기

위의 예약 업무가 내 컴퓨터에서 바로 실행되는 [미용실 예제](example/salon)가 들어 있습니다. Git과 Rust만 있으면 됩니다. 아래는 Apple Silicon Mac의 예입니다.

```sh
git clone https://github.com/projectroom-platform/amc.git
cd amc
cp bin/macos/amc-macos-arm64 amc && chmod +x amc

./amc check example/salon      # 1. 규칙 검사
./amc build example/salon      # 2. Rust로 바꾸기
cd example/salon/generated
cargo run                      # 3. 컴파일하고 실행. http://localhost:3000
```

**[처음부터 따라 하기](docs/start.md)** 에서는 다른 컴퓨터에서 하는 법, 업무 규칙을 하나 더하는 법, AI에게 시키는 법까지 순서대로 해 봅니다.

- **AI에게 시킬 때:** AI는 .am을 배운 적이 없으므로 명세만으로는 부족합니다. [AGENTS.md](AGENTS.md)에 작업 순서와 틀리기 쉬운 규칙을 적어 두었습니다. 이 저장소에서 AI를 열고 "AGENTS.md를 읽고"로 시작하면 됩니다.
- **Mac:** 아직 Apple의 서명을 받지 않아, 브라우저로 받으면 실행이 막힐 수 있습니다. `git clone`으로 받거나 `xattr -d com.apple.quarantine amc`를 한 번 실행하세요.
- **Windows:** Windows 10 이상(64비트)에서 씁니다. 서명이 없어, 탐색기에서 열면 경고가 나올 수 있습니다. PowerShell이나 명령 프롬프트에서 실행하세요.
- **파일 확인:** `bin/`에서 `sha256sum -c SHA256SUMS`(macOS는 `shasum -a 256 -c SHA256SUMS`)를 실행합니다.

만든 Rust는 DB, 로그인, 다른 모듈을 정해진 연결 자리(`Gates`, `Host`)로만 부릅니다. 미용실 예제는 이 자리에 [로컬 DB와 손님 세 명](example/salon/src/local.rs)을 연결했습니다. 실제로 운영하려면 이 파일을 내 DB와 로그인으로 바꾸거나, 연결이 준비된 Projectroom을 쓰면 됩니다.

## Projectroom에서 쓰기

[Projectroom](https://www.projectroom.io)은 .am을 정식으로 적용한 첫 상용 플랫폼입니다. .am 모듈을 만들고 빌드하고 배포할 수 있으며, DB, 로그인, KV 연결을 제공합니다. 쓰는 법은 [기술 문서](https://www.projectroom.io/docs/am?lang=ko)에 있습니다.

## 막히면 Rust로 나갈 수 있습니다

`generated/`는 그 자체로 완전한 Rust 프로젝트입니다. .am으로 더 갈 수 없으면 모듈 전체를 Rust로 옮길 수 있습니다.

1. `generated/`의 내용을 새 원본으로 삼고 `.am`은 뺍니다.
2. `certificate.json`, `am_map.json`, `tests/am_certificate.rs`를 뺍니다. 남겨 두면 Rust를 고칠 때 시험이 실패합니다.

대여 예제는 이렇게 옮겨도 Rust를 고치지 않고 업무 시험 34개를 모두 통과합니다. 옮긴 뒤에는 보증서의 대조가 끝나고, .am으로 자동으로 돌아오는 길은 없습니다. 파일 하나만 옮기지 말고 모듈 전체를 옮기세요.

## 아직 안 되는 것

- macOS와 Windows용 실행 파일에는 서명이 없습니다.
- `amc`의 화면 메시지는 한국어로만 나옵니다.
- SQL의 `IN (...)`에 목록을 넘길 수 없고, `read many`에 최대 건수 제한이 없습니다.
- `-- out:`에 적은 값이 실제 컬럼과 맞는지 미리 검사하지 않습니다.
- SQL은 MySQL, 날짜 계산은 한국 시간을 기준으로 합니다.
- 효과의 크기는 아직 수치로 재지 않았습니다.

## 파일

```
README.md, README.en.md            이 글
docs/blocks.md, blocks.en.md       코드 블록 소개
docs/start.md, start.en.md         처음부터 따라 하기
AGENTS.md, CLAUDE.md               AI가 읽는 작업 안내 (영문)
SPEC.md, SPEC.en.md                언어 명세 0.1 (원본은 영문)
example/salon/                     미용실 예제. 내 컴퓨터에서 실행됨
example/rental/                    대여 예제. 더 많은 문법. generated/는 amc가 만든 Rust
bin/linux/, macos/, windows/       amc 0.1.30 실행 파일과 외부 오픈소스 고지
bin/SHA256SUMS                     실행 파일의 해시
LICENSE                            amc 사용 허락 조건 (국문, 영문)
```

이름에 `.en`이 있으면 영문, 없으면 국문입니다.

## 라이선스

`amc`는 무료로 쓸 수 있지만 오픈소스는 아니며, 소스 코드는 이 저장소에 없습니다.

- **됩니다:** 개인과 업무 용도의 무료 사용, 내 컴퓨터와 빌드 서버에 설치하고 복사하기.
- **안 됩니다:** 서면 허락 없이 `amc`를 수정하거나, 가공해 다른 프로그램을 만들거나, 제3자에게 배포·판매·대여하기.
- **내 코드는 내 것입니다.** `amc`에 넣은 .am과 `amc`가 만든 Rust, 시험 코드, 보증서는 코드 소유자의 것입니다. 이 저장소의 예제와 결과물에 들어가는 공통 코드도 결과물의 일부로 자유롭게 고쳐 쓸 수 있습니다.
- **외부 오픈소스:** 실행 파일에 든 외부 오픈소스에는 각각의 라이선스가 적용됩니다. 전문은 실행 파일 옆의 `THIRD-PARTY-NOTICES`에 있습니다.

이 요약보다 [LICENSE](LICENSE)가 우선합니다. © 2026 클라우드퀘스트 주식회사
