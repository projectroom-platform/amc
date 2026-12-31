//! Common part of the routers generated from controller/*.am.
//! The project supplies one type that implements `Host`; the doors themselves are generated.
#![allow(dead_code)]
pub use super::am_runtime::{Login, Profile};
pub use super::am_runtime::input;
use super::am_runtime::{Gates, Outcome, Value, Why, camel_keys};
pub use axum::{
    Router,
    extract::{Path, State},
    http::HeaderMap,
    response::Response,
    routing::{delete, get, post, put},
};
use axum::{Json, extract::rejection::JsonRejection, http::StatusCode, response::IntoResponse};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::json;
use std::{collections::BTreeMap, future::Future};

pub type PathValues = BTreeMap<String, String>;
pub type Body = Result<Json<Value>, JsonRejection>;

pub trait Host: Clone + Send + Sync + 'static {
    type Gates: Gates + Send;
    /// Checks the token of the request. `Err` is the refusal sent back, e.g. 401.
    /// Never take the user from the address, the body or a plain header.
    fn login(&self, headers: &HeaderMap) -> impl Future<Output = Result<Login, Response>> + Send;
    /// Looks up the user. Called only when the task reads more than the ids, and before its transaction.
    fn profile(&self, headers: &HeaderMap, login: &Login) -> impl Future<Output = Result<Profile, Response>> + Send;
    /// Prepares the database and other modules for one request.
    fn open(&self, headers: &HeaderMap) -> impl Future<Output = Result<Self::Gates, Response>> + Send;
}

pub fn refuse(status: StatusCode, code: &str) -> Response {
    (status, Json(json!({ "code": code }))).into_response()
}
/// Anything but the declared shape is refused before the task starts.
pub fn read_body<T: DeserializeOwned>(body: Body, times: &[&str]) -> Result<T, Response> {
    let Json(v) = body.map_err(|e| refuse(e.status(), "JSON_INVALID"))?;
    input(v, times).map_err(|code| refuse(StatusCode::BAD_REQUEST, &code))
}
/// The three outcomes of a task for another module. `Err` is the code it gets.
pub fn reply<T: Serialize>(outcome: Outcome<T>) -> Result<Value, String> {
    match outcome {
        Outcome::Committed(v) => serde_json::to_value(v).map(camel_keys).map_err(|_| "RESULT_INVALID".to_string()),
        // The caller must not take it for a plain refusal; the code of the script is in the log.
        Outcome::RolledBack(r) if r.why == Why::Unknown => Err("OUTCOME_UNKNOWN".to_string()),
        Outcome::RolledBack(r) => Err(r.code),
        Outcome::Unknown => Err("OUTCOME_UNKNOWN".to_string()),
    }
}
/// The three outcomes of a task as an HTTP answer.
pub fn answer<T: Serialize>(outcome: Outcome<T>) -> Response {
    match outcome {
        Outcome::Committed(v) => match serde_json::to_value(v) {
            Ok(v) => Json(camel_keys(v)).into_response(),
            Err(_) => refuse(StatusCode::INTERNAL_SERVER_ERROR, "RESULT_INVALID"),
        },
        // Only a real failure is 5xx, so that the platform counts it as one.
        Outcome::RolledBack(r) => match r.why {
            Why::Refused => refuse(StatusCode::CONFLICT, &r.code),
            Why::Missing => refuse(StatusCode::NOT_FOUND, &r.code),
            Why::Failed if r.code == "CALC_ERROR" => refuse(StatusCode::INTERNAL_SERVER_ERROR, &r.code),
            Why::Failed => refuse(StatusCode::SERVICE_UNAVAILABLE, &r.code),
            Why::Unknown => refuse(StatusCode::GATEWAY_TIMEOUT, &r.code),
        },
        Outcome::Unknown => refuse(StatusCode::GATEWAY_TIMEOUT, "OUTCOME_UNKNOWN"),
    }
}

/// Every `module` door of controller/*.am, for the registry in src/action.rs.
pub const ACTIONS: &[&str] = &["rental.check"];
/// `Err` is the code for the caller.
pub async fn action<G: Gates>(gates: &G, name: &str, args: Value) -> Result<Value, String> {
    match name {
        "rental.check" => crate::controller::rental::module_line_28(gates, args).await,
        _ => Err("ACTION_NOT_FOUND".to_string()),
    }
}
/// Every door of controller/*.am in one router. Merge it into the router of the app.
pub fn routes<H: Host>(host: H) -> Router {
    Router::new()
        .merge(crate::controller::notice::routes())
        .merge(crate::controller::rental::routes())
        .with_state(host)
}
