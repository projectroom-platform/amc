//! Knocks on the generated router. No network, no database.
use axum::{Router, body::Body, http::{HeaderMap, Request, StatusCode}, response::Response};
use rental::common::{am_router::{ACTIONS, Host, Login, Profile, action, refuse, routes}, am_runtime::*};
use std::sync::Arc;
use tower::ServiceExt;

mod fake;
use fake::{Fake, base};

/// One fake for every request, so the test can read its log.
#[derive(Clone)]
struct Shared(Arc<Fake>);
impl Gates for Shared {
    async fn begin(&self) -> Result<String, GateError> {
        self.0.begin().await
    }
    async fn commit(&self, tx: &str) -> Result<(), CommitError> {
        self.0.commit(tx).await
    }
    async fn rollback(&self, tx: &str) {
        self.0.rollback(tx).await
    }
    async fn query(&self, tx: Option<&str>, id: &str, p: Params, one: bool) -> Result<Vec<Value>, GateError> {
        self.0.query(tx, id, p, one).await
    }
    async fn execute(&self, tx: &str, id: &str, p: Params) -> Result<u64, GateError> {
        self.0.execute(tx, id, p).await
    }
    async fn request(&self, target: &str, p: Params) -> Result<Value, GateError> {
        self.0.request(target, p).await
    }
    fn now(&self) -> Datetime {
        self.0.now()
    }
    fn ignored(&self, what: &str, at: &str, cause: &str) {
        self.0.ignored(what, at, cause)
    }
    fn ended(&self, task: &str, r: &Rollback) {
        self.0.ended(task, r)
    }
}
impl Host for Shared {
    type Gates = Shared;
    async fn login(&self, headers: &HeaderMap) -> Result<Login, Response> {
        match headers.get("authorization").and_then(|v| v.to_str().ok()) {
            Some("Bearer good") => Ok(Login { user_id: "m1".into(), session_id: "s1".into() }),
            Some("Bearer stopped") => Ok(Login { user_id: "m2".into(), session_id: "s2".into() }),
            _ => Err(refuse(StatusCode::UNAUTHORIZED, "AUTH_REQUIRED")),
        }
    }
    async fn profile(&self, _: &HeaderMap, login: &Login) -> Result<Profile, Response> {
        self.0.note(format!("profile {}", login.user_id));
        let status = if login.user_id == "m1" { "ACTIVE" } else { "DISABLED" };
        Ok(Profile { email: "a@b.c".into(), email_verified: true, display_name: "A".into(), status: status.into(), role: "USER".into() })
    }
    async fn open(&self, _: &HeaderMap) -> Result<Shared, Response> {
        Ok(self.clone())
    }
}
async fn knock(f: Fake, method: &str, path: &str, token: &str) -> (StatusCode, Value, Arc<Fake>) {
    send(f, method, path, token, "").await
}
async fn send(f: Fake, method: &str, path: &str, token: &str, body: &str) -> (StatusCode, Value, Arc<Fake>) {
    let f = Arc::new(f);
    let app: Router = routes(Shared(f.clone()));
    let r = Request::builder().method(method).uri(path).header("authorization", token).header("content-type", "application/json").body(Body::from(body.to_string())).unwrap();
    let r = app.oneshot(r).await.unwrap();
    let status = r.status();
    let b = axum::body::to_bytes(r.into_body(), 1 << 20).await.unwrap();
    (status, serde_json::from_slice(&b).unwrap_or(Value::Null), f)
}

#[tokio::test]
async fn login_user_reaches_the_task() {
    let (s, v, f) = knock(base(), "GET", "/rentals/r1", "Bearer good").await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v, json!({"id": "r1", "dueAt": "2026-12-20T19:00:00+09:00", "isReturned": false}));
    assert!(f.has(r#"query - rentals.find_mine ["r1","m1"]"#));
    assert!(!f.has("profile"), "the profile is loaded only when the task reads it");
}
#[tokio::test]
async fn no_login_no_work() {
    let (s, v, f) = knock(base(), "GET", "/rentals/r1", "Bearer bad").await;
    assert_eq!((s, v), (StatusCode::UNAUTHORIZED, json!({"code": "AUTH_REQUIRED"})));
    assert!(f.log.lock().unwrap().is_empty());
}
#[tokio::test]
async fn doors_of_every_file_are_in_one_router() {
    let (s, v, _) = knock(base(), "GET", "/notices", "").await;
    assert_eq!((s, v), (StatusCode::OK, json!({"count": "0", "notices": []})));
    let (s, v, _) = knock(base(), "DELETE", "/rentals/r1", "Bearer good").await;
    assert_eq!((s, v), (StatusCode::OK, json!({"rentalId": "r1"})));
}
#[tokio::test]
async fn unlisted_is_closed() {
    assert_eq!(knock(base(), "GET", "/return_rental", "Bearer good").await.0, StatusCode::NOT_FOUND);
    assert_eq!(knock(base(), "POST", "/rentals/r1", "Bearer good").await.0, StatusCode::METHOD_NOT_ALLOWED);
}
#[tokio::test]
async fn outcomes_become_answers() {
    let mut f = base();
    f.answers.insert("rentals.find_mine", Ok(json!([])));
    let (s, v, _) = knock(f, "GET", "/rentals/r9", "Bearer good").await;
    assert_eq!((s, v), (StatusCode::NOT_FOUND, json!({"code": "RENTAL_NOT_FOUND"})));
    let mut f = base();
    f.answers.insert("rentals.find_mine", Err(()));
    let (s, v, _) = knock(f, "GET", "/rentals/r1", "Bearer good").await;
    assert_eq!((s, v), (StatusCode::SERVICE_UNAVAILABLE, json!({"code": "RENTAL_READ_FAILED"})));
    // `none:` of a write is a decision, not a missing page.
    let mut f = base();
    f.answers.insert("rentals.cancel", Ok(json!(0)));
    assert_eq!(knock(f, "DELETE", "/rentals/r1", "Bearer good").await.0, StatusCode::CONFLICT);
    let mut f = base();
    f.answers.insert("commit", Ok(Value::Null));
    assert_eq!(knock(f, "DELETE", "/rentals/r1", "Bearer good").await.0, StatusCode::GATEWAY_TIMEOUT);
    let mut f = base();
    f.answers.insert("begin", Err(()));
    assert_eq!(knock(f, "DELETE", "/rentals/r1", "Bearer good").await.0, StatusCode::SERVICE_UNAVAILABLE);
}
#[tokio::test]
async fn korean_in_the_address() {
    let (s, v, _) = knock(base(), "GET", "/members/%ED%99%8D%EA%B8%B8%EB%8F%99/similar", "Bearer good").await;
    assert_eq!((s, v["count"].clone()), (StatusCode::OK, json!("2")));
}
#[tokio::test]
async fn the_profile_is_read_before_the_transaction() {
    let (s, _, f) = knock(base(), "DELETE", "/rentals/r1", "Bearer good").await;
    assert_eq!(s, StatusCode::OK);
    let log = f.log.lock().unwrap().clone();
    assert_eq!(log[..3], ["profile m1", "begin", r#"execute tx1 rentals.cancel ["r1","m1"]"#]);
    assert_eq!(log[4], r#"request log.write {"event":"cancel_rental","key":"m1"}"#);
    let (s, v, _) = knock(base(), "DELETE", "/rentals/r1", "Bearer stopped").await;
    assert_eq!((s, v), (StatusCode::CONFLICT, json!({"code": "MEMBER_NOT_ACTIVE"})));
}
#[tokio::test]
async fn the_body_must_have_the_declared_shape() {
    let put = |body: &'static str, token: &'static str| send(base(), "PUT", "/rentals/r1/due", token, body);
    let (s, v, f) = put(r#"{"days": 3, "extra": 1}"#, "Bearer good").await;
    // 09:00 on the 23rd in Korea, three days later; UTC in the database.
    assert_eq!((s, v), (StatusCode::OK, json!({"rentalId": "r1", "dueAt": "2026-12-26T09:00:00+09:00"})));
    assert!(f.has(r#"execute tx1 rentals.change_due ["2026-12-26 00:00:00","r1","m1"]"#));
    for bad in ["", "{", "[]", "{}", r#"{"days": null}"#, r#"{"days": "x"}"#, r#"{"days": true}"#] {
        let (s, v, f) = put(bad, "Bearer good").await;
        assert_eq!((s, v), (StatusCode::BAD_REQUEST, json!({"code": "JSON_INVALID"})), "{bad}");
        assert!(f.log.lock().unwrap().is_empty());
    }
    // Who is asking comes before what is asked.
    assert_eq!(put("{", "Bearer bad").await.0, StatusCode::UNAUTHORIZED);
}
#[tokio::test]
async fn the_clock_is_the_server_and_the_caller_cannot_set_it() {
    let (s, v, f) = send(base(), "POST", "/rentals/r1/return", "Bearer good", r#"{"now": "2026-12-01T00:00:00Z"}"#).await;
    assert_eq!((s, v), (StatusCode::OK, json!({"rentalId": "r1", "lateFee": "302"})));
    assert!(f.has(r#"execute tx1 rentals.mark_returned ["2026-12-23 00:00:00""#));
}
#[tokio::test]
async fn other_modules_have_their_own_door() {
    assert_eq!(ACTIONS, ["rental.check"]);
    let f = base();
    assert_eq!(action(&f, "rental.check", json!({"rentalId": "r1"})).await, Ok(json!({"id": "r1", "isReturned": false})));
    assert_eq!(action(&f, "rental.check", json!({"rentalId": 1})).await, Err("JSON_INVALID".into()));
    assert_eq!(action(&f, "rental.cancel", json!({})).await, Err("ACTION_NOT_FOUND".into()));
    let mut f = base();
    f.answers.insert("rentals.find_state", Ok(json!([])));
    assert_eq!(action(&f, "rental.check", json!({"rentalId": "r9"})).await, Err("RENTAL_NOT_FOUND".into()));
    // It is not an address.
    assert_eq!(knock(base(), "POST", "/rental.check", "Bearer good").await.0, StatusCode::NOT_FOUND);
}
#[test]
fn a_time_from_outside_names_its_zone() {
    #[derive(Debug, serde::Deserialize)]
    #[allow(dead_code)]
    struct In {
        items: Vec<Value>,
    }
    let ok = |t: &str| input::<In>(json!({"items": [{"dueAt": t}]}), &["items.due_at"]).is_ok();
    assert!(ok("2026-12-20T10:00:00+09:00") && ok("2026-12-20T01:00:00Z") && ok("2026-12-20"));
    assert!(!ok("2026-12-20T10:00") && !ok("2026-12-20 10:00:00") && !ok(""));
}
/// The caller hears that nobody knows, over HTTP and as another module.
#[tokio::test]
async fn an_unknown_answer_is_504() {
    let mut f = base();
    f.lost = vec!["billing.invoice.create"];
    let (s, v, _) = knock(f, "POST", "/rentals/r1/return", "Bearer good").await;
    assert_eq!((s, &v["code"]), (StatusCode::GATEWAY_TIMEOUT, &json!("INVOICE_UNKNOWN")), "{v}");
    let told = |r: Rollback| rental::common::am_router::reply::<()>(Outcome::RolledBack(r));
    assert_eq!(told(unknown("INVOICE_UNKNOWN")), Err("OUTCOME_UNKNOWN".to_string()));
    assert_eq!(told(failed("INVOICE_FAILED")), Err("INVOICE_FAILED".to_string()));
}
