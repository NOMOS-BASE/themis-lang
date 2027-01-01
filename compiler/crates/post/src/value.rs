// SPDX-License-Identifier: Apache-2.0

//! Runtime values and the lexical environment of `themis-post-run`.
//!
//! Variables live in `Arc<Mutex<Value>>` cells so that a detached task, which
//! receives the spawner's lexical environment, shares mutable state with the
//! spawner through the same cell rather than through a copy. Reads and writes
//! take the cell's mutex, so the runtime itself never has a data race; the
//! memory model of the post-V1 subset is therefore mutual exclusion per
//! variable, not the V1 atomic/aliasing model.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use themis_parser::Json;

pub type Cell = Arc<Mutex<Value>>;

/// Lock a mutex without panicking on poisoning. The runtime never leaves a
/// mutex locked while a user-visible panic can happen, but the fallback keeps
/// the interpreter panic-free even on an internal fault.
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[derive(Clone, Debug)]
pub struct Binding {
    pub cell: Cell,
    pub mutable: bool,
}

#[derive(Debug)]
pub struct Env {
    parent: Option<Arc<Env>>,
    vars: HashMap<String, Binding>,
    /// Estimated bytes charged to the runtime memory budget for this binding
    /// frame (released when the frame drops).
    accounted_bytes: u64,
}

impl Drop for Env {
    fn drop(&mut self) {
        crate::resource::release_env(self.accounted_bytes);
    }
}

impl Env {
    pub fn root() -> Arc<Env> {
        let accounted_bytes = crate::resource::charge_env(crate::resource::root_bytes());
        Arc::new(Env {
            parent: None,
            vars: HashMap::new(),
            accounted_bytes,
        })
    }

    /// Extend `parent` with one fresh binding. The frame/entry/value estimate
    /// is charged against the explicit `THEMIS_RESOURCE_MEMORY_LIMIT_BYTES`
    /// budget; exceeding it fails fast with `RES-E-MEMORY-QUOTA` (exit 70).
    pub fn with_binding(parent: &Arc<Env>, name: &str, value: Value, mutable: bool) -> Arc<Env> {
        let accounted_bytes =
            crate::resource::charge_env(crate::resource::binding_bytes(name, &value));
        let mut vars = HashMap::new();
        vars.insert(
            name.to_string(),
            Binding {
                cell: Arc::new(Mutex::new(value)),
                mutable,
            },
        );
        Arc::new(Env {
            parent: Some(parent.clone()),
            vars,
            accounted_bytes,
        })
    }

    pub fn lookup(&self, name: &str) -> Option<Binding> {
        if let Some(binding) = self.vars.get(name) {
            return Some(binding.clone());
        }
        match &self.parent {
            Some(parent) => parent.lookup(name),
            None => None,
        }
    }
}

/// A value of the declared post-V1 runtime subset.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Int(i64),
    Bool(bool),
    Text(String),
    Unit,
    Tuple(Vec<Value>),
    /// A first-class reference to a module-level function; top-level functions
    /// carry no captured environment, so the name is the whole value.
    Fn(String),
}

impl Value {
    pub fn kind(&self) -> &'static str {
        match self {
            Value::Int(_) => "int",
            Value::Bool(_) => "bool",
            Value::Text(_) => "text",
            Value::Unit => "unit",
            Value::Tuple(_) => "tuple",
            Value::Fn(_) => "fn",
        }
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Int(_) => "Int",
            Value::Bool(_) => "Bool",
            Value::Text(_) => "Text",
            Value::Unit => "Unit",
            Value::Tuple(_) => "Tuple",
            Value::Fn(_) => "Fn",
        }
    }

    /// JSON encoding used by the run report: Int/Bool/Text map to the native
    /// JSON types, Unit to null, Tuple to an array and Fn to `"fn:NAME"`.
    pub fn to_json(&self) -> Json {
        match self {
            Value::Int(v) => Json::Num(v.to_string()),
            Value::Bool(v) => Json::Bool(*v),
            Value::Text(v) => Json::Str(v.clone()),
            Value::Unit => Json::Null,
            Value::Tuple(items) => Json::Arr(items.iter().map(Value::to_json).collect()),
            Value::Fn(name) => Json::Str(format!("fn:{}", name)),
        }
    }

    /// Human-readable rendering for diagnostics.
    pub fn display(&self) -> String {
        match self {
            Value::Int(v) => v.to_string(),
            Value::Bool(v) => v.to_string(),
            Value::Text(v) => format!("{:?}", v),
            Value::Unit => "unit".to_string(),
            Value::Tuple(items) => {
                let parts: Vec<String> = items.iter().map(Value::display).collect();
                format!("({})", parts.join(", "))
            }
            Value::Fn(name) => format!("fn:{}", name),
        }
    }
}
