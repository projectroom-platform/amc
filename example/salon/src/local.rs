//! Connects the generated code to this computer: a SQLite file and three made-up customers.
//! For trying things out only. In a real service, write these two parts for your own database and login.
use rusqlite::{Connection, params_from_iter, types::Value as Cell};
use salon::common::{
    am_router::{HeaderMap, Host, Login, Profile, Response, refuse},
    am_runtime::{CommitError, Datetime, GateError, Gates, Params, Rollback, Value, json},
    am_sql,
};
use std::{path::PathBuf, sync::{Mutex, MutexGuard}, time::Duration};

/// id, name, status
const CUSTOMERS: [(&str, &str, &str); 3] = [("mina", "Mina", "ACTIVE"), ("junho", "Junho", "ACTIVE"), ("sora", "Sora", "SUSPENDED")];

/// Where the database file is.
#[derive(Clone)]
pub struct Local(pub PathBuf);

impl Local {
    fn connect(&self) -> rusqlite::Result<Connection> {
        let db = Connection::open(&self.0)?;
        db.busy_timeout(Duration::from_secs(5))?;
        Ok(db)
    }
    /// Makes the table, and opens three times a day for the coming days.
    pub fn prepare(&self, now: Datetime) -> rusqlite::Result<()> {
        let db = self.connect()?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS slots (id TEXT PRIMARY KEY, starts_at TEXT NOT NULL, booked_user_id TEXT, booked_name TEXT, booked_at TEXT)",
        )?;
        let korea = chrono::FixedOffset::east_opt(9 * 3600).unwrap();
        for day in 1..=7 {
            let date = now.with_timezone(&korea).date_naive() + chrono::Days::new(day);
            for hour in [10, 13, 16] {
                let starts = date.and_hms_opt(hour, 0, 0).unwrap() - chrono::Duration::hours(9); // stored in UTC
                db.execute(
                    "INSERT OR IGNORE INTO slots (id, starts_at) VALUES (?, ?)",
                    [format!("{date}-{hour}"), starts.format("%Y-%m-%d %H:%M:%S").to_string()],
                )?;
            }
        }
        Ok(())
    }
}

/// Who is calling. A real service checks a token here and never trusts a plain header like this one.
impl Host for Local {
    type Gates = Db;
    async fn login(&self, headers: &HeaderMap) -> Result<Login, Response> {
        let id = headers.get("x-demo-customer").and_then(|v| v.to_str().ok()).unwrap_or("");
        match CUSTOMERS.iter().find(|c| c.0 == id) {
            Some(c) => Ok(Login { user_id: c.0.into(), session_id: "local".into() }),
            None => Err(refuse(axum::http::StatusCode::UNAUTHORIZED, "AUTH_REQUIRED")),
        }
    }
    async fn profile(&self, _: &HeaderMap, login: &Login) -> Result<Profile, Response> {
        let (id, name, status) = CUSTOMERS.into_iter().find(|c| c.0 == login.user_id).unwrap();
        Ok(Profile { email: format!("{id}@example.com"), email_verified: true, display_name: name.into(), status: status.into(), role: "USER".into() })
    }
    async fn open(&self, _: &HeaderMap) -> Result<Db, Response> {
        let db = self.connect().map_err(|_| refuse(axum::http::StatusCode::SERVICE_UNAVAILABLE, "DB_UNAVAILABLE"))?;
        Ok(Db(Mutex::new(db)))
    }
}

/// One connection for one request. The generated code reaches the outside only through these functions.
pub struct Db(Mutex<Connection>);

impl Db {
    fn db(&self) -> MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

fn failed(e: rusqlite::Error) -> GateError {
    println!("  database: {e}");
    GateError::Failed("DB_QUERY_FAILED".into())
}

/// The SQL is written for MySQL. SQLite has no `FOR UPDATE`; it does not need one, because `BEGIN IMMEDIATE`
/// already keeps every other writer waiting.
fn prepare(id: &str, params: &Params) -> Result<(String, Vec<Cell>), GateError> {
    let (sql, values) = am_sql::prepare(id, params).ok_or(GateError::Failed("PARAMETER_MISSING".into()))?;
    let cells = values.into_iter().map(|v| match v {
        Value::String(s) => Cell::Text(s),
        Value::Bool(b) => Cell::Integer(b.into()),
        // A number comes as {"type": "long", "value": "302"}.
        Value::Object(n) => {
            let text = n["value"].as_str().unwrap_or("").to_string();
            if n["type"] == "long" { text.parse().map_or(Cell::Null, Cell::Integer) } else { Cell::Text(text) }
        }
        _ => Cell::Null,
    });
    Ok((sql.trim_end().trim_end_matches("FOR UPDATE").to_string(), cells.collect()))
}

impl Gates for Db {
    async fn begin(&self) -> Result<String, GateError> {
        self.db().execute_batch("BEGIN IMMEDIATE").map_err(failed)?;
        Ok("local".into())
    }
    async fn commit(&self, _: &str) -> Result<(), CommitError> {
        self.db().execute_batch("COMMIT").map_err(|_| CommitError::Unknown)
    }
    async fn rollback(&self, _: &str) {
        let _ = self.db().execute_batch("ROLLBACK");
    }
    async fn query(&self, _: Option<&str>, id: &str, params: Params, _: bool) -> Result<Vec<Value>, GateError> {
        let (sql, cells) = prepare(id, &params)?;
        let db = self.db();
        let mut statement = db.prepare(&sql).map_err(failed)?;
        let names: Vec<String> = statement.column_names().into_iter().map(String::from).collect();
        let rows = statement.query_map(params_from_iter(cells), |row| {
            names.iter().enumerate().map(|(i, name)| {
                let value = match row.get(i)? {
                    Cell::Null => Value::Null,
                    Cell::Integer(n) => json!(n),
                    Cell::Real(n) => json!(n.to_string()),
                    Cell::Text(s) => json!(s),
                    Cell::Blob(_) => Value::Null,
                };
                Ok((name.clone(), value))
            }).collect::<rusqlite::Result<Params>>()
        });
        rows.map_err(failed)?.map(|r| r.map(Value::Object).map_err(failed)).collect()
    }
    async fn execute(&self, _: &str, id: &str, params: Params) -> Result<u64, GateError> {
        let (sql, cells) = prepare(id, &params)?;
        self.db().execute(&sql, params_from_iter(cells)).map(|n| n as u64).map_err(failed)
    }
    async fn request(&self, target: &str, _: Params) -> Result<Value, GateError> {
        println!("  {target} is not connected");
        Err(GateError::Failed("NOT_CONNECTED".into()))
    }
    fn ignored(&self, what: &str, at: &str, cause: &str) {
        println!("  passed over {what} at {at}: {cause}");
    }
    /// Shows which line of the .am file ended a task.
    fn ended(&self, task: &str, r: &Rollback) {
        println!("  {task} rolled back: {} at {}", r.code, r.at);
    }
}
