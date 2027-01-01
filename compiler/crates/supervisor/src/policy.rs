//! Restart policy record (`themis.supervisor_restart_policy.v1`) and the
//! bounded-backoff restart tracker.
//!
//! Numeric policy values are policy-declared: the artifact fixes the record
//! shape and fail-closed behaviour (a missing or invalid record stops restart
//! attempts with `REVO-ERR-RESTART-POLICY`). Health/probe timings and backoff
//! bounds are supplied separately by the caller (`RuntimeTiming`) because
//! version 0.0.1 fixes no numeric interval.

use crate::error::{Result, SupervisorError};
use crate::json::Json;
use crate::records::{check_record_identity_for_policy, parse_json_text};

pub const RECORD_KIND_RESTART_POLICY: &str = "themis.supervisor_restart_policy.v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureCondition {
    Unreachable,
    Unhealthy,
    ProcessExit,
}

impl FailureCondition {
    pub fn as_str(self) -> &'static str {
        match self {
            FailureCondition::Unreachable => "unreachable",
            FailureCondition::Unhealthy => "unhealthy",
            FailureCondition::ProcessExit => "process_exit",
        }
    }

    pub fn parse(s: &str) -> Option<FailureCondition> {
        match s {
            "unreachable" => Some(FailureCondition::Unreachable),
            "unhealthy" => Some(FailureCondition::Unhealthy),
            "process_exit" => Some(FailureCondition::ProcessExit),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Escalation {
    ParentSupervisor,
    FailClosedStop,
}

impl Escalation {
    pub fn as_str(self) -> &'static str {
        match self {
            Escalation::ParentSupervisor => "parent_supervisor",
            Escalation::FailClosedStop => "fail_closed_stop",
        }
    }

    pub fn parse(s: &str) -> Option<Escalation> {
        match s {
            "parent_supervisor" => Some(Escalation::ParentSupervisor),
            "fail_closed_stop" => Some(Escalation::FailClosedStop),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestartPolicy {
    pub policy_id: String,
    pub policy_source: String,
    pub max_restarts: i64,
    pub period_seconds: i64,
    pub restart_on: Vec<FailureCondition>,
    pub escalation: Escalation,
}

impl RestartPolicy {
    pub fn parse_json(text: &str) -> Result<RestartPolicy> {
        let v = parse_json_text(text).map_err(|e| SupervisorError::restart_policy(e.message))?;
        RestartPolicy::from_json(&v)
    }

    pub fn from_json(v: &Json) -> Result<RestartPolicy> {
        check_record_identity_for_policy(v, RECORD_KIND_RESTART_POLICY)?;
        let policy_id = req_policy_str(v, "policy_id")?;
        let policy_source = req_policy_str(v, "policy_source")?;
        let max_restarts = req_policy_int(v, "max_restarts")?;
        if max_restarts < 0 {
            return Err(SupervisorError::restart_policy(
                "max_restarts must be at least 0",
            ));
        }
        let period_seconds = req_policy_int(v, "period_seconds")?;
        if period_seconds < 1 {
            return Err(SupervisorError::restart_policy(
                "period_seconds must be at least 1",
            ));
        }
        let items = v
            .get("restart_on")
            .and_then(Json::as_arr)
            .ok_or_else(|| SupervisorError::restart_policy("restart_on must be an array"))?;
        let mut restart_on = Vec::new();
        for item in items {
            let s = item.as_str().ok_or_else(|| {
                SupervisorError::restart_policy("restart_on entries must be strings")
            })?;
            let cond = FailureCondition::parse(s).ok_or_else(|| {
                SupervisorError::restart_policy(format!("unknown restart_on condition '{}'", s))
            })?;
            if restart_on.contains(&cond) {
                return Err(SupervisorError::restart_policy(format!(
                    "duplicate restart_on condition '{}'",
                    s
                )));
            }
            restart_on.push(cond);
        }
        let escalation_s = req_policy_str(v, "escalation")?;
        let escalation = Escalation::parse(&escalation_s).ok_or_else(|| {
            SupervisorError::restart_policy(format!("unknown escalation '{}'", escalation_s))
        })?;
        Ok(RestartPolicy {
            policy_id,
            policy_source,
            max_restarts,
            period_seconds,
            restart_on,
            escalation,
        })
    }

    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("record_kind", Json::str(RECORD_KIND_RESTART_POLICY)),
            ("schema_version", Json::str("1.1")),
            ("policy_id", Json::str(self.policy_id.clone())),
            ("policy_source", Json::str(self.policy_source.clone())),
            ("max_restarts", Json::Int(self.max_restarts)),
            ("period_seconds", Json::Int(self.period_seconds)),
            (
                "restart_on",
                Json::Arr(
                    self.restart_on
                        .iter()
                        .map(|c| Json::str(c.as_str()))
                        .collect(),
                ),
            ),
            ("escalation", Json::str(self.escalation.as_str())),
        ])
    }

    pub fn restarts_on(&self, condition: FailureCondition) -> bool {
        self.restart_on.contains(&condition)
    }

    pub fn period_ms(&self) -> u64 {
        (self.period_seconds as u64).saturating_mul(1000)
    }
}

fn req_policy_str(v: &Json, key: &str) -> Result<String> {
    match v.get(key) {
        Some(Json::Str(s)) if !s.is_empty() => Ok(s.clone()),
        _ => Err(SupervisorError::restart_policy(format!(
            "missing or empty field '{}'",
            key
        ))),
    }
}

fn req_policy_int(v: &Json, key: &str) -> Result<i64> {
    match v.get(key) {
        Some(Json::Int(n)) => Ok(*n),
        _ => Err(SupervisorError::restart_policy(format!(
            "missing or non-integer field '{}'",
            key
        ))),
    }
}

/// Tracks restart intensity inside the rolling `period_seconds` window and
/// computes bounded exponential backoff for a given attempt number.
#[derive(Debug, Clone)]
pub struct RestartTracker {
    pub max_restarts: u64,
    pub period_ms: u64,
    attempts: Vec<u64>,
}

impl RestartTracker {
    pub fn from_policy(policy: &RestartPolicy) -> RestartTracker {
        RestartTracker {
            max_restarts: policy.max_restarts as u64,
            period_ms: policy.period_ms(),
            attempts: Vec::new(),
        }
    }

    /// Drops attempts that fall outside the current counting window.
    fn prune(&mut self, now_ms: u64) {
        let cutoff = now_ms.saturating_sub(self.period_ms);
        self.attempts.retain(|t| *t > cutoff);
    }

    /// Number of restarts recorded inside the active window.
    pub fn attempts_in_window(&mut self, now_ms: u64) -> u64 {
        self.prune(now_ms);
        self.attempts.len() as u64
    }

    /// Returns the 1-based attempt number when another restart is allowed.
    /// `max_restarts` is the maximum number of restarts inside the window;
    /// `0` means no restart is permitted at all.
    pub fn next_attempt(&mut self, now_ms: u64) -> Option<u64> {
        self.prune(now_ms);
        if (self.attempts.len() as u64) >= self.max_restarts {
            return None;
        }
        Some(self.attempts.len() as u64 + 1)
    }

    /// Records a restart attempt at `now_ms`.
    pub fn register_attempt(&mut self, now_ms: u64) {
        self.attempts.push(now_ms);
    }
}

/// Bounded exponential backoff: `base * 2^(attempt-1)` capped at `cap`.
/// `base == 0` disables waiting (used by deterministic tests).
pub fn backoff_ms(attempt: u64, backoff_base_ms: u64, backoff_cap_ms: u64) -> u64 {
    if attempt == 0 || backoff_base_ms == 0 {
        return 0;
    }
    let shift = (attempt - 1).min(31);
    let raw = backoff_base_ms.saturating_mul(1u64 << shift);
    raw.min(backoff_cap_ms)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::codes;
    use crate::records::parse_json_text;
    use std::fs;
    use std::path::PathBuf;

    fn fixture(name: &str) -> Json {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../spec/runtime/fixtures")
            .join(name);
        Json::parse(&fs::read_to_string(&path).unwrap()).unwrap()
    }

    #[test]
    fn parses_spec_restart_policy_fixture() {
        let v = fixture("supervisor-restart-policy.json");
        let policy = RestartPolicy::from_json(&v).unwrap();
        assert_eq!(policy.max_restarts, 3);
        assert_eq!(policy.period_seconds, 60);
        assert_eq!(
            policy.restart_on,
            vec![
                FailureCondition::Unreachable,
                FailureCondition::Unhealthy,
                FailureCondition::ProcessExit
            ]
        );
        assert_eq!(policy.escalation, Escalation::ParentSupervisor);
        assert_eq!(policy.to_json(), v);
    }

    #[test]
    fn rejects_missing_policy_fields_and_bad_values() {
        let base = fixture("supervisor-restart-policy.json");
        let missing = Json::parse(
            "{\"record_kind\":\"themis.supervisor_restart_policy.v1\",\"schema_version\":\"1.1\"}",
        )
        .unwrap();
        assert_eq!(
            RestartPolicy::from_json(&missing).unwrap_err().code,
            codes::REVO_ERR_RESTART_POLICY
        );

        let mut bad_period = base.clone();
        mutate_int(&mut bad_period, "period_seconds", 0);
        assert_eq!(
            RestartPolicy::from_json(&bad_period).unwrap_err().code,
            codes::REVO_ERR_RESTART_POLICY
        );

        let mut bad_escalation = base.clone();
        mutate_str(&mut bad_escalation, "escalation", "ignore_failures");
        assert_eq!(
            RestartPolicy::from_json(&bad_escalation).unwrap_err().code,
            codes::REVO_ERR_RESTART_POLICY
        );

        let mut dup = base;
        mutate_int(&mut dup, "max_restarts", 0);
        let policy_zero = RestartPolicy::from_json(&dup).unwrap();
        assert_eq!(policy_zero.max_restarts, 0);
    }

    #[test]
    fn rejects_duplicate_restart_conditions() {
        let text = r#"{"record_kind":"themis.supervisor_restart_policy.v1","schema_version":"1.1","policy_id":"p","policy_source":"s","max_restarts":1,"period_seconds":10,"restart_on":["unhealthy","unhealthy"],"escalation":"fail_closed_stop"}"#;
        let v = parse_json_text(text).unwrap();
        let err = RestartPolicy::from_json(&v).unwrap_err();
        assert_eq!(err.code, codes::REVO_ERR_RESTART_POLICY);
    }

    #[test]
    fn tracker_bounds_restart_intensity_in_window() {
        let policy = RestartPolicy {
            policy_id: "p".into(),
            policy_source: "s".into(),
            max_restarts: 2,
            period_seconds: 10,
            restart_on: vec![FailureCondition::ProcessExit],
            escalation: Escalation::FailClosedStop,
        };
        let mut tracker = RestartTracker::from_policy(&policy);
        assert_eq!(tracker.next_attempt(1000), Some(1));
        tracker.register_attempt(1000);
        assert_eq!(tracker.next_attempt(2000), Some(2));
        tracker.register_attempt(2000);
        assert_eq!(tracker.next_attempt(3000), None);
        // Still inside the window at the period boundary (both attempts kept).
        assert_eq!(tracker.next_attempt(10000), None);
        // One attempt aged out: capacity for one more restart (attempt 2).
        assert_eq!(tracker.next_attempt(11001), Some(2));
        // Once the window moves past both attempts, capacity fully returns.
        assert_eq!(tracker.next_attempt(12001), Some(1));
    }

    #[test]
    fn tracker_with_zero_max_restarts_never_restarts() {
        let policy = RestartPolicy {
            policy_id: "p".into(),
            policy_source: "s".into(),
            max_restarts: 0,
            period_seconds: 60,
            restart_on: vec![FailureCondition::Unhealthy],
            escalation: Escalation::FailClosedStop,
        };
        let mut tracker = RestartTracker::from_policy(&policy);
        assert_eq!(tracker.next_attempt(1000), None);
    }

    #[test]
    fn backoff_is_bounded_exponential() {
        assert_eq!(backoff_ms(0, 100, 1000), 0);
        assert_eq!(backoff_ms(1, 100, 1000), 100);
        assert_eq!(backoff_ms(2, 100, 1000), 200);
        assert_eq!(backoff_ms(3, 100, 1000), 400);
        assert_eq!(backoff_ms(4, 100, 1000), 800);
        assert_eq!(backoff_ms(5, 100, 1000), 1000);
        assert_eq!(backoff_ms(60, 100, 1000), 1000);
        assert_eq!(backoff_ms(1, 0, 1000), 0);
    }

    fn mutate_int(v: &mut Json, key: &str, value: i64) {
        if let Json::Obj(fields) = v {
            for (k, val) in fields.iter_mut() {
                if k == key {
                    *val = Json::Int(value);
                }
            }
        }
    }

    fn mutate_str(v: &mut Json, key: &str, value: &str) {
        if let Json::Obj(fields) = v {
            for (k, val) in fields.iter_mut() {
                if k == key {
                    *val = Json::Str(value.to_string());
                }
            }
        }
    }
}
