//! Checks the business rules through the generated router, with a real SQLite file.
use axum::{Router, body::{Body, to_bytes}, http::Request};
use local::Local;
use salon::common::{am_router, am_runtime::{Value, json}};
use tower::ServiceExt;

#[path = "../src/local.rs"]
mod local;

/// An empty salon of its own for each test, with one time that is already over.
fn salon(name: &str) -> (Router, String) {
    let file = std::env::temp_dir().join(format!("am-salon-{}-{name}.db", std::process::id()));
    let _ = std::fs::remove_file(&file);
    let now = chrono::Utc::now().fixed_offset();
    Local(file.clone()).prepare(now).unwrap();
    let db = rusqlite::Connection::open(&file).unwrap();
    db.execute("INSERT INTO slots (id, starts_at) VALUES ('past', '2020-01-01 01:00:00')", []).unwrap();
    let slot = db.query_row("SELECT id FROM slots WHERE id <> 'past' ORDER BY starts_at LIMIT 1", [], |r| r.get(0)).unwrap();
    (am_router::routes(Local(file)), slot)
}
async fn call(app: &Router, who: &str, method: &str, path: &str) -> (u16, Value) {
    let request = Request::builder().method(method).uri(path).header("x-demo-customer", who).body(Body::empty()).unwrap();
    let answer = app.clone().oneshot(request).await.unwrap();
    let status = answer.status().as_u16();
    (status, serde_json::from_slice(&to_bytes(answer.into_body(), 1 << 20).await.unwrap()).unwrap())
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_first_of_two_people_gets_it() {
    let (app, slot) = salon("two");
    let path = format!("/slots/{slot}/reserve");
    // Each on its own thread, so that they really meet.
    let [a, b] = ["mina", "junho"].map(|who| {
        let (app, path) = (app.clone(), path.clone());
        tokio::spawn(async move { call(&app, who, "POST", &path).await })
    });
    let mut got = [a.await.unwrap(), b.await.unwrap()];
    got.sort_by_key(|x| x.0);
    assert_eq!(got[0], (200, json!({"slotId": slot})));
    assert_eq!(got[1], (409, json!({"code": "SLOT_TAKEN"})));
}
#[tokio::test]
async fn refuses_what_cannot_be_booked() {
    let (app, slot) = salon("refuse");
    assert_eq!(call(&app, "mina", "POST", "/slots/past/reserve").await, (409, json!({"code": "SLOT_PAST"})));
    assert_eq!(call(&app, "mina", "POST", "/slots/nothing/reserve").await, (404, json!({"code": "SLOT_NOT_FOUND"})));
    assert_eq!(call(&app, "sora", "POST", &format!("/slots/{slot}/reserve")).await, (409, json!({"code": "AUTH_FORBIDDEN"})));
    assert_eq!(call(&app, "nobody", "POST", &format!("/slots/{slot}/reserve")).await, (401, json!({"code": "AUTH_REQUIRED"})));
}
#[tokio::test]
async fn only_the_owner_can_cancel() {
    let (app, slot) = salon("cancel");
    assert_eq!(call(&app, "mina", "POST", &format!("/slots/{slot}/reserve")).await.0, 200);
    assert_eq!(call(&app, "junho", "POST", &format!("/slots/{slot}/cancel")).await, (409, json!({"code": "NOT_YOUR_SLOT"})));
    assert_eq!(call(&app, "mina", "POST", &format!("/slots/{slot}/cancel")).await.0, 200);
    assert_eq!(call(&app, "junho", "POST", &format!("/slots/{slot}/reserve")).await.0, 200);
}
#[tokio::test]
async fn shows_whose_time_it_is() {
    let (app, slot) = salon("list");
    call(&app, "mina", "POST", &format!("/slots/{slot}/reserve")).await;
    for (who, mine) in [("mina", true), ("junho", false)] {
        let (_, week) = call(&app, who, "GET", "/slots").await;
        let first = &week["slots"][0];
        assert_eq!((&first["id"], &first["isTaken"], &first["isMine"]), (&json!(slot), &json!(true), &json!(mine)));
    }
}
