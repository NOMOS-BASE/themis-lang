// SPDX-License-Identifier: Apache-2.0

//! The `themis-post-run` interpreter: a tree-walking evaluator over the
//! parser AST for the declared post-V1 runtime subset.
//!
//! # Effect handler semantics
//!
//! Handlers are **deep** and **replay-based**. When a `perform OP(args)` reaches
//! the innermost handler frame with a matching clause, the handler's clause is
//! evaluated. `resume(v)` re-executes the handled body from its start with the
//! recorded trace of earlier operations replaying their recorded result, the
//! operation being resumed returning `v`, and any later operation dispatched to
//! the handler again. `resume` returns the result of the handled computation
//! (the body's normal return passed through the `return` clause). A clause
//! that never calls `resume` aborts and its value is the result of the handled
//! expression. Because replay re-executes the body, a handler frame's body must
//! pass the static replay-safety check of `syntax::ModuleIndex::replay_safe`
//! (no detached/structured task, no `join_tasks`, no indirect call); a body
//! that does not is rejected with `POST-RUN-REPLAY-UNSAFE` before the handler
//! runs, never silently given replay semantics it cannot honour.
//!
//! A replay divergence (a replayed operation at a traced index with a
//! different name or arguments, or a missing recorded result) is reported as
//! `POST-RUN-REPLAY-DIVERGED` instead of producing a wrong answer. With the
//! enforced purity precondition the body is deterministic and replay cannot
//! diverge.
//!
//! # Detached tasks
//!
//! `detached task NAME do ... end` spawns a real OS thread
//! (`std::thread::Builder::spawn`). The task receives the spawner's lexical
//! environment; bindings are shared `Arc<Mutex<Value>>` cells so the task and
//! the spawner observe and mutate the same variables. A detached task is not
//! joined at its lexical scope exit. The runtime joins every task a thread
//! spawned with a real `JoinHandle::join`:
//!
//! - `join_tasks()` joins all tasks spawned by the calling thread and returns
//!   the number joined (a real join; fails with `POST-RUN-JOIN-FAILED` when a
//!   joined task failed);
//! - a task joins its own children before its body is recorded as finished;
//! - the entry thread joins every outstanding task when the entry function
//!   returns, before the run report is produced.
//!
//! There is no fake join: every counted join is an executed `JoinHandle::join`.

use std::cell::{Cell as StdCell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use themis_parser::*;

use crate::report::{
    micros_since, Limits, Options, RunError, RunReport, SharedStats, Stats, TaskSnapshot,
};
use crate::syntax::{
    is_builtin, ModuleIndex, PerformTarget, BUILTIN_JOIN_TASKS, BUILTIN_SLEEP_MS,
    BUILTIN_THREAD_ID, BUILTIN_YIELD_NOW,
};
use crate::value::{lock, Env, Value};

// ---------------------------------------------------------------------------
// Shared state
// ---------------------------------------------------------------------------

pub(crate) struct TaskRecord {
    pub seq: u64,
    pub name: String,
    pub parent: String,
    pub logical_thread: u64,
    pub thread: String,
    pub state: String,
    pub result: Option<Value>,
    pub error: Option<(String, String)>,
    pub joined: bool,
    pub started_us: u64,
    pub finished_us: u64,
}

impl TaskRecord {
    fn snapshot(&self) -> TaskSnapshot {
        TaskSnapshot {
            seq: self.seq,
            name: self.name.clone(),
            parent: self.parent.clone(),
            logical_thread: self.logical_thread,
            thread: self.thread.clone(),
            state: self.state.clone(),
            result: self.result.clone(),
            error_code: self.error.as_ref().map(|(code, _)| code.clone()),
            error_message: self.error.as_ref().map(|(_, message)| message.clone()),
            joined: self.joined,
            started_us: self.started_us,
            finished_us: self.finished_us,
        }
    }
}

pub(crate) struct TaskOutcome {
    record: Arc<Mutex<TaskRecord>>,
    name: String,
    result: Result<Value, RunError>,
}

pub(crate) struct Shared {
    pub index: ModuleIndex,
    pub limits: Limits,
    pub stats: SharedStats,
    pub start: Instant,
    pub tasks: Mutex<Vec<Arc<Mutex<TaskRecord>>>>,
    pub next_task_seq: AtomicU64,
    pub next_thread_seq: AtomicU64,
    pub next_frame_seq: AtomicU64,
    pub total_resumes: AtomicU64,
}

// ---------------------------------------------------------------------------
// Signals and handler frames
// ---------------------------------------------------------------------------

pub(crate) enum Signal {
    Error(RunError),
    /// A live operation dispatch to handler frame `frame` at trace index
    /// `idx`. The trace entry was already recorded at the perform site.
    Perform {
        frame: u64,
        idx: usize,
        op: String,
        args: Vec<Value>,
    },
}

impl From<RunError> for Signal {
    fn from(error: RunError) -> Signal {
        Signal::Error(error)
    }
}

type Eval<T> = Result<T, Signal>;

/// Result of resolving a `perform` against the target handler frame's replay
/// state: either the operation is replayed with a recorded value or it is
/// dispatched live at a trace index.
enum Disposition {
    Recorded(Value),
    Live(usize),
}

struct TraceEntry {
    effect: Option<String>,
    op: String,
    args: Vec<Value>,
    result: Option<Value>,
}

struct ReplayLevel {
    prefix_len: usize,
    value: Value,
    next_index: usize,
}

struct HandlerFrame {
    id: u64,
    clauses: Vec<HandlerClause>,
    body: Expr,
    env: Arc<Env>,
    trace: Vec<TraceEntry>,
    replay: Vec<ReplayLevel>,
}

struct ResumeCtx {
    frame: Rc<RefCell<HandlerFrame>>,
    idx: usize,
    resumed: Rc<StdCell<bool>>,
}

impl Clone for ResumeCtx {
    fn clone(&self) -> ResumeCtx {
        ResumeCtx {
            frame: self.frame.clone(),
            idx: self.idx,
            resumed: self.resumed.clone(),
        }
    }
}

// ---------------------------------------------------------------------------
// Interpreter
// ---------------------------------------------------------------------------

pub(crate) struct Interp {
    shared: Arc<Shared>,
    task_label: String,
    logical_thread: u64,
    children: RefCell<Vec<JoinHandle<TaskOutcome>>>,
    handler_stack: RefCell<Vec<Rc<RefCell<HandlerFrame>>>>,
    resume_stack: RefCell<Vec<ResumeCtx>>,
    steps: StdCell<u64>,
    call_depth: StdCell<usize>,
    handler_depth: StdCell<usize>,
}

impl Interp {
    pub(crate) fn new(shared: Arc<Shared>, task_label: String, logical_thread: u64) -> Interp {
        Interp {
            shared,
            task_label,
            logical_thread,
            children: RefCell::new(Vec::new()),
            handler_stack: RefCell::new(Vec::new()),
            resume_stack: RefCell::new(Vec::new()),
            steps: StdCell::new(0),
            call_depth: StdCell::new(0),
            handler_depth: StdCell::new(0),
        }
    }

    // -----------------------------------------------------------------
    // Limits and helpers
    // -----------------------------------------------------------------

    fn tick(&self) -> Eval<()> {
        let steps = self.steps.get() + 1;
        self.steps.set(steps);
        SharedStats::inc(&self.shared.stats.steps);
        if steps > self.shared.limits.max_steps {
            return Err(Signal::Error(RunError::new(
                "POST-RUN-STEP-LIMIT",
                format!(
                    "thread `{}` exceeded the declared step budget of {}",
                    self.task_label, self.shared.limits.max_steps
                ),
            )));
        }
        // Process CPU budget/rate contract: fail-fast exit 71 on budget
        // overrun, cooperative sleep only when a rate was explicitly set.
        crate::resource::tick();
        Ok(())
    }

    fn unsupported(&self, span: &Span, what: &str) -> Signal {
        Signal::Error(RunError::at(
            "POST-RUN-UNSUPPORTED",
            format!("{} is outside the declared post-V1 runtime subset", what),
            span,
        ))
    }

    // -----------------------------------------------------------------
    // Statements and functions
    // -----------------------------------------------------------------

    pub(crate) fn call_function(&self, name: &str, args: Vec<Value>, span: &Span) -> Eval<Value> {
        let Some(function) = self.shared.index.function(name) else {
            return Err(Signal::Error(RunError::at(
                "POST-RUN-UNBOUND-IDENT",
                format!("function `{}` is not defined in this module", name),
                span,
            )));
        };
        if function.params.len() != args.len() {
            return Err(Signal::Error(RunError::at(
                "POST-RUN-CALL-ARITY",
                format!(
                    "function `{}` expects {} argument(s), received {}",
                    name,
                    function.params.len(),
                    args.len()
                ),
                span,
            )));
        }
        if self.call_depth.get() >= self.shared.limits.max_call_depth {
            return Err(Signal::Error(RunError::at(
                "POST-RUN-CALL-DEPTH",
                format!(
                    "call depth limit {} exceeded while calling `{}`",
                    self.shared.limits.max_call_depth, name
                ),
                span,
            )));
        }
        self.call_depth.set(self.call_depth.get() + 1);
        let mut env = Env::root();
        // Function parameters are assignable, matching the static tier; a
        // local binding still needs `let mut` to be assigned.
        for (param, arg) in function.params.iter().zip(args.into_iter()) {
            env = Env::with_binding(&env, &param.name.name, arg, true);
        }
        let body = function.body.clone();
        let result = self.exec_stmts(&body, &mut env);
        self.call_depth.set(self.call_depth.get() - 1);
        match result {
            Ok(Some(value)) => Ok(value),
            Ok(None) => Err(Signal::Error(RunError::at(
                "POST-RUN-MISSING-RETURN",
                format!("function `{}` reached its end without `ret`", name),
                &function.span,
            ))),
            Err(signal) => Err(signal),
        }
    }

    fn exec_stmts(&self, stmts: &[Stmt], env: &mut Arc<Env>) -> Eval<Option<Value>> {
        // One lexical block: a second `let` of the same name in this block is
        // `POST-RUN-DUPLICATE-DECL` (matching the static tier's
        // TYP-DUPLICATE-DECL); shadowing a parameter or a name from an
        // enclosing environment is allowed.
        let mut declared: HashSet<String> = HashSet::new();
        for stmt in stmts {
            self.tick()?;
            match stmt {
                Stmt::Let {
                    mutable,
                    name,
                    value,
                    span,
                    ..
                } => {
                    let evaluated = self.eval_expr(env, value)?;
                    if !declared.insert(name.name.clone()) {
                        return Err(Signal::Error(RunError::at(
                            "POST-RUN-DUPLICATE-DECL",
                            format!(
                                "binding `{}` is declared more than once in the same block; a `let` binding is not redeclared in its own block",
                                name.name
                            ),
                            span,
                        )));
                    }
                    *env = Env::with_binding(env, &name.name, evaluated, *mutable);
                }
                Stmt::Assign { target, value, .. } => {
                    let evaluated = self.eval_expr(env, value)?;
                    if target.parts.len() != 1 {
                        return Err(self.unsupported(
                            &target.span,
                            "field assignment (only a single variable assignment is supported)",
                        ));
                    }
                    let name = &target.parts[0].name;
                    let Some(binding) = env.lookup(name) else {
                        return Err(Signal::Error(RunError::at(
                            "POST-RUN-UNBOUND-IDENT",
                            format!("assignment to unbound variable `{}`", name),
                            &target.span,
                        )));
                    };
                    if !binding.mutable {
                        return Err(Signal::Error(RunError::at(
                            "POST-RUN-ASSIGN-IMMUTABLE",
                            format!(
                                "assignment to immutable binding `{}`; declare it with `let mut`",
                                name
                            ),
                            &target.span,
                        )));
                    }
                    *lock(&binding.cell) = evaluated;
                }
                Stmt::Ret { value, .. } => {
                    let evaluated = self.eval_expr(env, value)?;
                    return Ok(Some(evaluated));
                }
                Stmt::Expr { expr, .. } => {
                    self.eval_expr(env, expr)?;
                }
                Stmt::DetachedTask { name, body, span } => {
                    self.spawn_detached(name, body, env, span)?;
                }
                other => {
                    return Err(self
                        .unsupported(other.span(), &format!("statement `{}`", stmt_kind(other))));
                }
            }
        }
        Ok(None)
    }

    // -----------------------------------------------------------------
    // Expressions
    // -----------------------------------------------------------------

    fn eval_expr(&self, env: &Arc<Env>, expr: &Expr) -> Eval<Value> {
        self.tick()?;
        if let Some(ext) = &expr.ext {
            match ext {
                ExprExt::Panic { class, operand } => {
                    let payload = self.eval_expr(env, operand)?;
                    return Err(Signal::Error(
                        RunError::at(
                            "POST-RUN-PANIC",
                            format!("panic {}: {}", class.as_str(), payload.display()),
                            &expr.span,
                        )
                        .with_panic_class(class.as_str()),
                    ));
                }
                ExprExt::Propagate { .. }
                | ExprExt::Attenuate { .. }
                | ExprExt::ConvertTo { .. } => {
                    return Err(self.unsupported(&expr.span, "this expression extension"));
                }
            }
        }
        match &expr.kind {
            ExprKind::Int { text } => {
                let cleaned = text.replace('_', "");
                match cleaned.parse::<i64>() {
                    Ok(value) => Ok(Value::Int(value)),
                    Err(_) => Err(Signal::Error(RunError::at(
                        "POST-RUN-LITERAL",
                        format!(
                            "integer literal `{}` does not fit in a signed 64-bit Int",
                            text
                        ),
                        &expr.span,
                    ))),
                }
            }
            ExprKind::String { text } => Ok(Value::Text(string_literal_value(text))),
            ExprKind::Bool(value) => Ok(Value::Bool(*value)),
            ExprKind::Unit => Ok(Value::Unit),
            ExprKind::Ident(ident) => {
                if let Some(binding) = env.lookup(&ident.name) {
                    return Ok(lock(&binding.cell).clone());
                }
                if self.shared.index.fns.contains_key(&ident.name) {
                    return Ok(Value::Fn(ident.name.clone()));
                }
                if is_builtin(&ident.name) {
                    return Err(Signal::Error(RunError::at(
                        "POST-RUN-TYPE",
                        format!(
                            "builtin `{}` can only be called directly, not used as a value",
                            ident.name
                        ),
                        &ident.span,
                    )));
                }
                Err(Signal::Error(RunError::at(
                    "POST-RUN-UNBOUND-IDENT",
                    format!("unbound identifier `{}`", ident.name),
                    &ident.span,
                )))
            }
            ExprKind::BinOp { op, lhs, rhs } => {
                if matches!(op, BinOp::And | BinOp::Or) {
                    let left = self.eval_bool(env, lhs, op)?;
                    let short = match op {
                        BinOp::And => !left,
                        BinOp::Or => left,
                        _ => false,
                    };
                    if short {
                        return Ok(Value::Bool(left && matches!(op, BinOp::Or)));
                    }
                    let right = self.eval_bool(env, rhs, op)?;
                    return Ok(Value::Bool(right));
                }
                let left = self.eval_expr(env, lhs)?;
                let right = self.eval_expr(env, rhs)?;
                self.eval_binop(op, left, right, &expr.span)
            }
            ExprKind::Not { expr: inner } => {
                let value = self.eval_expr(env, inner)?;
                match value {
                    Value::Bool(flag) => Ok(Value::Bool(!flag)),
                    other => Err(Signal::Error(RunError::at(
                        "POST-RUN-TYPE",
                        format!("`not` expects a Bool operand, found {}", other.type_name()),
                        &expr.span,
                    ))),
                }
            }
            ExprKind::Move { expr: inner } => self.eval_expr(env, inner),
            ExprKind::Paren { inner } => self.eval_expr(env, inner),
            ExprKind::Tuple(items) => {
                let mut values = Vec::with_capacity(items.len());
                for item in items {
                    values.push(self.eval_expr(env, item)?);
                }
                Ok(Value::Tuple(values))
            }
            ExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                let condition = self.eval_expr(env, cond)?;
                match condition {
                    Value::Bool(true) => self.eval_expr(env, then_branch),
                    Value::Bool(false) => self.eval_expr(env, else_branch),
                    other => Err(Signal::Error(RunError::at(
                        "POST-RUN-TYPE",
                        format!("`if` condition expects Bool, found {}", other.type_name()),
                        &cond.span,
                    ))),
                }
            }
            ExprKind::Match { scrutinee, arms } => {
                let value = self.eval_expr(env, scrutinee)?;
                for arm in arms {
                    let mut bindings: Vec<(String, Value)> = Vec::new();
                    if self.match_pattern(&arm.pattern, &value, &mut bindings)? {
                        let mut child = env.clone();
                        for (name, bound) in bindings {
                            child = Env::with_binding(&child, &name, bound, false);
                        }
                        return self.eval_expr(&child, &arm.body);
                    }
                }
                Err(Signal::Error(RunError::at(
                    "POST-RUN-NON-EXHAUSTIVE-MATCH",
                    format!(
                        "no match arm matched the {} value {}",
                        value.type_name(),
                        value.display()
                    ),
                    &expr.span,
                )))
            }
            ExprKind::Call { callee, args } => self.eval_call(env, callee, args, &expr.span),
            ExprKind::Handler { body, clauses } => {
                self.eval_handler(env, body, clauses, &expr.span)
            }
            ExprKind::Perform { effect, op, args } => {
                self.eval_perform(env, effect.as_ref(), op, args, &expr.span)
            }
            ExprKind::Resume { value } => {
                let resumed_with = self.eval_expr(env, value)?;
                let context = self.resume_stack.borrow().last().cloned();
                match context {
                    Some(context) => self.do_resume(&context, resumed_with),
                    None => Err(Signal::Error(RunError::at(
                        "POST-RUN-RESUME-OUTSIDE-HANDLER",
                        "`resume` is only available while evaluating an operation clause of a handler",
                        &expr.span,
                    ))),
                }
            }
            ExprKind::Float { .. } => Err(self.unsupported(&expr.span, "Float expressions")),
            ExprKind::Borrow { .. } => Err(self.unsupported(&expr.span, "borrow expressions")),
            ExprKind::RecordLit(_) => Err(self.unsupported(&expr.span, "record literals")),
            ExprKind::ArrayLit(_) => Err(self.unsupported(&expr.span, "array literals")),
            ExprKind::Atomic { .. }
            | ExprKind::Alloc { .. }
            | ExprKind::Load { .. }
            | ExprKind::Store { .. }
            | ExprKind::Cas { .. }
            | ExprKind::Dispatch { .. }
            | ExprKind::Field { .. }
            | ExprKind::Declassify { .. } => Err(self.unsupported(&expr.span, "this expression")),
        }
    }

    fn eval_bool(&self, env: &Arc<Env>, expr: &Expr, op: &BinOp) -> Eval<bool> {
        match self.eval_expr(env, expr)? {
            Value::Bool(flag) => Ok(flag),
            other => Err(Signal::Error(RunError::at(
                "POST-RUN-TYPE",
                format!(
                    "operator `{}` expects Bool operands, found {}",
                    op.as_str(),
                    other.type_name()
                ),
                &expr.span,
            ))),
        }
    }

    fn eval_binop(&self, op: &BinOp, lhs: Value, rhs: Value, span: &Span) -> Eval<Value> {
        let mismatched = |lhs: &Value, rhs: &Value| -> Signal {
            Signal::Error(RunError::at(
                "POST-RUN-TYPE",
                format!(
                    "operator `{}` cannot combine {} and {}",
                    op.as_str(),
                    lhs.type_name(),
                    rhs.type_name()
                ),
                span,
            ))
        };
        match op {
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem => {
                let (Value::Int(a), Value::Int(b)) = (&lhs, &rhs) else {
                    return Err(mismatched(&lhs, &rhs));
                };
                let (a, b) = (*a, *b);
                let computed = match op {
                    BinOp::Add => a.checked_add(b),
                    BinOp::Sub => a.checked_sub(b),
                    BinOp::Mul => a.checked_mul(b),
                    BinOp::Div => {
                        if b == 0 {
                            return Err(Signal::Error(RunError::at(
                                "POST-RUN-DIV-ZERO",
                                "integer division by zero",
                                span,
                            )));
                        }
                        a.checked_div(b)
                    }
                    BinOp::Rem => {
                        if b == 0 {
                            return Err(Signal::Error(RunError::at(
                                "POST-RUN-DIV-ZERO",
                                "integer remainder by zero",
                                span,
                            )));
                        }
                        a.checked_rem(b)
                    }
                    _ => None,
                };
                match computed {
                    Some(value) => Ok(Value::Int(value)),
                    None => Err(Signal::Error(RunError::at(
                        "POST-RUN-OVERFLOW",
                        format!("checked Int arithmetic overflow in `{}`", op.as_str()),
                        span,
                    ))),
                }
            }
            BinOp::Eq | BinOp::Ne => {
                let Some(equal) = value_equality(&lhs, &rhs) else {
                    return Err(mismatched(&lhs, &rhs));
                };
                Ok(Value::Bool(if matches!(op, BinOp::Eq) {
                    equal
                } else {
                    !equal
                }))
            }
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                let ordering = match (&lhs, &rhs) {
                    (Value::Int(a), Value::Int(b)) => a.partial_cmp(b),
                    (Value::Text(a), Value::Text(b)) => a.partial_cmp(b),
                    _ => return Err(mismatched(&lhs, &rhs)),
                };
                let Some(ordering) = ordering else {
                    return Err(mismatched(&lhs, &rhs));
                };
                let result = match op {
                    BinOp::Lt => ordering.is_lt(),
                    BinOp::Le => ordering.is_le(),
                    BinOp::Gt => ordering.is_gt(),
                    BinOp::Ge => ordering.is_ge(),
                    _ => false,
                };
                Ok(Value::Bool(result))
            }
            BinOp::And | BinOp::Or => Err(Signal::Error(RunError::at(
                "POST-RUN-INTERNAL",
                "logical operator reached the strict binary evaluator",
                span,
            ))),
        }
    }

    fn eval_call(&self, env: &Arc<Env>, callee: &Expr, args: &[Expr], span: &Span) -> Eval<Value> {
        enum Target {
            User(String),
            Builtin(String),
            Indirect,
        }
        let target = match &callee.kind {
            ExprKind::Ident(ident) if self.shared.index.fns.contains_key(&ident.name) => {
                Target::User(ident.name.clone())
            }
            ExprKind::Ident(ident) if is_builtin(&ident.name) => {
                Target::Builtin(ident.name.clone())
            }
            _ => Target::Indirect,
        };
        let mut values = Vec::with_capacity(args.len());
        for arg in args {
            values.push(self.eval_expr(env, arg)?);
        }
        match target {
            Target::User(name) => self.call_function(&name, values, span),
            Target::Builtin(name) => self.call_builtin(&name, values, span),
            Target::Indirect => {
                let callee_value = self.eval_expr(env, callee)?;
                match callee_value {
                    Value::Fn(name) => self.call_function(&name, values, span),
                    other => Err(Signal::Error(RunError::at(
                        "POST-RUN-TYPE",
                        format!("call target is not a function, found {}", other.type_name()),
                        span,
                    ))),
                }
            }
        }
    }

    fn match_pattern(
        &self,
        pattern: &Pattern,
        value: &Value,
        bindings: &mut Vec<(String, Value)>,
    ) -> Eval<bool> {
        match pattern {
            Pattern::Wildcard { .. } => Ok(true),
            Pattern::Ident { name } => {
                bindings.push((name.name.clone(), value.clone()));
                Ok(true)
            }
            Pattern::Int { text, span } => {
                let cleaned = text.replace('_', "");
                let parsed = cleaned.parse::<i64>().map_err(|_| {
                    Signal::Error(RunError::at(
                        "POST-RUN-LITERAL",
                        format!("integer pattern `{}` is not a signed 64-bit Int", text),
                        span,
                    ))
                })?;
                Ok(matches!(value, Value::Int(actual) if *actual == parsed))
            }
            Pattern::String { text, .. } => {
                let parsed = string_literal_value(text);
                Ok(matches!(value, Value::Text(actual) if *actual == parsed))
            }
            Pattern::Bool { value: expected, .. } => {
                Ok(matches!(value, Value::Bool(actual) if actual == expected))
            }
            Pattern::Variant { span, .. } | Pattern::Record { span, .. } => Err(self.unsupported(
                span,
                "variant and record patterns (no enum/record declarations are part of the declared subset)",
            )),
        }
    }

    // -----------------------------------------------------------------
    // Effect handler evaluation (replay-based deep handlers)
    // -----------------------------------------------------------------

    fn eval_handler(
        &self,
        env: &Arc<Env>,
        body: &Expr,
        clauses: &[HandlerClause],
        span: &Span,
    ) -> Eval<Value> {
        let depth = self.handler_depth.get();
        if depth >= self.shared.limits.max_handler_depth {
            return Err(Signal::Error(RunError::at(
                "POST-RUN-HANDLER-DEPTH",
                format!(
                    "handler nesting limit {} exceeded",
                    self.shared.limits.max_handler_depth
                ),
                span,
            )));
        }
        self.shared.index.validate_handler(span, clauses)?;
        if !self.shared.index.handler_replay_safe(body, clauses) {
            return Err(Signal::Error(RunError::at(
                "POST-RUN-REPLAY-UNSAFE",
                "the handled body can reach a detached task, structured task, join_tasks or an indirect call; replay-based handler semantics require a replay-pure body (see docs/design/post-v1-runtime-semantics.md)",
                span,
            )));
        }
        self.check_forwarded_perform_replay_safe(body, clauses, span)?;
        let id = self.shared.next_frame_seq.fetch_add(1, Ordering::SeqCst) + 1;
        let frame = Rc::new(RefCell::new(HandlerFrame {
            id,
            clauses: clauses.to_vec(),
            body: body.clone(),
            env: env.clone(),
            trace: Vec::new(),
            replay: Vec::new(),
        }));
        SharedStats::inc(&self.shared.stats.handler_frames);
        self.handler_depth.set(depth + 1);
        self.handler_stack.borrow_mut().push(frame.clone());
        let outcome = self.drive_handler_body(&frame);
        self.handler_depth.set(depth);
        outcome
    }

    /// Forwarded-operation replay-safety check (part of the replay-purity
    /// precondition).
    ///
    /// Replaying a handled body re-executes operations that escape the frame
    /// and are claimed by an enclosing handler. Those operations are
    /// *forwarded*; the enclosing frame's matching clause runs again on every
    /// replay. That is observationally harmless only while the enclosing
    /// clause is itself replay-pure (and any operation that clause forwards is
    /// again claimed by a replay-pure clause). Before the handler body runs,
    /// every `perform` reachable from the body and the `return` clause is
    /// resolved to its dynamic handler:
    ///
    /// - resolved to this frame (`Own`): replay answers trace entries itself,
    ///   so the frame's own clauses stay exempt (as before);
    /// - resolved to a nested handler (`Nested`): `handler_replay_safe` already
    ///   requires nested handler clauses to be replay-pure;
    /// - resolved to an enclosing frame (`Enclosing`): its matching clause must
    ///   pass `clause_effect_safe`;
    /// - unhandled: it would fail at runtime with `POST-RUN-UNHANDLED-PERFORM`,
    ///   so no side effect can be duplicated.
    ///
    /// If an enclosing clause is not replay-pure, the handler is refused with
    /// `POST-RUN-REPLAY-UNSAFE` before its body runs instead of silently
    /// repeating the forwarded dispatch (for example spawning a detached task
    /// on every inner replay).
    fn check_forwarded_perform_replay_safe(
        &self,
        body: &Expr,
        clauses: &[HandlerClause],
        span: &Span,
    ) -> Result<(), RunError> {
        let stack: Vec<Rc<RefCell<HandlerFrame>>> = self.handler_stack.borrow().clone();
        if stack.is_empty() {
            return Ok(());
        }
        let enclosing: Vec<HashSet<String>> = stack
            .iter()
            .rev()
            .map(|frame| clause_op_names(&frame.borrow().clauses))
            .collect();
        let own_ops = clause_op_names(clauses);
        let body_sites = self
            .shared
            .index
            .resolve_performs(body, &own_ops, &enclosing);
        self.check_forwarded_sites("handled body", &body_sites, &stack, span)?;
        // A `return` clause runs while its own frame is off the handler stack,
        // so its operations resolve against enclosing frames only.
        let no_own: HashSet<String> = HashSet::new();
        for clause in clauses {
            if let HandlerClause::Return { body, .. } = clause {
                let sites = self
                    .shared
                    .index
                    .resolve_performs(body, &no_own, &enclosing);
                self.check_forwarded_sites("return clause", &sites, &stack, span)?;
            }
        }
        Ok(())
    }

    fn check_forwarded_sites(
        &self,
        where_: &str,
        sites: &[PerformTarget],
        stack: &[Rc<RefCell<HandlerFrame>>],
        span: &Span,
    ) -> Result<(), RunError> {
        for site in sites {
            if let PerformTarget::Enclosing { index, op } = site {
                let g_pos = stack.len() - 1 - *index;
                let mut visiting: HashSet<(u64, String)> = HashSet::new();
                if !self.clause_effect_safe(stack, g_pos, op, &mut visiting) {
                    let frame = stack[g_pos].borrow();
                    return Err(RunError::at(
                        "POST-RUN-REPLAY-UNSAFE",
                        format!(
                            "the {where_} can forward operation `{op}` to the clause of enclosing handler frame #{}; that clause is not replay-pure (it can spawn/join tasks, use function values or indirect calls, or forward further to a clause that can). Re-executing the body on `resume` would repeat the forwarded dispatch, so the handler is refused instead of duplicating side effects (see docs/design/post-v1-runtime-semantics.md, replay-purity precondition)",
                            frame.id
                        ),
                        span,
                    ));
                }
            }
        }
        Ok(())
    }

    /// True when re-running `op_name`'s clause of the enclosing frame at
    /// `stack[g_pos]` cannot duplicate observable work: its body is
    /// replay-pure and every operation that clause forwards to a frame further
    /// out is claimed by a clause that is itself effect-safe. Cycles are
    /// treated as safe once revisited; any impure clause in a cycle is caught
    /// on its own visit.
    fn clause_effect_safe(
        &self,
        stack: &[Rc<RefCell<HandlerFrame>>],
        g_pos: usize,
        op_name: &str,
        visiting: &mut HashSet<(u64, String)>,
    ) -> bool {
        let frame = stack[g_pos].clone();
        let gid = frame.borrow().id;
        let key = (gid, op_name.to_string());
        if !visiting.insert(key.clone()) {
            return true;
        }
        let clause_body = frame
            .borrow()
            .clauses
            .iter()
            .find_map(|clause| match clause {
                HandlerClause::Op { op, body, .. } if op.name == op_name => Some(body.clone()),
                _ => None,
            });
        let safe = match clause_body {
            None => true,
            Some(clause_body) => {
                if !self.shared.index.replay_safe(&clause_body) {
                    false
                } else {
                    // While this clause runs, its own frame is off the stack;
                    // operations it performs are claimed by frames further out.
                    let enclosing: Vec<HashSet<String>> = stack[..g_pos]
                        .iter()
                        .rev()
                        .map(|frame| clause_op_names(&frame.borrow().clauses))
                        .collect();
                    let no_own: HashSet<String> = HashSet::new();
                    let sites =
                        self.shared
                            .index
                            .resolve_performs(&clause_body, &no_own, &enclosing);
                    sites.iter().all(|site| match site {
                        PerformTarget::Enclosing { index, op } => {
                            let h_pos = g_pos - 1 - *index;
                            self.clause_effect_safe(stack, h_pos, op, visiting)
                        }
                        _ => true,
                    })
                }
            }
        };
        visiting.remove(&key);
        safe
    }

    /// Run the handler's body once (a fresh run, or a replay run when called
    /// from `do_resume`). Precondition: `frame` is on top of `handler_stack`;
    /// the frame is popped before any clause or return clause runs, so
    /// operations performed by clauses are handled by enclosing handlers.
    fn drive_handler_body(&self, frame: &Rc<RefCell<HandlerFrame>>) -> Eval<Value> {
        let (id, body, env) = {
            let borrowed = frame.borrow();
            (borrowed.id, borrowed.body.clone(), borrowed.env.clone())
        };
        // A handler body is never lexically inside a handler clause: the
        // caller's resume context must not leak into the replayed body.
        let saved_resume = std::mem::take(&mut *self.resume_stack.borrow_mut());
        let evaluated = self.eval_expr(&env, &body);
        *self.resume_stack.borrow_mut() = saved_resume;
        self.pop_frame(id);
        match evaluated {
            Ok(value) => self.apply_return_clause(frame, value),
            Err(Signal::Perform {
                frame: target,
                idx,
                op,
                args,
            }) if target == id => {
                SharedStats::inc(&self.shared.stats.handler_dispatches);
                self.eval_op_clause(frame, idx, &op, args)
            }
            Err(other) => Err(other),
        }
    }

    fn pop_frame(&self, id: u64) {
        let mut stack = self.handler_stack.borrow_mut();
        if let Some(last) = stack.last() {
            if last.borrow().id == id {
                stack.pop();
                return;
            }
        }
        if let Some(position) = stack.iter().position(|frame| frame.borrow().id == id) {
            stack.remove(position);
        }
    }

    fn apply_return_clause(&self, frame: &Rc<RefCell<HandlerFrame>>, value: Value) -> Eval<Value> {
        let (clause, env) = {
            let borrowed = frame.borrow();
            let clause = borrowed.clauses.iter().find_map(|clause| match clause {
                HandlerClause::Return { binding, body, .. } => {
                    Some((binding.name.clone(), body.clone()))
                }
                _ => None,
            });
            (clause, borrowed.env.clone())
        };
        match clause {
            Some((name, body)) => {
                let child = Env::with_binding(&env, &name, value, false);
                let saved_resume = std::mem::take(&mut *self.resume_stack.borrow_mut());
                let result = self.eval_expr(&child, &body);
                *self.resume_stack.borrow_mut() = saved_resume;
                result
            }
            None => Ok(value),
        }
    }

    fn eval_op_clause(
        &self,
        frame: &Rc<RefCell<HandlerFrame>>,
        idx: usize,
        op: &str,
        args: Vec<Value>,
    ) -> Eval<Value> {
        let (clause, env) = {
            let borrowed = frame.borrow();
            let clause = borrowed.clauses.iter().find_map(|clause| match clause {
                HandlerClause::Op {
                    op: clause_op,
                    params,
                    body,
                    ..
                } if clause_op.name == op => Some((params.clone(), body.clone())),
                _ => None,
            });
            (clause, borrowed.env.clone())
        };
        let Some((params, body)) = clause else {
            return Err(Signal::Error(RunError::new(
                "POST-RUN-INTERNAL",
                format!(
                    "handler dispatch for `{}` reached a frame without a matching clause",
                    op
                ),
            )));
        };
        let mut child = env;
        for (param, arg) in params.iter().zip(args.into_iter()) {
            child = Env::with_binding(&child, &param.name, arg, false);
        }
        let resumed = Rc::new(StdCell::new(false));
        let context = ResumeCtx {
            frame: frame.clone(),
            idx,
            resumed: resumed.clone(),
        };
        self.resume_stack.borrow_mut().push(context);
        let result = self.eval_expr(&child, &body);
        self.resume_stack.borrow_mut().pop();
        if result.is_ok() && !resumed.get() {
            // The clause completed without resuming: it aborted, and its value
            // is the result of the handled expression.
            SharedStats::inc(&self.shared.stats.handler_aborts);
        }
        result
    }

    /// Execute `resume(v)` for the innermost handler clause.
    ///
    /// A fresh replay level is pushed and the handled body is re-executed from
    /// its start. Operations before `idx` return their recorded results (with
    /// a divergence check on name and arguments), the operation at `idx`
    /// returns `v`, and later operations are dispatched to the handler live.
    fn do_resume(&self, context: &ResumeCtx, value: Value) -> Eval<Value> {
        let total = self.shared.total_resumes.fetch_add(1, Ordering::SeqCst) + 1;
        if total > self.shared.limits.max_resumes {
            self.shared.total_resumes.fetch_sub(1, Ordering::SeqCst);
            return Err(Signal::Error(RunError::new(
                "POST-RUN-RESUME-LIMIT",
                format!(
                    "run exceeded the declared limit of {} resumes",
                    self.shared.limits.max_resumes
                ),
            )));
        }
        let idx = context.idx;
        {
            let mut frame = context.frame.borrow_mut();
            if idx >= frame.trace.len() {
                return Err(Signal::Error(RunError::new(
                    "POST-RUN-INTERNAL",
                    "resume refers to a handler operation that is not in the trace",
                )));
            }
            frame.trace.truncate(idx + 1);
            frame.trace[idx].result = Some(value.clone());
            frame.replay.push(ReplayLevel {
                prefix_len: idx,
                value,
                next_index: 0,
            });
        }
        context.resumed.set(true);
        SharedStats::inc(&self.shared.stats.resumes);
        SharedStats::inc(&self.shared.stats.replay_runs);
        self.handler_stack.borrow_mut().push(context.frame.clone());
        let outcome = self.drive_handler_body(&context.frame);
        {
            let mut frame = context.frame.borrow_mut();
            frame.replay.pop();
        }
        outcome
    }

    fn find_handler(&self, op: &str) -> Option<Rc<RefCell<HandlerFrame>>> {
        let stack = self.handler_stack.borrow();
        for frame in stack.iter().rev() {
            let matches = frame.borrow().clauses.iter().any(|clause| {
                matches!(clause, HandlerClause::Op { op: clause_op, .. } if clause_op.name == op)
            });
            if matches {
                return Some(frame.clone());
            }
        }
        None
    }

    fn eval_perform(
        &self,
        env: &Arc<Env>,
        effect: Option<&Ident>,
        op: &Ident,
        arg_exprs: &[Expr],
        span: &Span,
    ) -> Eval<Value> {
        let arity = self.shared.index.resolve_perform(effect, op)?;
        if arg_exprs.len() != arity {
            return Err(Signal::Error(RunError::at(
                "POST-RUN-EFFECT-ARITY",
                format!(
                    "perform {} supplies {} argument(s) but the operation is declared with {}",
                    op.name,
                    arg_exprs.len(),
                    arity
                ),
                span,
            )));
        }
        let mut args = Vec::with_capacity(arg_exprs.len());
        for arg in arg_exprs {
            args.push(self.eval_expr(env, arg)?);
        }
        let Some(frame) = self.find_handler(&op.name) else {
            return Err(Signal::Error(RunError::at(
                "POST-RUN-UNHANDLED-PERFORM",
                format!(
                    "perform {} has no enclosing handler clause; a handler is required for every operation",
                    op.name
                ),
                span,
            )));
        };
        let (frame_id, disposition) = {
            let mut borrowed = frame.borrow_mut();
            let id = borrowed.id;
            let replay = borrowed.replay.last_mut().map(|level| {
                let idx = level.next_index;
                level.next_index += 1;
                (idx, level.prefix_len, level.value.clone())
            });
            let resolved: Result<Disposition, String> = match replay {
                Some((idx, prefix_len, level_value)) => {
                    if idx < prefix_len {
                        let performed_effect = effect.map(|ident| ident.name.clone());
                        match borrowed.trace.get(idx) {
                            None => Err(format!(
                                "replay reached operation `{}` at index {} with no recorded trace entry",
                                op.name, idx
                            )),
                            Some(entry)
                                if entry.op != op.name
                                    || entry.args != args
                                    || entry.effect != performed_effect =>
                            {
                                Err(format!(
                                    "replay diverged at trace index {}: recorded `{}` but the replayed body performed `{}`",
                                    idx, entry.op, op.name
                                ))
                            }
                            Some(entry) => match &entry.result {
                                Some(result) => {
                                    SharedStats::inc(&self.shared.stats.replay_recorded_returns);
                                    Ok(Disposition::Recorded(result.clone()))
                                }
                                None => Err(format!(
                                    "replay reached traced operation `{}` at index {} before it had a recorded result",
                                    op.name, idx
                                )),
                            },
                        }
                    } else if idx == prefix_len {
                        Ok(Disposition::Recorded(level_value))
                    } else {
                        Ok(Disposition::Live(idx))
                    }
                }
                None => Ok(Disposition::Live(borrowed.trace.len())),
            };
            let resolved = match resolved {
                Ok(disposition) => disposition,
                Err(message) => {
                    return Err(Signal::Error(RunError::at(
                        "POST-RUN-REPLAY-DIVERGED",
                        message,
                        span,
                    )));
                }
            };
            if let Disposition::Live(idx) = &resolved {
                let idx = *idx;
                if borrowed.trace.len() > idx {
                    borrowed.trace.truncate(idx);
                }
                if borrowed.trace.len() != idx {
                    return Err(Signal::Error(RunError::at(
                        "POST-RUN-INTERNAL",
                        format!(
                            "handler trace is out of order at index {} (trace length {})",
                            idx,
                            borrowed.trace.len()
                        ),
                        span,
                    )));
                }
                if borrowed.trace.len() >= self.shared.limits.max_trace {
                    return Err(Signal::Error(RunError::at(
                        "POST-RUN-TRACE-LIMIT",
                        format!(
                            "handler frame exceeded the declared trace limit of {} operations",
                            self.shared.limits.max_trace
                        ),
                        span,
                    )));
                }
                borrowed.trace.push(TraceEntry {
                    effect: effect.map(|ident| ident.name.clone()),
                    op: op.name.clone(),
                    args: args.clone(),
                    result: None,
                });
            }
            (id, resolved)
        };
        if let Disposition::Recorded(value) = disposition {
            return Ok(value);
        }
        let idx = match disposition {
            Disposition::Live(idx) => idx,
            Disposition::Recorded(_) => {
                return Err(Signal::Error(RunError::new(
                    "POST-RUN-INTERNAL",
                    "perform disposition changed between checks",
                )))
            }
        };
        Err(Signal::Perform {
            frame: frame_id,
            idx,
            op: op.name.clone(),
            args,
        })
    }

    // -----------------------------------------------------------------
    // Host builtins
    // -----------------------------------------------------------------

    fn call_builtin(&self, name: &str, args: Vec<Value>, span: &Span) -> Eval<Value> {
        let arity_error = |expected: usize| {
            Signal::Error(RunError::at(
                "POST-RUN-CALL-ARITY",
                format!(
                    "builtin `{}` expects {} argument(s), received {}",
                    name,
                    expected,
                    args.len()
                ),
                span,
            ))
        };
        match name {
            BUILTIN_JOIN_TASKS => {
                if !args.is_empty() {
                    return Err(arity_error(0));
                }
                SharedStats::inc(&self.shared.stats.task_joins_called);
                let joined = self.join_children("join_tasks")?;
                Ok(Value::Int(joined as i64))
            }
            BUILTIN_SLEEP_MS => {
                if args.len() != 1 {
                    return Err(arity_error(1));
                }
                let millis = match &args[0] {
                    Value::Int(value) => *value,
                    other => {
                        return Err(Signal::Error(RunError::at(
                            "POST-RUN-TYPE",
                            format!(
                                "builtin `sleep_ms` expects an Int argument, found {}",
                                other.type_name()
                            ),
                            span,
                        )))
                    }
                };
                if millis < 0 {
                    return Err(Signal::Error(RunError::at(
                        "POST-RUN-BAD-ARGUMENT",
                        "builtin `sleep_ms` requires a non-negative duration",
                        span,
                    )));
                }
                let millis = millis as u64;
                if millis > self.shared.limits.max_sleep_ms {
                    return Err(Signal::Error(RunError::at(
                        "POST-RUN-SLEEP-LIMIT",
                        format!(
                            "sleep_ms({}) exceeds the declared limit of {} ms",
                            millis, self.shared.limits.max_sleep_ms
                        ),
                        span,
                    )));
                }
                thread::sleep(Duration::from_millis(millis));
                Ok(Value::Unit)
            }
            BUILTIN_THREAD_ID => {
                if !args.is_empty() {
                    return Err(arity_error(0));
                }
                Ok(Value::Int(self.logical_thread as i64))
            }
            BUILTIN_YIELD_NOW => {
                if !args.is_empty() {
                    return Err(arity_error(0));
                }
                thread::yield_now();
                Ok(Value::Unit)
            }
            other => Err(Signal::Error(RunError::at(
                "POST-RUN-INTERNAL",
                format!("unknown builtin `{}`", other),
                span,
            ))),
        }
    }

    // -----------------------------------------------------------------
    // Detached tasks
    // -----------------------------------------------------------------

    fn spawn_detached(&self, name: &Ident, body: &[Stmt], env: &Arc<Env>, span: &Span) -> Eval<()> {
        let seq = self.shared.next_task_seq.fetch_add(1, Ordering::SeqCst) + 1;
        let (task_limit, resource_bound) =
            crate::resource::task_limit(self.shared.limits.max_tasks);
        if seq > task_limit {
            let message = if resource_bound {
                format!(
                    "spawning detached task `{}` would exceed the resource contract limit of {} tasks per run",
                    name.name, task_limit
                )
            } else {
                format!(
                    "spawning detached task `{}` would exceed the declared limit of {} tasks per run",
                    name.name, task_limit
                )
            };
            return Err(Signal::Error(RunError::at(
                "POST-RUN-TASK-LIMIT",
                message,
                &name.span,
            )));
        }
        // Allocate the logical thread id at spawn time so it follows spawn
        // order deterministically (main is 1, the first spawned task is 2).
        let logical_thread = self.shared.next_thread_seq.fetch_add(1, Ordering::SeqCst) + 2;
        let record = Arc::new(Mutex::new(TaskRecord {
            seq,
            name: name.name.clone(),
            parent: self.task_label.clone(),
            logical_thread,
            thread: "pending".to_string(),
            state: "pending".to_string(),
            result: None,
            error: None,
            joined: false,
            started_us: 0,
            finished_us: 0,
        }));
        lock(&self.shared.tasks).push(record.clone());
        let task_label = format!("{}#{}", name.name, seq);
        let shared = self.shared.clone();
        let task_body = body.to_vec();
        let task_env = env.clone();
        let thread_name = format!("themis-task-{}", seq);
        let record_for_thread = record.clone();
        let result = thread::Builder::new().name(thread_name).spawn(move || {
            let started = micros_since(shared.start);
            let thread_identity = format!("{:?}", thread::current().id());
            {
                let mut rec = lock(&record_for_thread);
                rec.thread = thread_identity;
                rec.state = "running".to_string();
                rec.started_us = started;
            }
            let interpreter = Interp::new(shared.clone(), task_label.clone(), logical_thread);
            let guarded = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                interpreter.run_task_body(&task_body, &task_env)
            }));
            let result: Result<Value, RunError> = match guarded {
                Ok(outcome) => outcome,
                Err(_) => Err(RunError::new(
                    "POST-RUN-TASK-PANIC",
                    "detached task thread terminated by an unexpected internal panic",
                )),
            };
            let name = task_label.clone();
            let finished = micros_since(shared.start);
            {
                let mut rec = lock(&record_for_thread);
                rec.finished_us = finished;
                match &result {
                    Ok(value) => {
                        rec.state = "completed".to_string();
                        rec.result = Some(value.clone());
                    }
                    Err(error) => {
                        rec.state = "failed".to_string();
                        rec.error = Some((error.code.to_string(), error.message.clone()));
                    }
                }
            }
            TaskOutcome {
                record: record_for_thread,
                name,
                result,
            }
        });
        match result {
            Ok(handle) => {
                SharedStats::inc(&self.shared.stats.tasks_spawned);
                self.children.borrow_mut().push(handle);
                Ok(())
            }
            Err(io_error) => {
                {
                    let mut rec = lock(&record);
                    rec.state = "failed".to_string();
                    rec.finished_us = micros_since(self.shared.start);
                    rec.error = Some((
                        "POST-RUN-TASK-SPAWN".to_string(),
                        format!(
                            "could not spawn OS thread for detached task `{}`: {}",
                            name.name, io_error
                        ),
                    ));
                }
                Err(Signal::Error(RunError::at(
                    "POST-RUN-TASK-SPAWN",
                    format!(
                        "could not spawn OS thread for detached task `{}`: {}",
                        name.name, io_error
                    ),
                    span,
                )))
            }
        }
    }

    /// Body of a detached task thread: execute the statements (a task body
    /// returns Unit, like the static tier checks; falling off the end yields
    /// unit; a non-unit `ret` is `POST-RUN-TASK-RET`), then join the tasks this
    /// task spawned before it is recorded as finished.
    fn run_task_body(&self, body: &[Stmt], env: &Arc<Env>) -> Result<Value, RunError> {
        let mut local_env = env.clone();
        let executed = self.exec_stmts(body, &mut local_env);
        let value = match executed {
            Ok(Some(Value::Unit)) => Ok(Value::Unit),
            Ok(Some(other)) => Err(RunError::new(
                "POST-RUN-TASK-RET",
                format!(
                    "a detached task body must return Unit (the static tier checks task bodies with return type Unit), found {}",
                    other.type_name()
                ),
            )),
            Ok(None) => Ok(Value::Unit),
            Err(Signal::Error(error)) => Err(error),
            Err(Signal::Perform { .. }) => Err(RunError::new(
                "POST-RUN-UNHANDLED-PERFORM",
                "an effect operation escaped the detached task without a handler",
            )),
        };
        let children = self.join_children("task-exit");
        match (value, children) {
            (Err(error), _) => Err(error),
            (Ok(_), Err(Signal::Error(error))) => Err(error),
            (Ok(_), Err(Signal::Perform { .. })) => Err(RunError::new(
                "POST-RUN-INTERNAL",
                "join_children produced a perform signal",
            )),
            (Ok(value), Ok(_)) => Ok(value),
        }
    }

    /// Join every task this thread spawned, with a real `JoinHandle::join`.
    /// Returns the number of successfully joined tasks; a failed task makes
    /// the join fail with `POST-RUN-JOIN-FAILED` after every handle is joined.
    fn join_children(&self, trigger: &str) -> Eval<usize> {
        let handles: Vec<JoinHandle<TaskOutcome>> = self.children.borrow_mut().drain(..).collect();
        let mut joined = 0usize;
        let mut joined_handles = 0usize;
        let mut failures: Vec<String> = Vec::new();
        for handle in handles {
            let outcome = match handle.join() {
                Ok(outcome) => outcome,
                Err(_) => {
                    joined_handles += 1;
                    failures.push(
                        "a detached task thread terminated by an unexpected panic".to_string(),
                    );
                    continue;
                }
            };
            joined_handles += 1;
            let mut rec = lock(&outcome.record);
            rec.joined = true;
            drop(rec);
            match &outcome.result {
                Ok(_) => joined += 1,
                Err(error) => failures.push(format!(
                    "task {}: {} ({})",
                    outcome.name, error.message, error.code
                )),
            }
        }
        self.shared
            .stats
            .tasks_joined
            .fetch_add(joined_handles as u64, Ordering::SeqCst);
        if failures.is_empty() {
            Ok(joined)
        } else {
            Err(Signal::Error(RunError::new(
                "POST-RUN-JOIN-FAILED",
                format!(
                    "{}: {} detached task(s) failed: {}",
                    trigger,
                    failures.len(),
                    failures.join("; ")
                ),
            )))
        }
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Operation clause names of one handler expression.
fn clause_op_names(clauses: &[HandlerClause]) -> HashSet<String> {
    clauses
        .iter()
        .filter_map(|clause| match clause {
            HandlerClause::Op { op, .. } => Some(op.name.clone()),
            _ => None,
        })
        .collect()
}

fn value_equality(lhs: &Value, rhs: &Value) -> Option<bool> {
    match (lhs, rhs) {
        (Value::Int(a), Value::Int(b)) => Some(a == b),
        (Value::Bool(a), Value::Bool(b)) => Some(a == b),
        (Value::Text(a), Value::Text(b)) => Some(a == b),
        (Value::Unit, Value::Unit) => Some(true),
        (Value::Tuple(a), Value::Tuple(b)) => {
            if a.len() != b.len() {
                return Some(false);
            }
            let mut equal = true;
            for (left, right) in a.iter().zip(b.iter()) {
                equal = equal && value_equality(left, right).unwrap_or(false);
            }
            Some(equal)
        }
        (Value::Fn(a), Value::Fn(b)) => Some(a == b),
        _ => None,
    }
}

fn stmt_kind(stmt: &Stmt) -> &'static str {
    match stmt {
        Stmt::Let { .. } => "let",
        Stmt::Assign { .. } => "assign",
        Stmt::Ret { .. } => "ret",
        Stmt::Scope { .. } => "scope",
        Stmt::Task { .. } => "task",
        Stmt::Region { .. } => "region",
        Stmt::Checkpoint { .. } => "checkpoint",
        Stmt::Load { .. } => "load",
        Stmt::Unload { .. } => "unload",
        Stmt::Expr { .. } => "expr",
        Stmt::DetachedTask { .. } => "detached task",
    }
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

pub fn run_module(module: &Module, options: &Options) -> RunReport {
    // Validate the runtime resource contract before executing any source;
    // an invalid THEMIS_RESOURCE_* value exits 2 with RES-E-* diagnostic.
    crate::resource::init();
    let start = Instant::now();
    let mut report = RunReport {
        ok: false,
        phase: "validate".to_string(),
        module_name: Some(module.name.name.clone()),
        module_id: Some(string_literal_value(&module.id.name)),
        entry: options.entry.clone(),
        result: None,
        error: None,
        parse_diagnostics: Vec::new(),
        tasks: Vec::new(),
        main_thread: String::new(),
        stats: Stats::default(),
        elapsed_us: 0,
        limits: options.limits.clone(),
    };
    let index = match ModuleIndex::build(module) {
        Ok(index) => index,
        Err(error) => {
            report.error = Some(error);
            report.elapsed_us = micros_since(start);
            return report;
        }
    };
    if let Err(error) = index.validate() {
        report.error = Some(error);
        report.elapsed_us = micros_since(start);
        return report;
    }
    let entry_span = match index.function(&options.entry) {
        Some(function) => {
            if !function.params.is_empty() {
                report.error = Some(RunError::at(
                    "POST-RUN-ENTRY-ARITY",
                    format!(
                        "entry function `{}` must take no parameters, found {}",
                        options.entry,
                        function.params.len()
                    ),
                    &function.span,
                ));
                report.elapsed_us = micros_since(start);
                return report;
            }
            function.span.clone()
        }
        None => {
            report.error = Some(RunError::new(
                "POST-RUN-NO-ENTRY",
                format!(
                    "module has no entry function `{}`; the declared post-V1 runtime subset requires a no-parameter entry function returning the program result",
                    options.entry
                ),
            ));
            report.elapsed_us = micros_since(start);
            return report;
        }
    };

    let shared = Arc::new(Shared {
        index,
        limits: options.limits.clone(),
        stats: SharedStats::default(),
        start,
        tasks: Mutex::new(Vec::new()),
        next_task_seq: AtomicU64::new(0),
        next_thread_seq: AtomicU64::new(0),
        next_frame_seq: AtomicU64::new(0),
        total_resumes: AtomicU64::new(0),
    });
    report.main_thread = format!("{:?}", thread::current().id());
    report.phase = "run".to_string();
    let interp = Interp::new(shared.clone(), "main".to_string(), 1);
    let call = interp.call_function(&options.entry, Vec::new(), &entry_span);
    let mut error: Option<RunError> = match call {
        Ok(value) => {
            report.result = Some(value);
            None
        }
        Err(Signal::Error(error)) => Some(error),
        Err(Signal::Perform { .. }) => Some(RunError::new(
            "POST-RUN-UNHANDLED-PERFORM",
            "an effect operation escaped the entry function without a handler",
        )),
    };
    // Program exit is the lifetime boundary of detached tasks: join every
    // task the entry thread spawned with a real thread join before reporting.
    match interp.join_children("program-exit") {
        Ok(_) => {}
        Err(Signal::Error(join_error)) => {
            if error.is_none() {
                error = Some(join_error);
            }
        }
        Err(Signal::Perform { .. }) => {
            if error.is_none() {
                error = Some(RunError::new(
                    "POST-RUN-INTERNAL",
                    "program exit join produced a perform signal",
                ));
            }
        }
    }
    if error.is_some() {
        report.result = None;
    }
    report.ok = error.is_none();
    report.error = error;
    report.stats = shared.stats.snapshot();
    let mut tasks: Vec<TaskSnapshot> = {
        let records = lock(&shared.tasks);
        records
            .iter()
            .map(|record| lock(record).snapshot())
            .collect()
    };
    tasks.sort_by_key(|task| task.seq);
    report.tasks = tasks;
    report.elapsed_us = micros_since(start);
    report
}

/// Run source text through the parser and then the runtime. Parse failures are
/// reported with `phase: "parse"` and the parser's own diagnostics; the runtime
/// never receives a partially parsed module.
pub fn run_source(source: &str, options: &Options, file: &str) -> RunReport {
    let parsed: ParseResult = parse_module(source.as_bytes(), file);
    if !parsed.ok || parsed.module.is_none() {
        let diagnostics: Vec<Json> = parsed
            .diagnostics
            .iter()
            .map(|diagnostic| parse_json(&diagnostic.to_json()).unwrap_or(Json::Null))
            .collect();
        return RunReport {
            ok: false,
            phase: "parse".to_string(),
            module_name: None,
            module_id: None,
            entry: options.entry.clone(),
            result: None,
            error: None,
            parse_diagnostics: diagnostics,
            tasks: Vec::new(),
            main_thread: String::new(),
            stats: Stats::default(),
            elapsed_us: 0,
            limits: options.limits.clone(),
        };
    }
    run_module(&parsed.module.expect("parsed ok module"), options)
}
