#![forbid(unsafe_code)]

//! Prototype Stage A1 runtime-evolution foundation (DR-ARCH-D13).
//!
//! This crate provides a module registry with stable `ModuleId`s, monotonic
//! `GenerationId`s, versioned export tables, dispatch indirection, two active
//! generations (`current` and `old`) and a minimal reachability registry with
//! fail-closed third-load rejection and generation-switch rollback.
//!
//! Deliberately NOT implemented here: state migration, an external supervisor,
//! process-generation replacement, and change classification / hot-swap
//! (those belong to Slice 4 / Stage F).

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use themis_vm::{Function, Value, ValueType};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ModuleId(String);

impl ModuleId {
    pub fn new(id: &str) -> Result<ModuleId, RuntimeError> {
        if id.is_empty() {
            return Err(RuntimeError::new(
                RuntimeErrorCode::InvalidExportTable,
                "module id must not be empty",
            ));
        }
        Ok(ModuleId(id.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct GenerationId(u64);

impl GenerationId {
    pub fn as_u64(self) -> u64 {
        self.0
    }
}

impl fmt::Display for GenerationId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "gen-{:04}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportKind {
    Function,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportType {
    pub params: Vec<ValueType>,
    pub result: ValueType,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportEntry {
    pub name: String,
    pub kind: ExportKind,
    pub ty: ExportType,
    pub function: String,
    pub generation: GenerationId,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExportTable {
    entries: BTreeMap<String, ExportEntry>,
}

impl ExportTable {
    pub fn get(&self, name: &str) -> Option<&ExportEntry> {
        self.entries.get(name)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &ExportEntry)> {
        self.entries
            .iter()
            .map(|(name, entry)| (name.as_str(), entry))
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportSpec {
    pub name: String,
    pub function: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HandleKind {
    Frame,
    Callback,
    FunctionRef,
    ExternalHandle,
    Thread,
    Task,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct HandleId(u64);

impl HandleId {
    pub fn as_u64(self) -> u64 {
        self.0
    }
}

#[derive(Debug)]
struct GenerationData {
    generation: GenerationId,
    module: Arc<themis_vm::Module>,
    export_table: ExportTable,
}

/// A live frame pinned to the generation snapshot it entered.
#[derive(Debug)]
pub struct Frame {
    generation_data: Arc<GenerationData>,
    handle_id: HandleId,
    function_id: String,
}

impl Frame {
    pub fn generation(&self) -> GenerationId {
        self.generation_data.generation
    }

    pub fn handle_id(&self) -> HandleId {
        self.handle_id
    }

    pub fn invoke(&self, args: &[Value]) -> Result<Value, RuntimeError> {
        themis_vm::eval(
            self.generation_data.module.as_ref(),
            &self.function_id,
            args,
        )
        .map_err(map_vm_error)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeErrorCode {
    UnknownModule,
    UnknownExport,
    LoadRejectedOldReachable,
    UnloadRejectedOldReachable,
    RollbackUnavailable,
    InvalidExportTable,
    InvalidHandle,
    UnknownGeneration,
    VmError,
    ReclaimUnavailable,
}

impl RuntimeErrorCode {
    pub const ALL: [RuntimeErrorCode; 10] = [
        RuntimeErrorCode::UnknownModule,
        RuntimeErrorCode::UnknownExport,
        RuntimeErrorCode::LoadRejectedOldReachable,
        RuntimeErrorCode::UnloadRejectedOldReachable,
        RuntimeErrorCode::RollbackUnavailable,
        RuntimeErrorCode::InvalidExportTable,
        RuntimeErrorCode::InvalidHandle,
        RuntimeErrorCode::UnknownGeneration,
        RuntimeErrorCode::VmError,
        RuntimeErrorCode::ReclaimUnavailable,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            RuntimeErrorCode::UnknownModule => "RT-01",
            RuntimeErrorCode::UnknownExport => "RT-02",
            RuntimeErrorCode::LoadRejectedOldReachable => "RT-03",
            RuntimeErrorCode::UnloadRejectedOldReachable => "RT-04",
            RuntimeErrorCode::RollbackUnavailable => "RT-05",
            RuntimeErrorCode::InvalidExportTable => "RT-06",
            RuntimeErrorCode::InvalidHandle => "RT-07",
            RuntimeErrorCode::UnknownGeneration => "RT-08",
            RuntimeErrorCode::VmError => "RT-09",
            RuntimeErrorCode::ReclaimUnavailable => "RT-10",
        }
    }
}

impl fmt::Display for RuntimeErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeError {
    pub code: RuntimeErrorCode,
    pub message: String,
}

impl RuntimeError {
    fn new(code: RuntimeErrorCode, message: impl Into<String>) -> RuntimeError {
        RuntimeError {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code.as_str(), self.message)
    }
}

impl std::error::Error for RuntimeError {}

fn map_vm_error(error: themis_vm::VmError) -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::VmError,
        format!("{}: {}", error.code.as_str(), error.message),
    )
}

#[derive(Debug)]
struct ModuleState {
    next_generation: u64,
    current: Option<Arc<GenerationData>>,
    old: Option<Arc<GenerationData>>,
}

impl ModuleState {
    fn new() -> ModuleState {
        ModuleState {
            next_generation: 1,
            current: None,
            old: None,
        }
    }
}

#[derive(Debug)]
struct HandleRecord {
    module: ModuleId,
    generation: GenerationId,
    kind: HandleKind,
}

#[derive(Debug)]
pub struct Runtime {
    modules: BTreeMap<ModuleId, ModuleState>,
    next_handle_id: u64,
    handles: BTreeMap<HandleId, HandleRecord>,
    handle_counts: BTreeMap<(ModuleId, GenerationId, HandleKind), usize>,
}

impl Runtime {
    pub fn new() -> Runtime {
        Runtime {
            modules: BTreeMap::new(),
            next_handle_id: 1,
            handles: BTreeMap::new(),
            handle_counts: BTreeMap::new(),
        }
    }

    /// Load a module generation.
    ///
    /// Fails closed with `RT-03` without changing state when an unreclaimed old
    /// generation is still reachable. An unreachable old generation is
    /// reclaimed automatically before the new generation is installed.
    pub fn load(
        &mut self,
        module: themis_vm::Module,
        exports: &[ExportSpec],
    ) -> Result<GenerationId, RuntimeError> {
        let module_id = ModuleId::new(&module.module_id)?;
        let resolved = resolve_exports(&module, exports)?;

        let mut next_num = 1;
        let mut next_counter = 2;
        if let Some(state) = self.modules.get(&module_id) {
            if let Some(old) = &state.old {
                if self.is_reachable(&module_id, old.generation) {
                    return Err(RuntimeError::new(
                        RuntimeErrorCode::LoadRejectedOldReachable,
                        format!("old generation {} is still reachable", old.generation),
                    ));
                }
            }
            next_num = state.next_generation;
            next_counter = state.next_generation.checked_add(1).ok_or_else(|| {
                RuntimeError::new(
                    RuntimeErrorCode::InvalidExportTable,
                    "generation id space exhausted",
                )
            })?;
        }

        let generation = GenerationId(next_num);
        let mut export_table = ExportTable::default();
        for (name, function, ty) in resolved {
            export_table.entries.insert(
                name.clone(),
                ExportEntry {
                    name,
                    kind: ExportKind::Function,
                    ty,
                    function,
                    generation,
                },
            );
        }
        let generation_data = Arc::new(GenerationData {
            generation,
            module: Arc::new(module),
            export_table,
        });

        let state = self
            .modules
            .entry(module_id)
            .or_insert_with(ModuleState::new);
        // Reaching this point means any old generation was unreachable and is
        // therefore safe to reclaim automatically.
        state.old = None;
        state.old = state.current.take();
        state.current = Some(generation_data);
        state.next_generation = next_counter;

        Ok(generation)
    }

    pub fn current_generation(&self, module: &ModuleId) -> Option<GenerationId> {
        self.modules
            .get(module)
            .and_then(|state| state.current.as_ref())
            .map(|generation| generation.generation)
    }

    pub fn old_generation(&self, module: &ModuleId) -> Option<GenerationId> {
        self.modules
            .get(module)
            .and_then(|state| state.old.as_ref())
            .map(|generation| generation.generation)
    }

    pub fn current_export_table(&self, module: &ModuleId) -> Option<&ExportTable> {
        self.modules
            .get(module)
            .and_then(|state| state.current.as_ref())
            .map(|generation| &generation.export_table)
    }

    /// Dispatch an export in the current generation's export table.
    pub fn call(
        &mut self,
        module: &ModuleId,
        export: &str,
        args: &[Value],
    ) -> Result<Value, RuntimeError> {
        let state = self.modules.get(module).ok_or_else(|| {
            RuntimeError::new(
                RuntimeErrorCode::UnknownModule,
                format!("unknown module `{}`", module.as_str()),
            )
        })?;
        let generation = state.current.as_ref().ok_or_else(|| {
            RuntimeError::new(
                RuntimeErrorCode::UnknownGeneration,
                format!("module `{}` has no current generation", module.as_str()),
            )
        })?;
        let entry = generation.export_table.get(export).ok_or_else(|| {
            RuntimeError::new(
                RuntimeErrorCode::UnknownExport,
                format!(
                    "unknown export `{}` in module `{}`",
                    export,
                    module.as_str()
                ),
            )
        })?;
        themis_vm::eval(generation.module.as_ref(), &entry.function, args).map_err(map_vm_error)
    }

    /// Enter a frame pinned to the current generation, acquiring a Frame handle.
    pub fn enter(&mut self, module: &ModuleId, export: &str) -> Result<Frame, RuntimeError> {
        let (generation_data, function_id, generation) = {
            let state = self.modules.get(module).ok_or_else(|| {
                RuntimeError::new(
                    RuntimeErrorCode::UnknownModule,
                    format!("unknown module `{}`", module.as_str()),
                )
            })?;
            let generation = state.current.as_ref().ok_or_else(|| {
                RuntimeError::new(
                    RuntimeErrorCode::UnknownGeneration,
                    format!("module `{}` has no current generation", module.as_str()),
                )
            })?;
            let entry = generation.export_table.get(export).ok_or_else(|| {
                RuntimeError::new(
                    RuntimeErrorCode::UnknownExport,
                    format!(
                        "unknown export `{}` in module `{}`",
                        export,
                        module.as_str()
                    ),
                )
            })?;
            (
                Arc::clone(generation),
                entry.function.clone(),
                generation.generation,
            )
        };
        let handle_id = self.allocate_handle(module.clone(), generation, HandleKind::Frame)?;
        Ok(Frame {
            generation_data,
            handle_id,
            function_id,
        })
    }

    /// Register a reachability handle on an existing current or old generation.
    pub fn register_handle(
        &mut self,
        module: &ModuleId,
        generation: GenerationId,
        kind: HandleKind,
    ) -> Result<HandleId, RuntimeError> {
        let known = {
            let state = self.modules.get(module).ok_or_else(|| {
                RuntimeError::new(
                    RuntimeErrorCode::UnknownModule,
                    format!("unknown module `{}`", module.as_str()),
                )
            })?;
            state
                .current
                .as_ref()
                .map(|current| current.generation)
                .filter(|current| *current == generation)
                .is_some()
                || state
                    .old
                    .as_ref()
                    .map(|old| old.generation)
                    .filter(|old| *old == generation)
                    .is_some()
        };
        if !known {
            return Err(RuntimeError::new(
                RuntimeErrorCode::UnknownGeneration,
                format!(
                    "generation {} is not active for module `{}`",
                    generation,
                    module.as_str()
                ),
            ));
        }
        self.allocate_handle(module.clone(), generation, kind)
    }

    pub fn release_handle(&mut self, handle: HandleId) -> Result<(), RuntimeError> {
        let record = self.handles.remove(&handle).ok_or_else(|| {
            RuntimeError::new(
                RuntimeErrorCode::InvalidHandle,
                format!("unknown or already released handle {}", handle.as_u64()),
            )
        })?;
        let key = (record.module, record.generation, record.kind);
        let remove_key = match self.handle_counts.get_mut(&key) {
            Some(count) => {
                if *count <= 1 {
                    true
                } else {
                    *count = count.saturating_sub(1);
                    false
                }
            }
            None => {
                return Err(RuntimeError::new(
                    RuntimeErrorCode::InvalidHandle,
                    format!("handle {} has no registry count", handle.as_u64()),
                ))
            }
        };
        if remove_key {
            self.handle_counts.remove(&key);
        }
        Ok(())
    }

    pub fn is_reachable(&self, module: &ModuleId, generation: GenerationId) -> bool {
        self.handle_counts
            .iter()
            .any(|((key_module, key_generation, _), count)| {
                key_module == module && *key_generation == generation && *count > 0
            })
    }

    /// Reclaim the old generation only when no live handle can reach it.
    pub fn reclaim_old(&mut self, module: &ModuleId) -> Result<GenerationId, RuntimeError> {
        let old_generation = {
            let state = self.modules.get(module).ok_or_else(|| {
                RuntimeError::new(
                    RuntimeErrorCode::UnknownModule,
                    format!("unknown module `{}`", module.as_str()),
                )
            })?;
            let old = state.old.as_ref().ok_or_else(|| {
                RuntimeError::new(
                    RuntimeErrorCode::ReclaimUnavailable,
                    format!("module `{}` has no old generation", module.as_str()),
                )
            })?;
            old.generation
        };
        if self.is_reachable(module, old_generation) {
            return Err(RuntimeError::new(
                RuntimeErrorCode::UnloadRejectedOldReachable,
                format!("old generation {} is still reachable", old_generation),
            ));
        }
        if let Some(state) = self.modules.get_mut(module) {
            state.old = None;
        }
        Ok(old_generation)
    }

    /// Roll back by swapping current <-> old.
    ///
    /// No state migration is performed: any observable state written by the
    /// newer generation is not carried back. This is only a switch of dispatch.
    pub fn rollback(&mut self, module: &ModuleId) -> Result<GenerationId, RuntimeError> {
        let state = self.modules.get_mut(module).ok_or_else(|| {
            RuntimeError::new(
                RuntimeErrorCode::UnknownModule,
                format!("unknown module `{}`", module.as_str()),
            )
        })?;
        let old = state.old.take().ok_or_else(|| {
            RuntimeError::new(
                RuntimeErrorCode::RollbackUnavailable,
                format!("module `{}` has no old generation", module.as_str()),
            )
        })?;
        let previous_current = state.current.replace(old);
        state.old = previous_current;
        let current = state.current.as_ref().ok_or_else(|| {
            RuntimeError::new(
                RuntimeErrorCode::UnknownGeneration,
                format!("module `{}` has no current generation", module.as_str()),
            )
        })?;
        Ok(current.generation)
    }

    fn allocate_handle(
        &mut self,
        module: ModuleId,
        generation: GenerationId,
        kind: HandleKind,
    ) -> Result<HandleId, RuntimeError> {
        let id = self.next_handle_id;
        self.next_handle_id = id.checked_add(1).ok_or_else(|| {
            RuntimeError::new(RuntimeErrorCode::InvalidHandle, "handle id space exhausted")
        })?;
        let handle_id = HandleId(id);
        self.handles.insert(
            handle_id,
            HandleRecord {
                module: module.clone(),
                generation,
                kind,
            },
        );
        let key = (module, generation, kind);
        let count = match self.handle_counts.get(&key) {
            Some(count) => *count,
            None => 0,
        };
        let next = count.checked_add(1).ok_or_else(|| {
            RuntimeError::new(
                RuntimeErrorCode::InvalidHandle,
                "handle count space exhausted",
            )
        })?;
        self.handle_counts.insert(key, next);
        Ok(handle_id)
    }
}

impl Default for Runtime {
    fn default() -> Runtime {
        Runtime::new()
    }
}

type ResolvedExport = (String, String, ExportType);

fn resolve_exports(
    module: &themis_vm::Module,
    exports: &[ExportSpec],
) -> Result<Vec<ResolvedExport>, RuntimeError> {
    let mut names = std::collections::BTreeSet::new();
    let mut resolved = Vec::with_capacity(exports.len());
    for spec in exports {
        if spec.name.is_empty() {
            return Err(RuntimeError::new(
                RuntimeErrorCode::InvalidExportTable,
                "export name must not be empty",
            ));
        }
        if !names.insert(spec.name.as_str()) {
            return Err(RuntimeError::new(
                RuntimeErrorCode::InvalidExportTable,
                format!("duplicate export name `{}`", spec.name),
            ));
        }
        let function: &Function = module.function(&spec.function).ok_or_else(|| {
            RuntimeError::new(
                RuntimeErrorCode::InvalidExportTable,
                format!(
                    "export `{}` targets unknown function `{}`",
                    spec.name, spec.function
                ),
            )
        })?;
        let ty = ExportType {
            params: function.params.iter().map(|param| param.ty).collect(),
            result: function.result,
        };
        resolved.push((spec.name.clone(), spec.function.clone(), ty));
    }
    Ok(resolved)
}
