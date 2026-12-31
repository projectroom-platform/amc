//! Fake database and modules shared by the tests.
#![allow(dead_code)]
use rental::common::{am_runtime::*, am_sql};
use std::{collections::HashMap, sync::Mutex};

#[derive(Default)]
pub struct Fake {
    pub answers: HashMap<&'static str, Result<Value, ()>>,
    /// Requests whose answer never comes.
    pub lost: Vec<&'static str>,
    pub log: Mutex<Vec<String>>,
    pub at: Mutex<Option<Datetime>>,
}
impl Fake {
    pub fn note(&self, s: String) {
        self.log.lock().unwrap().push(s);
    }
    fn answer(&self, id: &str) -> Result<Value, GateError> {
        self.answers.get(id).unwrap_or_else(|| panic!("no answer for {id}")).clone().map_err(|_| GateError::Failed("BROKEN".into()))
    }
    pub fn has_end(&self, s: &str) -> bool {
        self.log.lock().unwrap().iter().any(|l| l.ends_with(s))
    }
    pub fn has(&self, s: &str) -> bool {
        self.log.lock().unwrap().iter().any(|l| l.starts_with(s))
    }
}
impl Gates for Fake {
    async fn begin(&self) -> Result<String, GateError> {
        self.note("begin".into());
        self.answer("begin").map(|_| "tx1".into())
    }
    async fn commit(&self, tx: &str) -> Result<(), CommitError> {
        self.note(format!("commit {tx}"));
        match self.answers["commit"] {
            Ok(Value::Null) => Err(CommitError::Unknown),
            Ok(_) => Ok(()),
            Err(_) => Err(CommitError::Failed),
        }
    }
    async fn rollback(&self, tx: &str) {
        self.note(format!("rollback {tx}"));
    }
    async fn query(&self, tx: Option<&str>, id: &str, p: Params, _one: bool) -> Result<Vec<Value>, GateError> {
        let (_, v) = am_sql::prepare(id, &p).ok_or_else(|| GateError::Failed("PARAMETER_MISSING".into()))?;
        self.note(format!("query {} {id} {}", tx.unwrap_or("-"), json!(v)));
        Ok(self.answer(id)?.as_array().unwrap().clone())
    }
    async fn execute(&self, tx: &str, id: &str, p: Params) -> Result<u64, GateError> {
        let (_, v) = am_sql::prepare(id, &p).ok_or_else(|| GateError::Failed("PARAMETER_MISSING".into()))?;
        self.note(format!("execute {tx} {id} {}", json!(v)));
        Ok(self.answer(id)?.as_u64().unwrap())
    }
    async fn request(&self, target: &str, p: Params) -> Result<Value, GateError> {
        self.note(format!("request {target} {}", json!(p)));
        if self.lost.contains(&target) {
            return Err(GateError::Unknown("TIMEOUT".into()));
        }
        self.answer(target)
    }
    fn now(&self) -> Datetime {
        self.at.lock().unwrap().unwrap_or_else(|| "2026-12-23T00:00:00Z".parse().unwrap())
    }
    fn ignored(&self, what: &str, at: &str, cause: &str) {
        self.note(format!("ignored {what} {at} {cause}"));
    }
    fn ended(&self, task: &str, r: &Rollback) {
        let called: String = r.called.iter().map(|at| format!(" called {at}")).collect();
        self.note(format!("ended {task} {} {} {}{called}", r.code, r.at, r.cause));
    }
}

pub fn base() -> Fake {
    let mut f = Fake::default();
    f.answers = HashMap::from([
        ("begin", Ok(json!(1))),
        ("commit", Ok(json!(1))),
        ("rentals.find_for_update", Ok(json!([{"id": "r1", "due_at": "2026-12-20 10:00:00", "is_returned": 0}]))),
        ("rentals.find_items", Ok(json!([{"price": "1005", "is_free": 0}, {"price": 900, "is_free": 1}]))),
        ("rentals.mark_returned", Ok(json!(1))),
        ("members.find_discount", Ok(json!([]))),
        ("members.find_all", Ok(json!([{"id": "1", "name": "홍길동"}, {"id": "2", "name": "홍길순"}, {"id": "3", "name": "김철수"}]))),
        ("billing.invoice.create", Ok(json!({"invoiceId": "i1", "extra": true}))),
        ("rentals.find_mine", Ok(json!([{"id": "r1", "due_at": "2026-12-20 10:00:00", "is_returned": 0}]))),
        ("rentals.cancel", Ok(json!(1))),
        ("rentals.change_due", Ok(json!(1))),
        ("rentals.find_state", Ok(json!([{"id": "r1", "is_returned": 0}]))),
        ("notices.find_all", Ok(json!([]))),
        ("kv.delete", Ok(json!(true))),
        ("log.write", Ok(json!(true))),
    ]);
    f
}
