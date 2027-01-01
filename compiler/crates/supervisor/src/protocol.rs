//! Supervisor <-> worker protocol: health records plus the crate-local
//! control channel (`{op: replace|rollback|health|shutdown|status, generation,
//! contract?}` request and a result carrying the worker's current generation
//! and evidence snapshot).
//!
//! The channel is newline-delimited JSON over the worker's stdin/stdout.

use crate::error::{Result, SupervisorError};
use crate::records::{
    parse_json_text, ControlRequest, ControlResponse, HealthRequest, HealthResponse,
    RECORD_KIND_CONTROL_REQUEST, RECORD_KIND_CONTROL_RESPONSE, RECORD_KIND_HEALTH_REQUEST,
    RECORD_KIND_HEALTH_RESPONSE,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProtocolMessage {
    HealthRequest(HealthRequest),
    HealthResponse(HealthResponse),
    ControlRequest(ControlRequest),
    ControlResponse(ControlResponse),
}

pub fn parse_message(line: &str) -> Result<ProtocolMessage> {
    let v = parse_json_text(line)?;
    let kind = v
        .get("record_kind")
        .and_then(|k| k.as_str())
        .ok_or_else(|| SupervisorError::protocol("message has no record_kind"))?;
    match kind {
        RECORD_KIND_HEALTH_REQUEST => Ok(ProtocolMessage::HealthRequest(HealthRequest::from_json(
            &v,
        )?)),
        RECORD_KIND_HEALTH_RESPONSE => Ok(ProtocolMessage::HealthResponse(
            HealthResponse::from_json(&v)?,
        )),
        RECORD_KIND_CONTROL_REQUEST => Ok(ProtocolMessage::ControlRequest(
            ControlRequest::from_json(&v)?,
        )),
        RECORD_KIND_CONTROL_RESPONSE => Ok(ProtocolMessage::ControlResponse(
            ControlResponse::from_json(&v)?,
        )),
        other => Err(SupervisorError::protocol(format!(
            "unknown record_kind '{}'",
            other
        ))),
    }
}

/// Validates that a health response echoes the request identifiers
/// (`REVO-ERR-HEALTH-ECHO` on mismatch).
pub fn validate_health_echo(req: &HealthRequest, resp: &HealthResponse) -> Result<()> {
    if resp.supervisor_id != req.supervisor_id {
        return Err(SupervisorError::health_echo(format!(
            "response supervisor_id '{}' does not echo request '{}'",
            resp.supervisor_id, req.supervisor_id
        )));
    }
    if resp.probe_seq != req.probe_seq {
        return Err(SupervisorError::health_echo(format!(
            "response probe_seq {} does not echo request {}",
            resp.probe_seq, req.probe_seq
        )));
    }
    if resp.target_process_id != req.target_process_id {
        return Err(SupervisorError::health_echo(format!(
            "response target_process_id {} does not echo request {}",
            resp.target_process_id, req.target_process_id
        )));
    }
    Ok(())
}

/// Validates a control response against the request it answers.
pub fn validate_control_response(req: &ControlRequest, resp: &ControlResponse) -> Result<()> {
    if resp.op != req.op {
        return Err(SupervisorError::protocol(format!(
            "control response op '{}' does not match request op '{}'",
            resp.op.as_str(),
            req.op.as_str()
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::Json;
    use crate::records::{HealthResponse, HealthStatus, MigrationContract, SCHEMA_VERSION};

    fn request() -> HealthRequest {
        HealthRequest {
            supervisor_id: "supervisor-01".into(),
            probe_seq: 7,
            target_process_id: 4102,
            target_generation: "fixture.revevo.order@g2".into(),
        }
    }

    fn response(req: &HealthRequest) -> HealthResponse {
        HealthResponse {
            supervisor_id: req.supervisor_id.clone(),
            probe_seq: req.probe_seq,
            target_process_id: req.target_process_id,
            generation: req.target_generation.clone(),
            status: HealthStatus::Healthy,
            last_heartbeat_seq: 12,
            durable_state_checkpoint: "cp-0001".into(),
            observed_replacements: 0,
            detail: None,
        }
    }

    #[test]
    fn parses_health_request_line() {
        let req = request();
        let msg = parse_message(&req.to_json().to_string_compact()).unwrap();
        assert_eq!(msg, ProtocolMessage::HealthRequest(req));
    }

    #[test]
    fn parses_health_response_line() {
        let req = request();
        let resp = response(&req);
        let msg = parse_message(&resp.to_json().to_string_compact()).unwrap();
        assert_eq!(msg, ProtocolMessage::HealthResponse(resp));
    }

    #[test]
    fn valid_echo_passes() {
        let req = request();
        let resp = response(&req);
        assert!(validate_health_echo(&req, &resp).is_ok());
    }

    #[test]
    fn mismatched_echo_is_rejected_with_stable_code() {
        let req = request();
        let mut wrong_seq = response(&req);
        wrong_seq.probe_seq = 8;
        let err = validate_health_echo(&req, &wrong_seq).unwrap_err();
        assert_eq!(err.code, crate::error::codes::REVO_ERR_HEALTH_ECHO);

        let mut wrong_sup = response(&req);
        wrong_sup.supervisor_id = "supervisor-99".into();
        assert_eq!(
            validate_health_echo(&req, &wrong_sup).unwrap_err().code,
            crate::error::codes::REVO_ERR_HEALTH_ECHO
        );

        let mut wrong_pid = response(&req);
        wrong_pid.target_process_id = 999;
        assert_eq!(
            validate_health_echo(&req, &wrong_pid).unwrap_err().code,
            crate::error::codes::REVO_ERR_HEALTH_ECHO
        );
    }

    #[test]
    fn unknown_record_kind_is_protocol_error() {
        let err = parse_message(r#"{"record_kind":"themis.unknown.v1"}"#).unwrap_err();
        assert_eq!(err.code, crate::error::codes::REVO_ERR_PROTOCOL);
        assert!(parse_message("not json").is_err());
    }

    #[test]
    fn control_messages_roundtrip_and_validate() {
        let req = ControlRequest {
            op: crate::records::ControlOp::Rollback,
            generation: "fixture.revevo.order@g1".into(),
            contract: Some(MigrationContract {
                migration_id: "mig.order.g1-g2".into(),
                direction: "reverse".into(),
                validated: true,
            }),
        };
        let msg = parse_message(&req.to_json().to_string_compact()).unwrap();
        assert_eq!(msg, ProtocolMessage::ControlRequest(req.clone()));
        let resp = ControlResponse {
            op: crate::records::ControlOp::Rollback,
            ok: true,
            generation: "fixture.revevo.order@g1".into(),
            durable_state_checkpoint: "cp-0001".into(),
            observed_replacements: 1,
            rejection_code: None,
            detail: None,
        };
        let msg = parse_message(&resp.to_json().to_string_compact()).unwrap();
        assert_eq!(msg, ProtocolMessage::ControlResponse(resp.clone()));
        assert!(validate_control_response(&req, &resp).is_ok());
    }

    #[test]
    fn control_response_for_wrong_op_is_rejected() {
        let req = ControlRequest {
            op: crate::records::ControlOp::Replace,
            generation: "fixture.revevo.order@g2".into(),
            contract: None,
        };
        let resp = ControlResponse {
            op: crate::records::ControlOp::Status,
            ok: true,
            generation: "fixture.revevo.order@g2".into(),
            durable_state_checkpoint: "cp-0001".into(),
            observed_replacements: 0,
            rejection_code: None,
            detail: None,
        };
        let err = validate_control_response(&req, &resp).unwrap_err();
        assert_eq!(err.code, crate::error::codes::REVO_ERR_PROTOCOL);
    }

    #[test]
    fn health_response_rejects_unknown_status_and_negative_seq() {
        let req = request();
        let mut v = response(&req).to_json();
        if let Json::Obj(fields) = &mut v {
            for (k, val) in fields.iter_mut() {
                if k == "status" {
                    *val = Json::str("exploded");
                }
            }
        }
        assert!(HealthResponse::from_json(&v).is_err());

        let mut v2 = response(&req).to_json();
        if let Json::Obj(fields) = &mut v2 {
            for (k, val) in fields.iter_mut() {
                if k == "last_heartbeat_seq" {
                    *val = Json::Int(-1);
                }
            }
        }
        assert!(HealthResponse::from_json(&v2).is_err());
        assert_eq!(SCHEMA_VERSION, "1.1");
    }
}
