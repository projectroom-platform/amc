//! Common library for code generated from .am files. Language 0.1.
//! The project supplies one type that implements `Gates`; nothing else here talks to the outside.
#![allow(dead_code)]
use std::{any::Any, future::Future, sync::{Mutex, OnceLock}};

pub use chrono::{DateTime, FixedOffset};
use chrono::{Datelike, Days, Months, NaiveDate, NaiveDateTime, NaiveTime, SubsecRound, TimeZone};
pub use rust_decimal::{Decimal, dec};
use rust_decimal::{RoundingStrategy, prelude::ToPrimitive};
use serde::{Deserialize, Deserializer, Serialize, de::DeserializeOwned};
pub use serde_json::{Map, Value, json};

pub type Datetime = DateTime<FixedOffset>;
pub type Params = Map<String, Value>;

/// An outside call did not succeed. Holds the code of the failure, such as `DB_QUERY_FAILED`.
/// It goes to the log, so never put a message or a value in it.
#[derive(Debug)]
pub enum GateError {
    /// Certainly not done. When in doubt use `Unknown`.
    Failed(String),
    /// No answer that can be read came back: it may or may not have been done.
    /// It reaches `unknown:` of a request declared `or unknown`, and `fail:` of any other.
    Unknown(String),
}
impl GateError {
    pub fn code(&self) -> &str {
        match self {
            GateError::Failed(c) | GateError::Unknown(c) => c,
        }
    }
}
/// `Err("CODE".into())` in a wrapper says that it was not done.
impl From<String> for GateError {
    fn from(code: String) -> GateError {
        GateError::Failed(code)
    }
}
impl From<&str> for GateError {
    fn from(code: &str) -> GateError {
        GateError::Failed(code.to_string())
    }
}
/// It may be the answer that could not be read.
impl From<serde_json::Error> for GateError {
    fn from(_: serde_json::Error) -> GateError {
        GateError::Unknown("JSON_INVALID".to_string())
    }
}
/// Why a commit did not return normally.
#[derive(Debug)]
pub enum CommitError {
    /// Certainly nothing was applied. When in doubt use `Unknown`.
    Failed,
    /// It may or may not have been applied.
    Unknown,
}
/// Where in the script the `rollback` stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Why {
    /// A business decision.
    Refused,
    /// `none:` of a `read one`.
    Missing,
    /// `fail:`, a calculation that cannot be done, or the transaction itself.
    Failed,
    /// `unknown:` of a request: something outside may have been done although this task was not.
    Unknown,
}
#[derive(Debug, PartialEq)]
pub struct Rollback {
    pub code: String,
    pub why: Why,
    /// The line of the script, such as `rental.am:34`. For the log, not for the caller.
    pub at: &'static str,
    /// Inside `fail:` and `unknown:`, the code of the call that failed.
    pub cause: String,
    /// The lines that called the defs it happened in, innermost first.
    pub called: Vec<&'static str>,
}
impl Rollback {
    pub fn at(mut self, at: &'static str) -> Rollback {
        if self.at.is_empty() {
            self.at = at;
        }
        self
    }
    pub fn because(mut self, e: &GateError) -> Rollback {
        self.cause = e.code().to_string();
        self
    }
}
/// Gives a calculation that cannot be done its line of the script.
pub trait At {
    fn at(self, at: &'static str) -> Self;
    /// The line that called the def.
    fn called(self, at: &'static str) -> Self;
}
impl<T> At for Result<T, Rollback> {
    fn at(self, at: &'static str) -> Self {
        self.map_err(|r| r.at(at))
    }
    fn called(self, at: &'static str) -> Self {
        self.map_err(|mut r| {
            r.called.push(at);
            r
        })
    }
}
#[derive(Debug, PartialEq)]
pub enum Outcome<T> {
    Committed(T),
    RolledBack(Rollback),
    Unknown,
}

/// The logged-in user of this request. Only a verified token may produce it.
#[derive(Clone, Debug)]
pub struct Login {
    pub user_id: String,
    pub session_id: String,
}
/// What the login service knows about the user. Loaded only for tasks that read it.
#[derive(Clone, Debug)]
pub struct Profile {
    pub email: String,
    pub email_verified: bool,
    pub display_name: String,
    pub status: String,
    pub role: String,
}

/// The only way out of generated code. `begin` comes just before the first SQL of a task that
/// changes or locks rows; a task that only reads has neither `begin` nor `commit`.
pub trait Gates: Sync {
    fn begin(&self) -> impl Future<Output = Result<String, GateError>> + Send;
    fn commit(&self, tx: &str) -> impl Future<Output = Result<(), CommitError>> + Send;
    fn rollback(&self, tx: &str) -> impl Future<Output = ()> + Send;
    /// All rows of a SELECT (every page), each an object keyed by the names in `-- out:`.
    /// Numbers in `params` are `{"type": "long" | "decimal", "value": "302"}`; pass them on as they are.
    /// `id` is `file.name`; `am_sql::prepare` gives its text and values.
    /// `one` is a hint: two rows are enough to decide. `tx` is `None` when the task only reads.
    fn query(&self, tx: Option<&str>, id: &str, params: Params, one: bool) -> impl Future<Output = Result<Vec<Value>, GateError>> + Send;
    /// Affected row count.
    fn execute(&self, tx: &str, id: &str, params: Params) -> impl Future<Output = Result<u64, GateError>> + Send;
    /// Provider or module call. `target` is the dotted name after `request`; its parts after the
    /// first dot and all JSON names are already in `markPaid` style.
    fn request(&self, target: &str, params: Params) -> impl Future<Output = Result<Value, GateError>> + Send;
    /// The server clock. Tests replace it; nothing else should.
    fn now(&self) -> Datetime {
        chrono::Utc::now().fixed_offset()
    }
    /// A failure passed over with `ignore`, or with a default value in `fail:` or `unknown:`. `at` is the line of the script, `cause` the code of the failure.
    fn ignored(&self, what: &str, at: &str, cause: &str);
    /// A task that did not commit; for the log. `OUTCOME_UNKNOWN` when nobody knows whether it did.
    fn ended(&self, task: &str, r: &Rollback);
}

/// The one transaction of a task. It opens at the first SQL, so nothing before that holds a connection.
/// A task that only reads needs none.
#[derive(Default)]
pub struct Tx {
    id: OnceLock<String>,
    reads: bool,
}
impl Tx {
    pub fn reads_only() -> Tx {
        Tx { reads: true, ..Tx::default() }
    }
    async fn open<G: Gates>(&self, g: &G) -> Result<&str, GateError> {
        if self.id.get().is_none() {
            let new = g.begin().await?;
            // SQL runs one after another, so nobody else can have set it meanwhile.
            let _ = self.id.set(new);
        }
        self.id.get().map(String::as_str).ok_or_else(|| "TRANSACTION_MISSING".into())
    }
    async fn query<G: Gates>(&self, g: &G, id: &str, p: Params, one: bool) -> Result<Vec<Value>, GateError> {
        let tx = if self.reads { None } else { Some(self.open(g).await?) };
        g.query(tx, id, p, one).await
    }
    pub async fn commit<G: Gates>(&self, g: &G) -> Result<(), CommitError> {
        match self.id.get() {
            Some(id) => g.commit(id).await,
            None => Ok(()),
        }
    }
    pub async fn rollback<G: Gates>(&self, g: &G) {
        if let Some(id) = self.id.get() {
            g.rollback(id).await;
        }
    }
}
fn end(code: &str, why: Why) -> Rollback {
    Rollback { code: code.to_string(), why, at: "", cause: String::new(), called: Vec::new() }
}
pub fn rollback(code: &str) -> Rollback {
    end(code, Why::Refused)
}
pub fn missing(code: &str) -> Rollback {
    end(code, Why::Missing)
}
pub fn failed(code: &str) -> Rollback {
    end(code, Why::Failed)
}
pub fn unknown(code: &str) -> Rollback {
    end(code, Why::Unknown)
}
pub fn ended<G: Gates, T>(g: &G, task: &str, at: &'static str, outcome: &Outcome<T>) {
    match outcome {
        Outcome::Committed(_) => {}
        Outcome::RolledBack(r) => g.ended(task, r),
        Outcome::Unknown => g.ended(task, &failed("OUTCOME_UNKNOWN").at(at)),
    }
}
/// Korean time, in microseconds: the finest a MySQL column can keep.
pub fn now<G: Gates>(g: &G) -> Datetime {
    local(g.now()).trunc_subsecs(6)
}
pub fn params(v: Vec<(&str, Value)>) -> Params {
    v.into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}
/// MySQL text in UTC, the same reading rule as `de_datetime`.
pub fn db_time(t: Datetime) -> Value {
    Value::String(t.naive_utc().format("%Y-%m-%d %H:%M:%S%.f").to_string())
}
/// `invoice_id` -> `invoiceId`, at every depth.
pub fn camel_keys(v: Value) -> Value {
    match v {
        Value::Object(m) => Value::Object(
            m.into_iter()
                .map(|(k, v)| {
                    let mut p = k.split('_');
                    let mut n = p.next().unwrap_or("").to_string();
                    for w in p {
                        n.extend(w.chars().take(1).map(|c| c.to_ascii_uppercase()));
                        n.extend(w.chars().skip(1));
                    }
                    (n, camel_keys(v))
                })
                .collect(),
        ),
        Value::Array(a) => Value::Array(a.into_iter().map(camel_keys).collect()),
        v => v,
    }
}
/// `invoiceId` -> `invoice_id`, at every depth.
pub fn snake_keys(v: Value) -> Value {
    match v {
        Value::Object(m) => Value::Object(
            m.into_iter()
                .map(|(k, v)| {
                    let mut n = String::new();
                    for c in k.chars() {
                        if c.is_ascii_uppercase() {
                            n.push('_');
                        }
                        n.push(c.to_ascii_lowercase());
                    }
                    (n, snake_keys(v))
                })
                .collect(),
        ),
        Value::Array(a) => Value::Array(a.into_iter().map(snake_keys).collect()),
        v => v,
    }
}
/// A number keeps its type on the way to the database: `LIMIT` refuses text.
pub fn db_number(v: Decimal) -> Value {
    let v = v.normalize();
    match if v.scale() == 0 { v.to_i64() } else { None } {
        Some(n) => json!({"type": "long", "value": n.to_string()}),
        None => json!({"type": "decimal", "value": v.to_string()}),
    }
}
/// Plain or scientific text (`0E-8`), never rounded.
fn read_number(s: &str) -> Option<Decimal> {
    // MySQL fills every decimal place, so DECIMAL(40,30) writes 1.5 with 29 extra zeros.
    let s = if s.contains('.') && !s.contains(['e', 'E']) && !s.ends_with('.') { s.trim_end_matches('0').trim_end_matches('.') } else { s };
    match s.split_once(['e', 'E']) {
        None => Decimal::from_str_exact(s).ok(),
        Some((base, _)) => Decimal::from_str_exact(base).and_then(|_| Decimal::from_scientific(s)).ok(),
    }
}
fn decode<T: DeserializeOwned>(v: Value) -> Result<T, GateError> {
    serde_json::from_value(v).map_err(|_| GateError::Unknown("RESULT_SHAPE_DIFFERS".into()))
}
pub async fn read_one<G: Gates, T: DeserializeOwned>(g: &G, tx: &Tx, id: &str, p: Params) -> Result<Option<T>, GateError> {
    let mut rows = tx.query(g, id, p, true).await?;
    if rows.len() > 1 {
        return Err(GateError::Failed("MORE_THAN_ONE_ROW".into()));
    }
    rows.pop().map(decode).transpose()
}
pub async fn read_many<G: Gates, T: DeserializeOwned>(g: &G, tx: &Tx, id: &str, p: Params) -> Result<Vec<T>, GateError> {
    tx.query(g, id, p, false).await?.into_iter().map(decode).collect()
}
pub async fn write<G: Gates>(g: &G, tx: &Tx, id: &str, p: Params) -> Result<u64, GateError> {
    g.execute(tx.open(g).await?, id, p).await
}
pub async fn request<G: Gates, T: DeserializeOwned>(g: &G, target: &str, p: Params) -> Result<T, GateError> {
    decode(snake_keys(g.request(target, p).await?))
}
/// `or none`: null means there is nothing.
pub async fn request_maybe<G: Gates, T: DeserializeOwned>(g: &G, target: &str, p: Params) -> Result<Option<T>, GateError> {
    match g.request(target, p).await? {
        Value::Null => Ok(None),
        v => decode(snake_keys(v)).map(Some),
    }
}
pub async fn request_maybe_value<G: Gates, T: DeserializeOwned>(g: &G, target: &str, p: Params) -> Result<Option<T>, GateError> {
    match g.request(target, p).await? {
        Value::Null => Ok(None),
        v => decode(json!({"value": v})).map(Some),
    }
}
/// For results that are a single value, not an object.
pub async fn request_value<G: Gates, T: DeserializeOwned>(g: &G, target: &str, p: Params) -> Result<T, GateError> {
    decode(json!({"value": g.request(target, p).await?}))
}

// ---- inside a `rust` function with `or fail` ----
/// One client for the whole program, made the first time it is needed.
pub fn shared<T: Send + Sync + 'static, E>(make: impl FnOnce() -> Result<T, E>) -> Result<&'static T, E> {
    static ALL: Mutex<Vec<&'static (dyn Any + Send + Sync)>> = Mutex::new(Vec::new());
    let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(x) = all.iter().find_map(|x| x.downcast_ref::<T>()) {
        return Ok(x);
    }
    let new: &'static T = Box::leak(Box::new(make()?));
    all.push(new);
    Ok(new)
}
/// The JSON of a value with names in `spentOn` style, as other programs write them.
pub fn camel<T: Serialize>(v: &T) -> Value {
    camel_keys(json!(v))
}
/// Seconds, counts and the like: a number with a fraction is refused.
pub fn whole_number(v: Decimal) -> Result<i64, GateError> {
    if v.fract().is_zero() { v.to_i64() } else { None }.ok_or_else(|| "NUMBER_NOT_WHOLE".into())
}
/// Used by am_wrapper.rs.
pub fn arg<T: DeserializeOwned>(p: &Params, name: &str) -> Result<T, GateError> {
    decode(snake_keys(p.get(name).cloned().unwrap_or(Value::Null)))
}
pub fn out<T: Serialize>(v: &T) -> Result<Value, GateError> {
    Ok(serde_json::to_value(v)?)
}

// ---- values coming in ----
/// `read body`. A time must say its zone or be only a date: a screen in Korea and a UTC database would
/// read a bare `2026-12-20T10:00` differently. `times` tells where the datetimes are.
pub fn input<T: DeserializeOwned>(v: Value, times: &[&str]) -> Result<T, String> {
    fn clear(v: &Value, path: &str) -> bool {
        if let Value::Array(a) = v {
            return a.iter().all(|x| clear(x, path));
        }
        match path.split_once('.') {
            Some((k, rest)) => v.get(k).is_some_and(|x| clear(x, rest)),
            None => v.get(path).and_then(|x| x.as_str()).is_some_and(|s| {
                DateTime::parse_from_rfc3339(s).is_ok() || NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok()
            }),
        }
    }
    let v = snake_keys(v);
    if times.iter().all(|t| clear(&v, t)) { decode(v).ok() } else { None }.ok_or_else(|| "JSON_INVALID".to_string())
}
pub fn de_number<'de, D: Deserializer<'de>>(d: D) -> Result<Decimal, D::Error> {
    use serde::de::Error;
    let s = match Value::deserialize(d)? {
        Value::String(s) => s,
        Value::Number(n) => n.to_string(),
        _ => return Err(D::Error::custom("number expected")),
    };
    read_number(&s).ok_or_else(|| D::Error::custom("number expected"))
}
pub fn de_bool<'de, D: Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    use serde::de::Error;
    match Value::deserialize(d)? {
        Value::Bool(b) => Ok(b),
        Value::Number(n) if n.as_i64() == Some(0) => Ok(false),
        Value::Number(n) if n.as_i64() == Some(1) => Ok(true),
        Value::String(s) if s == "0" => Ok(false),
        Value::String(s) if s == "1" => Ok(true),
        _ => Err(D::Error::custom("bool expected")),
    }
}
pub fn de_datetime<'de, D: Deserializer<'de>>(d: D) -> Result<Datetime, D::Error> {
    use serde::de::Error;
    let s = String::deserialize(d)?;
    if let Ok(t) = DateTime::parse_from_rfc3339(&s) {
        return Ok(t);
    }
    // MySQL text without a time zone is UTC. A DATE has no time, so it stays that day in Korea.
    if let Ok(d) = NaiveDate::parse_from_str(&s, "%Y-%m-%d") {
        return kst().from_local_datetime(&d.and_time(NaiveTime::MIN)).single().ok_or_else(|| D::Error::custom("datetime expected"));
    }
    // Java drops the seconds when they are 0: `2026-12-20T01:00`.
    let n = ["%Y-%m-%d %H:%M:%S%.f", "%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%dT%H:%M"]
        .iter()
        .find_map(|f| NaiveDateTime::parse_from_str(&s, f).ok())
        .ok_or_else(|| D::Error::custom("datetime expected"))?;
    Some(local(n.and_utc().fixed_offset())).ok_or_else(|| D::Error::custom("datetime expected"))
}

// ---- arithmetic: failure becomes rollback "CALC_ERROR" ----
fn calc<T>(v: Option<T>) -> Result<T, Rollback> {
    v.ok_or_else(|| failed("CALC_ERROR"))
}
pub fn add(a: Decimal, b: Decimal) -> Result<Decimal, Rollback> {
    calc(a.checked_add(b))
}
pub fn sub(a: Decimal, b: Decimal) -> Result<Decimal, Rollback> {
    calc(a.checked_sub(b))
}
pub fn mul(a: Decimal, b: Decimal) -> Result<Decimal, Rollback> {
    calc(a.checked_mul(b))
}
pub fn div(a: Decimal, b: Decimal) -> Result<Decimal, Rollback> {
    calc(a.checked_div(b))
}
pub fn remainder(a: Decimal, b: Decimal) -> Result<Decimal, Rollback> {
    calc(a.checked_rem(b))
}
fn whole(v: Decimal) -> Result<u32, Rollback> {
    calc(if v.fract().is_zero() { v.to_u32() } else { None })
}
fn round(v: Decimal, digits: Decimal, s: RoundingStrategy) -> Result<Decimal, Rollback> {
    let d = whole(digits)?;
    calc((d <= 28).then(|| v.round_dp_with_strategy(d, s)))
}
pub fn round_half_up(v: Decimal, digits: Decimal) -> Result<Decimal, Rollback> {
    round(v, digits, RoundingStrategy::MidpointAwayFromZero)
}
pub fn round_up(v: Decimal, digits: Decimal) -> Result<Decimal, Rollback> {
    round(v, digits, RoundingStrategy::AwayFromZero)
}
pub fn round_down(v: Decimal, digits: Decimal) -> Result<Decimal, Rollback> {
    round(v, digits, RoundingStrategy::ToZero)
}
pub fn min(a: Decimal, b: Decimal) -> Result<Decimal, Rollback> {
    Ok(a.min(b))
}
pub fn max(a: Decimal, b: Decimal) -> Result<Decimal, Rollback> {
    Ok(a.max(b))
}
pub fn abs(a: Decimal) -> Result<Decimal, Rollback> {
    Ok(a.abs())
}

// ---- text ----
pub fn len(t: String) -> Result<Decimal, Rollback> {
    Ok(Decimal::from(t.chars().count()))
}
pub fn concat(a: String, b: String) -> Result<String, Rollback> {
    Ok(a + &b)
}
/// `a/b`. Different pairs never give the same key: a `/` inside `a` is written as `%2F`.
pub fn join_key(a: String, b: String) -> Result<String, Rollback> {
    Ok(format!("{}/{b}", a.replace('%', "%25").replace('/', "%2F")))
}
pub fn substring(t: String, start: Decimal, count: Decimal) -> Result<String, Rollback> {
    Ok(t.chars().skip(whole(start)? as usize).take(whole(count)? as usize).collect())
}
pub fn contains(t: String, part: String) -> Result<bool, Rollback> {
    Ok(t.contains(&part))
}
pub fn starts_with(t: String, part: String) -> Result<bool, Rollback> {
    Ok(t.starts_with(&part))
}
pub fn upper(t: String) -> Result<String, Rollback> {
    Ok(t.to_uppercase())
}
pub fn lower(t: String) -> Result<String, Rollback> {
    Ok(t.to_lowercase())
}
pub fn trim(t: String) -> Result<String, Rollback> {
    Ok(t.trim().to_string())
}
pub fn number_to_text(v: Decimal) -> Result<String, Rollback> {
    Ok(v.normalize().to_string())
}
pub fn text_to_number(t: String) -> Result<Decimal, Rollback> {
    calc(Decimal::from_str_exact(&t).ok())
}

// ---- dates, always in Korean time ----
fn kst() -> FixedOffset {
    FixedOffset::east_opt(9 * 3600).expect("fixed offset")
}
fn local(t: Datetime) -> Datetime {
    t.with_timezone(&kst())
}
fn midnight(d: NaiveDate) -> Result<Datetime, Rollback> {
    calc(kst().from_local_datetime(&d.and_time(NaiveTime::MIN)).single())
}
pub fn days_between(a: Datetime, b: Datetime) -> Result<Decimal, Rollback> {
    Ok(Decimal::from((local(b).date_naive() - local(a).date_naive()).num_days()))
}
pub fn add_days(t: Datetime, n: Decimal) -> Result<Datetime, Rollback> {
    let d = Days::new(whole(n.abs())? as u64);
    let t = local(t);
    calc(if n.is_sign_negative() { t.checked_sub_days(d) } else { t.checked_add_days(d) })
}
pub fn add_months(t: Datetime, n: Decimal) -> Result<Datetime, Rollback> {
    let m = Months::new(whole(n.abs())?);
    let t = local(t);
    calc(if n.is_sign_negative() { t.checked_sub_months(m) } else { t.checked_add_months(m) })
}
pub fn start_of_day(t: Datetime) -> Result<Datetime, Rollback> {
    midnight(local(t).date_naive())
}
pub fn start_of_month(t: Datetime) -> Result<Datetime, Rollback> {
    midnight(calc(local(t).date_naive().with_day(1))?)
}
pub fn date_text(t: Datetime) -> Result<String, Rollback> {
    Ok(local(t).format("%Y-%m-%d").to_string())
}

// ---- lists ----
pub fn count<T>(v: &[T]) -> Decimal {
    Decimal::from(v.len())
}
pub fn append<T>(mut v: Vec<T>, x: T) -> Vec<T> {
    v.push(x);
    v
}
