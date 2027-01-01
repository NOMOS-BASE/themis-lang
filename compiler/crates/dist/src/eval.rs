// SPDX-License-Identifier: Apache-2.0
//! Deterministic expression language of distributed node exports.
//!
//! An export body is a closed JSON expression over `const`, `var` and `op`
//! nodes. The evaluator is pure except for `sleep`, which is a deterministic
//! cancellation and deadline checkpoint. It observes a cancellation flag and
//! an invocation deadline at every step and does not read the wall clock other
//! than the monotonic elapsed time of those two inputs. Values are the JSON
//! value model of `themis-tir` (null, bool, int, text, array, object); there
//! are no floating-point values, no random values and no ambient inputs.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use themis_tir::Value;

use crate::error::{DistError, Result, DIST_ERR_CONFIG};
use crate::json::{check_closed, need_str, need_value};

pub const MAX_EXPR_DEPTH: usize = 64;
pub const MAX_EVAL_STEPS: u64 = 100_000;
pub const MAX_SLEEP_MS: u64 = 30_000;
pub const SLEEP_POLL_MS: u64 = 10;

fn config_error(message: impl Into<String>) -> DistError {
    DistError::new(DIST_ERR_CONFIG, message)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Neg,
    Concat,
    Len,
    Eq,
    Lt,
    And,
    Or,
    Not,
    If,
    Do,
    Sleep,
    Get,
    Array,
}

impl Op {
    pub fn parse(name: &str) -> Option<Op> {
        Some(match name {
            "add" => Op::Add,
            "sub" => Op::Sub,
            "mul" => Op::Mul,
            "div" => Op::Div,
            "mod" => Op::Mod,
            "neg" => Op::Neg,
            "concat" => Op::Concat,
            "len" => Op::Len,
            "eq" => Op::Eq,
            "lt" => Op::Lt,
            "and" => Op::And,
            "or" => Op::Or,
            "not" => Op::Not,
            "if" => Op::If,
            "do" => Op::Do,
            "sleep" => Op::Sleep,
            "get" => Op::Get,
            "array" => Op::Array,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Op::Add => "add",
            Op::Sub => "sub",
            Op::Mul => "mul",
            Op::Div => "div",
            Op::Mod => "mod",
            Op::Neg => "neg",
            Op::Concat => "concat",
            Op::Len => "len",
            Op::Eq => "eq",
            Op::Lt => "lt",
            Op::And => "and",
            Op::Or => "or",
            Op::Not => "not",
            Op::If => "if",
            Op::Do => "do",
            Op::Sleep => "sleep",
            Op::Get => "get",
            Op::Array => "array",
        }
    }

    /// Inclusive `(min_args, max_args)` arity.
    pub fn arity(self) -> (usize, usize) {
        match self {
            Op::Add
            | Op::Sub
            | Op::Mul
            | Op::Div
            | Op::Mod
            | Op::Concat
            | Op::Eq
            | Op::Lt
            | Op::And
            | Op::Or
            | Op::Get => (2, 2),
            Op::Neg | Op::Len | Op::Not | Op::Sleep => (1, 1),
            Op::If => (3, 3),
            Op::Do => (1, 32),
            Op::Array => (0, 32),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Expr {
    Const(Value),
    Var(String),
    Op { op: Op, args: Vec<Expr> },
}

/// Parse and validate an export body against the declared parameter names.
pub fn parse_expr(value: &Value, params: &[String]) -> Result<Expr> {
    parse_expr_depth(value, params, 0)
}

fn parse_expr_depth(value: &Value, params: &[String], depth: usize) -> Result<Expr> {
    if depth > MAX_EXPR_DEPTH {
        return Err(config_error(format!(
            "expression nesting depth exceeds the limit of {}",
            MAX_EXPR_DEPTH
        )));
    }
    let map = value
        .as_object()
        .ok_or_else(|| config_error("expression must be a JSON object"))?;
    if map.contains_key("const") {
        check_closed(value, &["const"], "expression").map_err(|e| config_error(e.message))?;
        return Ok(Expr::Const(
            need_value(value, "const", "expression")?.clone(),
        ));
    }
    if map.contains_key("var") {
        check_closed(value, &["var"], "expression").map_err(|e| config_error(e.message))?;
        let name = need_str(value, "var", "expression")?;
        if !params.iter().any(|param| param == name) {
            return Err(config_error(format!(
                "expression references undeclared parameter '{}'",
                name
            )));
        }
        return Ok(Expr::Var(name.to_string()));
    }
    if map.contains_key("op") {
        check_closed(value, &["op", "args"], "expression").map_err(|e| config_error(e.message))?;
        let name = need_str(value, "op", "expression")?;
        let op = Op::parse(name)
            .ok_or_else(|| config_error(format!("unknown expression op '{}'", name)))?;
        let args = need_value(value, "args", "expression")?
            .as_array()
            .ok_or_else(|| config_error("expression: args must be an array"))?;
        let (min_args, max_args) = op.arity();
        if args.len() < min_args || args.len() > max_args {
            let expected = if min_args == max_args {
                format!("{}", min_args)
            } else {
                format!("{} to {}", min_args, max_args)
            };
            return Err(config_error(format!(
                "op '{}' takes {} arguments, got {}",
                name,
                expected,
                args.len()
            )));
        }
        let mut parsed = Vec::with_capacity(args.len());
        for arg in args {
            parsed.push(parse_expr_depth(arg, params, depth + 1)?);
        }
        return Ok(Expr::Op { op, args: parsed });
    }
    Err(config_error(
        "expression must be an object with 'const', 'var' or 'op'",
    ))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EvalError {
    Cancelled,
    TimedOut,
    Resource,
    /// The configured process CPU budget was exceeded at an evaluation
    /// checkpoint; mapped by the node to `DIST-ERR-RESOURCE` without exiting.
    CpuBudget {
        budget_us: u64,
    },
    Remote(String),
}

/// Cooperative execution context: a cancellation flag, an invocation deadline
/// and a deterministic step budget.
pub struct EvalContext {
    pub deadline: Instant,
    pub cancel: Arc<AtomicBool>,
    pub steps: u64,
    pub max_steps: u64,
    /// Process CPU budget from the node's `THEMIS_RESOURCE_*` contract; 0 = no
    /// absolute cap.
    pub cpu_budget_us: u64,
    pub cpu_rate_explicit: bool,
    pub cpu_rate_percent: u32,
    pub cpu_total_cores: u32,
}

impl EvalContext {
    pub fn new(deadline: Instant, cancel: Arc<AtomicBool>) -> EvalContext {
        let (cpu_budget_us, cpu_rate_explicit, cpu_rate_percent, cpu_total_cores) =
            match crate::resource::current() {
                Some(contract) => (
                    contract.effective.cpu_budget_us,
                    contract.rate_explicit(),
                    contract.effective.cpu_rate_percent,
                    contract.total_cores,
                ),
                None => (0, false, 85, 1),
            };
        EvalContext {
            deadline,
            cancel,
            steps: 0,
            max_steps: MAX_EVAL_STEPS,
            cpu_budget_us,
            cpu_rate_explicit,
            cpu_rate_percent,
            cpu_total_cores,
        }
    }

    /// Attach an explicit contract to this context (tests and embedders that
    /// do not run node startup).
    pub fn with_resource_contract(
        mut self,
        contract: &themis_runner::runtime_contract::Contract,
    ) -> EvalContext {
        self.cpu_budget_us = contract.effective.cpu_budget_us;
        self.cpu_rate_explicit = contract.rate_explicit();
        self.cpu_rate_percent = contract.effective.cpu_rate_percent;
        self.cpu_total_cores = contract.total_cores;
        self
    }

    fn checkpoint(&self) -> std::result::Result<(), EvalError> {
        if self.cancel.load(Ordering::SeqCst) {
            return Err(EvalError::Cancelled);
        }
        if Instant::now() >= self.deadline {
            return Err(EvalError::TimedOut);
        }
        // Check the process CPU budget at the first step of each invocation and
        // every 64 steps after that; a cooperative rate sleep is applied only
        // when a rate was explicitly configured. Overruns map to a closed
        // invocation error, never a process exit, so the node keeps serving.
        if self.cpu_budget_us > 0 || self.cpu_rate_explicit {
            if self.steps == 0 || self.steps % 64 == 0 {
                let outcome = themis_runner::runtime_contract::cpu_check_values(
                    self.cpu_budget_us,
                    self.cpu_rate_explicit,
                    self.cpu_rate_percent,
                    self.cpu_total_cores,
                    "dist evaluation checkpoint",
                    false,
                );
                if outcome.is_err() {
                    return Err(EvalError::CpuBudget {
                        budget_us: self.cpu_budget_us,
                    });
                }
            }
        }
        Ok(())
    }

    fn step(&mut self) -> std::result::Result<(), EvalError> {
        self.checkpoint()?;
        self.steps += 1;
        if self.steps > self.max_steps {
            return Err(EvalError::Resource);
        }
        Ok(())
    }

    fn sleep_until(&self, target: Instant) -> std::result::Result<(), EvalError> {
        loop {
            self.checkpoint()?;
            let now = Instant::now();
            if now >= target {
                return Ok(());
            }
            if now >= self.deadline {
                return Err(EvalError::TimedOut);
            }
            let mut wait = (target - now).min(self.deadline - now);
            wait = wait.min(Duration::from_millis(SLEEP_POLL_MS));
            if wait < Duration::from_millis(1) {
                wait = Duration::from_millis(1);
            }
            thread::sleep(wait);
        }
    }
}

pub fn value_kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Int(_) => "int",
        Value::String(_) => "text",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn expect_int(value: &Value, op: Op, position: usize) -> std::result::Result<i64, EvalError> {
    value.as_i64().ok_or_else(|| {
        EvalError::Remote(format!(
            "op '{}': argument {} must be int, found {}",
            op.name(),
            position + 1,
            value_kind(value)
        ))
    })
}

fn expect_bool(value: &Value, op: Op, position: usize) -> std::result::Result<bool, EvalError> {
    value.as_bool().ok_or_else(|| {
        EvalError::Remote(format!(
            "op '{}': argument {} must be bool, found {}",
            op.name(),
            position + 1,
            value_kind(value)
        ))
    })
}

fn eval_ops(
    op: Op,
    args: &[Expr],
    bindings: &BTreeMap<String, Value>,
    ctx: &mut EvalContext,
) -> std::result::Result<Value, EvalError> {
    match op {
        Op::If => {
            let condition = eval(&args[0], bindings, ctx)?;
            let condition = expect_bool(&condition, op, 0)?;
            if condition {
                eval(&args[1], bindings, ctx)
            } else {
                eval(&args[2], bindings, ctx)
            }
        }
        Op::Do => {
            let mut last = Value::Null;
            for arg in args {
                last = eval(arg, bindings, ctx)?;
            }
            Ok(last)
        }
        Op::Sleep => {
            let value = eval(&args[0], bindings, ctx)?;
            let millis = expect_int(&value, op, 0)?;
            if millis < 0 {
                return Err(EvalError::Remote(
                    "op 'sleep': duration must be a non-negative int".to_string(),
                ));
            }
            if millis as u64 > MAX_SLEEP_MS {
                return Err(EvalError::Remote(format!(
                    "op 'sleep': duration {} ms exceeds the {} ms limit",
                    millis, MAX_SLEEP_MS
                )));
            }
            let target = Instant::now() + Duration::from_millis(millis as u64);
            ctx.sleep_until(target)?;
            Ok(Value::Null)
        }
        _ => {
            let mut values = Vec::with_capacity(args.len());
            for arg in args {
                values.push(eval(arg, bindings, ctx)?);
            }
            match op {
                Op::Add | Op::Sub | Op::Mul | Op::Div | Op::Mod => {
                    let a = expect_int(&values[0], op, 0)?;
                    let b = expect_int(&values[1], op, 1)?;
                    let result = match op {
                        Op::Add => a.checked_add(b),
                        Op::Sub => a.checked_sub(b),
                        Op::Mul => a.checked_mul(b),
                        Op::Div => {
                            if b == 0 {
                                return Err(EvalError::Remote(
                                    "op 'div': division by zero".to_string(),
                                ));
                            }
                            a.checked_div(b)
                        }
                        Op::Mod => {
                            if b == 0 {
                                return Err(EvalError::Remote(
                                    "op 'mod': division by zero".to_string(),
                                ));
                            }
                            a.checked_rem(b)
                        }
                        _ => None,
                    };
                    result.map(Value::Int).ok_or_else(|| {
                        EvalError::Remote(format!("op '{}': integer overflow", op.name()))
                    })
                }
                Op::Neg => {
                    let a = expect_int(&values[0], op, 0)?;
                    a.checked_neg()
                        .map(Value::Int)
                        .ok_or_else(|| EvalError::Remote("op 'neg': integer overflow".to_string()))
                }
                Op::Concat => match (&values[0], &values[1]) {
                    (Value::String(a), Value::String(b)) => {
                        Ok(Value::String(format!("{}{}", a, b)))
                    }
                    (Value::Array(a), Value::Array(b)) => {
                        let mut out = a.clone();
                        out.extend(b.iter().cloned());
                        Ok(Value::Array(out))
                    }
                    _ => Err(EvalError::Remote(format!(
                        "op 'concat': expected two texts or two arrays, found {} and {}",
                        value_kind(&values[0]),
                        value_kind(&values[1])
                    ))),
                },
                Op::Len => match &values[0] {
                    Value::String(text) => Ok(Value::Int(text.len() as i64)),
                    Value::Array(items) => Ok(Value::Int(items.len() as i64)),
                    other => Err(EvalError::Remote(format!(
                        "op 'len': expected text or array, found {}",
                        value_kind(other)
                    ))),
                },
                Op::Eq => Ok(Value::Bool(values[0] == values[1])),
                Op::Lt => match (&values[0], &values[1]) {
                    (Value::Int(a), Value::Int(b)) => Ok(Value::Bool(a < b)),
                    (Value::String(a), Value::String(b)) => Ok(Value::Bool(a < b)),
                    _ => Err(EvalError::Remote(format!(
                        "op 'lt': expected two ints or two texts, found {} and {}",
                        value_kind(&values[0]),
                        value_kind(&values[1])
                    ))),
                },
                Op::And | Op::Or => {
                    let a = expect_bool(&values[0], op, 0)?;
                    let b = expect_bool(&values[1], op, 1)?;
                    Ok(Value::Bool(if op == Op::And { a && b } else { a || b }))
                }
                Op::Not => {
                    let a = expect_bool(&values[0], op, 0)?;
                    Ok(Value::Bool(!a))
                }
                Op::Get => match &values[0] {
                    Value::Object(map) => {
                        let key = values[1].as_str().ok_or_else(|| {
                            EvalError::Remote(format!(
                                "op 'get': key must be text for an object, found {}",
                                value_kind(&values[1])
                            ))
                        })?;
                        map.get(key).cloned().ok_or_else(|| {
                            EvalError::Remote(format!("op 'get': key '{}' is missing", key))
                        })
                    }
                    Value::Array(items) => {
                        let index = expect_int(&values[1], op, 1)?;
                        if index < 0 || index as usize >= items.len() {
                            return Err(EvalError::Remote(format!(
                                "op 'get': index {} is out of range for an array of length {}",
                                index,
                                items.len()
                            )));
                        }
                        Ok(items[index as usize].clone())
                    }
                    other => Err(EvalError::Remote(format!(
                        "op 'get': expected object or array, found {}",
                        value_kind(other)
                    ))),
                },
                Op::Array => Ok(Value::Array(values)),
                Op::If | Op::Do | Op::Sleep => unreachable!("handled above"),
            }
        }
    }
}

/// Evaluate an expression under bindings and an execution context.
pub fn eval(
    expr: &Expr,
    bindings: &BTreeMap<String, Value>,
    ctx: &mut EvalContext,
) -> std::result::Result<Value, EvalError> {
    ctx.step()?;
    match expr {
        Expr::Const(value) => Ok(value.clone()),
        Expr::Var(name) => bindings
            .get(name)
            .cloned()
            .ok_or_else(|| EvalError::Remote(format!("variable '{}' is not bound", name))),
        Expr::Op { op, args } => eval_ops(*op, args, bindings, ctx),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::{obj, parse_json};

    fn const_expr(value: Value) -> Expr {
        Expr::Const(value)
    }

    fn op(name: &str, args: Vec<Expr>) -> Expr {
        Expr::Op {
            op: Op::parse(name).unwrap(),
            args,
        }
    }

    fn eval_value(expr: &Expr) -> std::result::Result<Value, EvalError> {
        let mut ctx = EvalContext::new(
            Instant::now() + Duration::from_secs(5),
            Arc::new(AtomicBool::new(false)),
        );
        eval(expr, &BTreeMap::new(), &mut ctx)
    }

    #[test]
    fn arithmetic_is_checked_and_deterministic() {
        assert_eq!(
            eval_value(&op(
                "add",
                vec![const_expr(Value::Int(2)), const_expr(Value::Int(3))]
            ))
            .unwrap(),
            Value::Int(5)
        );
        assert_eq!(
            eval_value(&op(
                "div",
                vec![const_expr(Value::Int(7)), const_expr(Value::Int(2))]
            ))
            .unwrap(),
            Value::Int(3)
        );
        let error = eval_value(&op(
            "div",
            vec![const_expr(Value::Int(1)), const_expr(Value::Int(0))],
        ))
        .unwrap_err();
        assert_eq!(
            error,
            EvalError::Remote("op 'div': division by zero".to_string())
        );
        let error = eval_value(&op(
            "add",
            vec![
                const_expr(Value::String("x".to_string())),
                const_expr(Value::Int(1)),
            ],
        ))
        .unwrap_err();
        assert!(matches!(error, EvalError::Remote(_)));
    }

    #[test]
    fn parse_expr_validates_shape_and_params() {
        let valid = parse_json(br#"{"op":"add","args":[{"var":"a"},{"const":1}]}"#).unwrap();
        let expr = parse_expr(&valid, &["a".to_string()]).unwrap();
        let mut bindings = BTreeMap::new();
        bindings.insert("a".to_string(), Value::Int(41));
        let mut ctx = EvalContext::new(
            Instant::now() + Duration::from_secs(5),
            Arc::new(AtomicBool::new(false)),
        );
        assert_eq!(eval(&expr, &bindings, &mut ctx).unwrap(), Value::Int(42));
        let bad = parse_json(br#"{"op":"add","args":[{"var":"missing"},{"const":1}]}"#).unwrap();
        assert_eq!(
            parse_expr(&bad, &["a".to_string()]).unwrap_err().code,
            DIST_ERR_CONFIG
        );
        let bad = parse_json(br#"{"op":"nope","args":[]}"#).unwrap();
        assert_eq!(parse_expr(&bad, &[]).unwrap_err().code, DIST_ERR_CONFIG);
        let bad = parse_json(br#"{"op":"add","args":[{"const":1}]}"#).unwrap();
        assert_eq!(parse_expr(&bad, &[]).unwrap_err().code, DIST_ERR_CONFIG);
        let bad = parse_json(br#"{"op":"add","args":[{"const":1}],"extra":1}"#).unwrap();
        assert_eq!(parse_expr(&bad, &[]).unwrap_err().code, DIST_ERR_CONFIG);
    }

    #[test]
    fn if_is_lazy_and_get_reads_values() {
        let expr = op(
            "if",
            vec![
                const_expr(Value::Bool(true)),
                const_expr(Value::Int(1)),
                op(
                    "div",
                    vec![const_expr(Value::Int(1)), const_expr(Value::Int(0))],
                ),
            ],
        );
        assert_eq!(eval_value(&expr).unwrap(), Value::Int(1));
        let object = obj(vec![("x", Value::Int(9))]);
        let expr = op(
            "get",
            vec![
                const_expr(object),
                const_expr(Value::String("x".to_string())),
            ],
        );
        assert_eq!(eval_value(&expr).unwrap(), Value::Int(9));
    }

    #[test]
    fn sleep_observes_deadline_and_cancellation() {
        let expr = op("sleep", vec![const_expr(Value::Int(500))]);
        let started = Instant::now();
        let mut ctx = EvalContext::new(
            Instant::now() + Duration::from_millis(60),
            Arc::new(AtomicBool::new(false)),
        );
        let error = eval(&expr, &BTreeMap::new(), &mut ctx).unwrap_err();
        assert_eq!(error, EvalError::TimedOut);
        assert!(started.elapsed() < Duration::from_millis(400));
        let flag = Arc::new(AtomicBool::new(true));
        let mut ctx = EvalContext::new(Instant::now() + Duration::from_secs(5), flag);
        let error = eval(&expr, &BTreeMap::new(), &mut ctx).unwrap_err();
        assert_eq!(error, EvalError::Cancelled);
    }

    #[test]
    fn step_budget_is_enforced() {
        let expr = op("sleep", vec![const_expr(Value::Int(0))]);
        let mut ctx = EvalContext::new(
            Instant::now() + Duration::from_secs(5),
            Arc::new(AtomicBool::new(false)),
        );
        ctx.max_steps = 1;
        let error = eval(&expr, &BTreeMap::new(), &mut ctx).unwrap_err();
        assert_eq!(error, EvalError::Resource);
    }

    #[test]
    fn cpu_budget_overrun_maps_to_cpu_budget_error() {
        let pairs: Vec<(String, String)> = [
            ("THEMIS_RESOURCE_CPU_BUDGET_US", "1"),
            ("THEMIS_RESOURCE_TOTAL_CORES", "10"),
            ("THEMIS_RESOURCE_USABLE_CORES", "10"),
        ]
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        let contract =
            themis_runner::runtime_contract::Contract::from_pairs(&pairs).expect("contract");
        let expr = op(
            "add",
            vec![const_expr(Value::Int(1)), const_expr(Value::Int(2))],
        );
        let mut ctx = EvalContext::new(
            Instant::now() + Duration::from_secs(5),
            Arc::new(AtomicBool::new(false)),
        )
        .with_resource_contract(&contract);
        // The budget is checked at the first evaluation step and every 64 steps
        // after; a run of evaluations must surface the mapped CPU-budget error.
        let mut seen = None;
        for _ in 0..200 {
            if let Err(EvalError::CpuBudget { budget_us }) = eval(&expr, &BTreeMap::new(), &mut ctx)
            {
                seen = Some(budget_us);
                break;
            }
        }
        assert_eq!(seen, Some(1));
    }

    #[test]
    fn depth_limit_is_enforced_at_parse() {
        let value = obj(vec![("const", Value::Int(1))]);
        let mut nested = obj(vec![("const", Value::Int(1))]);
        for _ in 0..(MAX_EXPR_DEPTH + 2) {
            nested = obj(vec![
                ("op", Value::String("do".to_string())),
                ("args", Value::Array(vec![nested])),
            ]);
        }
        let error = parse_expr(&nested, &[]).unwrap_err();
        assert_eq!(error.code, DIST_ERR_CONFIG);
        // A shallow expression still parses after the deep one is rejected.
        let _ = parse_expr(&value, &[]).unwrap();
    }
}
