//! Runs the generated Rust against fake gates. No database, no provider.
use rental::common::am_runtime::*;
use rental::service::rental::*;

mod fake;
use fake::{Fake, base};

fn who() -> Login {
    Login { user_id: "m1".into(), session_id: "s1".into() }
}
fn run_at(f: &Fake, at: &str) -> Outcome<rental::common::am_types::ReturnRentalResult> {
    *f.at.lock().unwrap() = Some(at.parse().unwrap());
    pollster::block_on(return_rental(f, &who(), "r1".into()))
}
fn run(f: &Fake) -> Outcome<rental::common::am_types::ReturnRentalResult> {
    run_at(f, "2026-12-23T00:00:00Z")
}
fn fee(f: &Fake) -> Decimal {
    match run(f) {
        Outcome::Committed(r) => r.late_fee,
        x => panic!("{x:?}"),
    }
}
/// The code and the reason of a rollback.
fn back(o: Outcome<rental::common::am_types::ReturnRentalResult>) -> (String, Why) {
    match o {
        Outcome::RolledBack(r) => (r.code, r.why),
        x => panic!("{x:?}"),
    }
}

#[test]
fn commits_then_runs_after_commit() {
    let f = base();
    assert_eq!(fee(&f), dec!(302)); // 1005 * 0.10 * 3 = 301.5
    let log = f.log.lock().unwrap().clone();
    assert_eq!(
        log,
        [
            "begin",
            r#"query tx1 rentals.find_for_update ["r1","m1"]"#,
            r#"query tx1 rentals.find_items ["r1"]"#,
            r#"query tx1 members.find_discount ["m1"]"#,
            r#"execute tx1 rentals.mark_returned ["2026-12-23 00:00:00",{"type":"long","value":"302"},"r1"]"#,
            r#"request billing.invoice.create {"amount":"302","memberId":"m1","rentalId":"r1"}"#,
            "commit tx1",
            r#"request kv.delete {"key":"r1","namespace":"rentals"}"#,
        ]
    );
}
#[test]
fn discount_is_used_when_present() {
    let mut f = base();
    f.answers.insert("members.find_discount", Ok(json!([{"amount": "2"}])));
    assert_eq!(fee(&f), dec!(300));
}
#[test]
fn cap_is_on_the_total() {
    let mut f = base();
    f.answers.insert("rentals.find_items", Ok(json!([{"price": "90000", "is_free": 0}, {"price": "90000", "is_free": 0}])));
    assert_eq!(fee(&f), dec!(30000));
}
#[test]
fn on_time_has_no_invoice() {
    let f = base();
    assert!(matches!(run_at(&f, "2026-12-20T14:59:59Z"), Outcome::Committed(r) if r.late_fee.is_zero()));
    assert!(!f.has("request billing"));
    // 15:00Z is midnight in Korea, so one day late.
    assert!(matches!(run_at(&f, "2026-12-20T15:00:00Z"), Outcome::Committed(r) if r.late_fee == dec!(101)));
}
#[test]
fn none_and_fail_differ() {
    let mut f = base();
    f.answers.insert("rentals.find_for_update", Ok(json!([])));
    assert_eq!(back(run(&f)), ("RENTAL_NOT_FOUND".into(), Why::Missing));
    f.answers.insert("rentals.find_for_update", Err(()));
    assert_eq!(back(run(&f)), ("RENTAL_READ_FAILED".into(), Why::Failed));
    f.answers.insert("rentals.find_for_update", Ok(json!([{"id": "r1", "due_at": null, "is_returned": 0}])));
    assert_eq!(back(run(&f)), ("RENTAL_READ_FAILED".into(), Why::Failed));
}
#[test]
fn two_rows_for_read_one_is_a_failure() {
    let mut f = base();
    f.answers.insert("members.find_discount", Ok(json!([{"amount": 1}, {"amount": 2}])));
    assert_eq!(back(run(&f)), ("DISCOUNT_READ_FAILED".into(), Why::Failed));
}
#[test]
fn zero_rows_written_is_none() {
    let mut f = base();
    f.answers.insert("rentals.mark_returned", Ok(json!(0)));
    assert_eq!(back(run(&f)), ("ALREADY_RETURNED".into(), Why::Refused));
}
#[test]
fn rollback_runs_after_rollback_only() {
    let mut f = base();
    f.answers.insert("billing.invoice.create", Err(()));
    assert_eq!(back(run(&f)), ("INVOICE_FAILED".into(), Why::Failed));
    assert!(f.has("rollback tx1") && f.has("request log.write"));
    assert!(!f.has("commit") && !f.has("request kv.delete"));
}
/// No answer is not a failure: the invoice may be there. A request without `or unknown` still goes to `fail:`.
#[test]
fn an_answer_that_never_came_is_unknown() {
    let mut f = base();
    f.lost = vec!["billing.invoice.create"];
    assert_eq!(back(run(&f)), ("INVOICE_UNKNOWN".into(), Why::Unknown));
    assert!(f.has("rollback tx1") && !f.has("commit") && f.has("ended rental.return_rental INVOICE_UNKNOWN rental.am:48 TIMEOUT"));
    // It was made, but what came back cannot be read.
    let mut f = base();
    f.answers.insert("billing.invoice.create", Ok(json!({"id": 1})));
    assert_eq!(back(run(&f)), ("INVOICE_UNKNOWN".into(), Why::Unknown));
    let mut f = base();
    f.lost = vec!["kv.delete"];
    assert!(matches!(run(&f), Outcome::Committed(_)));
    assert!(f.has("ignored kv.delete rental.am:56 TIMEOUT"));
}
#[test]
fn failure_in_after_is_ignored() {
    let mut f = base();
    f.answers.insert("kv.delete", Err(()));
    assert!(matches!(run(&f), Outcome::Committed(_)));
    assert!(f.has("ignored kv.delete rental.am:56 BROKEN") && !f.has("ended"));
}
#[test]
fn commit_failed_and_unknown() {
    let mut f = base();
    f.answers.insert("commit", Err(()));
    assert_eq!(back(run(&f)), ("COMMIT_FAILED".into(), Why::Failed));
    assert!(f.has("request log.write") && f.has("ended rental.return_rental COMMIT_FAILED rental.am:6"));
    let mut f = base();
    f.answers.insert("commit", Ok(Value::Null));
    assert_eq!(run(&f), Outcome::Unknown);
    assert!(!f.has("request kv.delete") && !f.has("request log.write"));
    assert!(f.has("ended rental.return_rental OUTCOME_UNKNOWN rental.am:6"));
}
#[test]
fn begin_failure_touches_nothing() {
    let mut f = base();
    f.answers.insert("begin", Err(()));
    // It is a failure of the first SQL.
    assert_eq!(back(run(&f)), ("RENTAL_READ_FAILED".into(), Why::Failed));
    assert!(!f.has("query") && !f.has("rollback tx") && f.has("ended rental.return_rental RENTAL_READ_FAILED rental.am:12 BROKEN"));
}
#[test]
fn a_refusal_before_the_first_sql_opens_nothing() {
    let f = base();
    let r = pollster::block_on(extend_rental(&f, &who(), "r1".into(), dec!(15)));
    assert!(matches!(r, Outcome::RolledBack(r) if r.code == "DAYS_INVALID"));
    assert!(!f.has("begin") && !f.has("rollback tx"));
    let r = pollster::block_on(extend_rental(&f, &who(), "r1".into(), dec!(14)));
    assert!(matches!(r, Outcome::Committed(_)));
    assert!(f.has("begin") && f.has("commit tx1"));
}
#[test]
fn a_task_that_only_reads_has_no_transaction() {
    let mut f = base();
    f.answers.insert("begin", Err(()));
    let r = pollster::block_on(find_rental(&f, &who(), "r1".into()));
    assert!(matches!(r, Outcome::Committed(_)));
    assert!(f.has("query - rentals.find_mine") && !f.has("begin") && !f.has("commit"));
}
#[test]
fn overflow_rolls_back() {
    let mut f = base();
    f.answers.insert("rentals.find_items", Ok(json!([{"price": "79228162514264337593543950335", "is_free": 0}])));
    f.answers.insert("members.find_discount", Ok(json!([{"amount": "-79228162514264337593543950335"}])));
    assert_eq!(back(run(&f)), ("CALC_ERROR".into(), Why::Failed));
    assert!(f.has("ended rental.return_rental CALC_ERROR rental.am:1") && f.has_end("called rental.am:32"));
}
/// The caller sees one code; the log tells the two places apart and keeps the first failure.
#[test]
fn the_log_names_the_line_of_the_script() {
    let mut f = base();
    f.answers.insert("rentals.find_for_update", Ok(json!([{"id": "r1", "due_at": "2026-12-20 10:00:00", "is_returned": 1}])));
    assert_eq!(back(run(&f)).0, "ALREADY_RETURNED");
    assert!(f.has("ended rental.return_rental ALREADY_RETURNED rental.am:16"));
    let mut f = base();
    f.answers.insert("rentals.mark_returned", Ok(json!(0)));
    assert_eq!(back(run(&f)).0, "ALREADY_RETURNED");
    assert!(f.has("ended rental.return_rental ALREADY_RETURNED rental.am:36"));
    let mut f = base();
    f.answers.insert("rentals.find_items", Err(()));
    assert_eq!(back(run(&f)).0, "ITEMS_READ_FAILED");
    assert!(f.has("ended rental.return_rental ITEMS_READ_FAILED rental.am:21 BROKEN"));
    f.answers.insert("rentals.find_items", Ok(json!([{"price": "x", "is_free": 0}])));
    run(&f);
    assert!(f.has("ended rental.return_rental ITEMS_READ_FAILED rental.am:21 RESULT_SHAPE_DIFFERS"));
}
#[test]
fn external_library_and_branches() {
    let f = base();
    let Outcome::Committed(r) = pollster::block_on(find_similar_members(&f, "홍길동".into())) else { panic!() };
    assert_eq!(json!(r), json!({"count": "2", "members": [{"id": "1", "grade": "SAME"}, {"id": "2", "grade": "CLOSE"}]}));
}
#[test]
fn futures_can_move_between_threads() {
    fn send<T: Send>(_: T) {}
    let f = base();
    let who = who();
    send(return_rental(&f, &who, "r1".into()));
}
#[test]
fn json_name_styles() {
    assert_eq!(snake_keys(json!([{"invoiceId": {"dueAt": 1}}])), json!([{"invoice_id": {"due_at": 1}}]));
    assert_eq!(camel_keys(json!([{"invoice_id": {"due_at": 1}}])), json!([{"invoiceId": {"dueAt": 1}}]));
}
#[test]
fn database_time_is_utc() {
    let mut f = base();
    // 15:00 UTC is already the 21st in Korea, so the 23rd is two days late.
    f.answers.insert("rentals.find_for_update", Ok(json!([{"id": "r1", "due_at": "2026-12-20 15:00:00", "is_returned": 0}])));
    assert_eq!(fee(&f), dec!(201));
    // A DATE stays that day in Korea.
    f.answers.insert("rentals.find_for_update", Ok(json!([{"id": "r1", "due_at": "2026-12-20", "is_returned": 0}])));
    assert_eq!(fee(&f), dec!(302));
}
#[test]
fn database_text_forms() {
    let mut f = base();
    // The connector writes DATETIME with a T and drops zero seconds.
    for due in ["2026-12-20T01:00", "2026-12-20T01:00:00", "2026-12-20T01:00:00.123", "2026-12-20 01:00:00"] {
        f.answers.insert("rentals.find_for_update", Ok(json!([{"id": "r1", "due_at": due, "is_returned": 0}])));
        assert_eq!(fee(&f), dec!(302), "{due}");
    }
    // DECIMAL(20,8) may come in scientific form.
    for (price, want) in [("0E-8", dec!(0)), ("1E-8", dec!(0)), ("1.005E+3", dec!(302)), ("1005.00000000", dec!(302)), ("1005.000000000000000000000000000000", dec!(302)), ("0.000000000000000000000000000000", dec!(0))] {
        f.answers.insert("rentals.find_items", Ok(json!([{"price": price, "is_free": 0}])));
        assert_eq!(fee(&f), want, "{price}");
    }
    for bad in ["", ".", "0.000000000000000000000000000001", "E", "1E", "x", "1.23456789012345678901234567890E1"] {
        f.answers.insert("rentals.find_items", Ok(json!([{"price": bad, "is_free": 0}])));
        assert_eq!(back(run(&f)), ("ITEMS_READ_FAILED".into(), Why::Failed), "{bad}");
    }
}
#[test]
fn numbers_keep_their_type_for_the_database() {
    assert_eq!(db_number(dec!(10.00)), json!({"type": "long", "value": "10"}));
    assert_eq!(db_number(dec!(-0.50)), json!({"type": "decimal", "value": "-0.5"}));
    assert_eq!(db_number(dec!(9223372036854775808)), json!({"type": "decimal", "value": "9223372036854775808"}));
}
