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

pub mod evolution;
pub mod load_fixtures;
mod sha256;

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use themis_bytecode::{TypeToken, ValidatedModule};
use themis_vm::{ExecError, Function, Value, ValueType};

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

#[derive(Debug)]
pub enum LoadInput {
    Module(themis_vm::Module),
    Container(themis_bytecode::Container),
    Bytes(Vec<u8>),
}

impl From<themis_vm::Module> for LoadInput {
    fn from(module: themis_vm::Module) -> LoadInput {
        LoadInput::Module(module)
    }
}

impl From<themis_bytecode::Container> for LoadInput {
    fn from(container: themis_bytecode::Container) -> LoadInput {
        LoadInput::Container(container)
    }
}

impl From<&[u8]> for LoadInput {
    fn from(bytes: &[u8]) -> LoadInput {
        LoadInput::Bytes(bytes.to_vec())
    }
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
enum ModuleBody {
    Tir(Arc<themis_vm::Module>),
    Container(Arc<themis_bytecode::Container>),
}

#[derive(Debug)]
struct GenerationData {
    generation: GenerationId,
    body: ModuleBody,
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
        invoke_body(&self.generation_data.body, &self.function_id, args)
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
    InvalidContainer,
    GenerationMismatch,
}

impl RuntimeErrorCode {
    pub const ALL: [RuntimeErrorCode; 12] = [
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
        RuntimeErrorCode::InvalidContainer,
        RuntimeErrorCode::GenerationMismatch,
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
            RuntimeErrorCode::InvalidContainer => "RT-11",
            RuntimeErrorCode::GenerationMismatch => "RT-12",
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

fn map_exec_error(error: ExecError) -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::VmError,
        format!("{}: {}", error.code(), error),
    )
}

fn invoke_body(
    body: &ModuleBody,
    function_id: &str,
    args: &[Value],
) -> Result<Value, RuntimeError> {
    match body {
        ModuleBody::Tir(module) => {
            themis_vm::eval(module.as_ref(), function_id, args).map_err(map_vm_error)
        }
        ModuleBody::Container(container) => {
            // shortcut: validated container bodies are not compiled or cached;
            // execute_container re-validates and re-parses per call.
            themis_vm::execute_container(container.as_ref(), function_id, args)
                .map_err(map_exec_error)
        }
    }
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

    /// Load a module generation from a TIR module, a decoded container, or
    /// container bytes.
    ///
    /// TIR loads keep the monotonic counter allocation. Container inputs are
    /// decoded (for bytes) and always validated first; validation failure is
    /// fail-closed `RT-11` with no state mutation. Container generation ids
    /// come from the header and must be canonical `gen-<decimal>` (see
    /// `parse_container_generation`).
    ///
    /// Fails closed with `RT-03` without changing state when an unreclaimed old
    /// generation is still reachable. An unreachable old generation is
    /// reclaimed automatically before the new generation is installed.
    pub fn load<L: Into<LoadInput>>(
        &mut self,
        input: L,
        exports: &[ExportSpec],
    ) -> Result<GenerationId, RuntimeError> {
        match input.into() {
            LoadInput::Module(module) => self.load_tir(module, exports),
            LoadInput::Container(container) => self.load_container(container, exports),
            LoadInput::Bytes(bytes) => {
                let container = themis_bytecode::decode(&bytes).map_err(|error| {
                    RuntimeError::new(
                        RuntimeErrorCode::InvalidContainer,
                        format!("container decode rejected with {}", error),
                    )
                })?;
                self.load_container(container, exports)
            }
        }
    }

    fn load_tir(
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
        let export_table = build_export_table(resolved, generation);
        let generation_data = Arc::new(GenerationData {
            generation,
            body: ModuleBody::Tir(Arc::new(module)),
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

    fn load_container(
        &mut self,
        container: themis_bytecode::Container,
        exports: &[ExportSpec],
    ) -> Result<GenerationId, RuntimeError> {
        let validated = themis_bytecode::validate(&container).map_err(|error| {
            RuntimeError::new(
                RuntimeErrorCode::InvalidContainer,
                format!("container validation rejected with {}", error),
            )
        })?;
        let incoming = parse_container_generation(&container.header.generation_id)?;
        let module_id = ModuleId::new(validated.module_id())?;
        let resolved = resolve_container_exports(&validated, exports)?;

        let next_generation = if let Some(state) = self.modules.get(&module_id) {
            if let Some(old) = &state.old {
                if self.is_reachable(&module_id, old.generation) {
                    return Err(RuntimeError::new(
                        RuntimeErrorCode::LoadRejectedOldReachable,
                        format!("old generation {} is still reachable", old.generation),
                    ));
                }
            }
            state.next_generation
        } else {
            1
        };
        if incoming < next_generation {
            return Err(RuntimeError::new(
                RuntimeErrorCode::GenerationMismatch,
                format!(
                    "container generation {} conflicts with next generation {} for module `{}`",
                    container.header.generation_id,
                    next_generation,
                    module_id.as_str()
                ),
            ));
        }
        let next_counter = incoming.checked_add(1).ok_or_else(|| {
            RuntimeError::new(
                RuntimeErrorCode::InvalidExportTable,
                "generation id space exhausted",
            )
        })?;

        let generation = GenerationId(incoming);
        let export_table = build_export_table(resolved, generation);
        let generation_data = Arc::new(GenerationData {
            generation,
            body: ModuleBody::Container(Arc::new(container)),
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
        let generation = self.current_generation_id(module)?;
        self.call_generation(module, generation, export, args)
    }

    /// Dispatch an export pinned to a specific active generation.
    pub fn call_generation(
        &mut self,
        module: &ModuleId,
        generation: GenerationId,
        export: &str,
        args: &[Value],
    ) -> Result<Value, RuntimeError> {
        let generation_data = self.locate_generation(module, generation)?;
        let function_id = lookup_export(&generation_data, module, export)?;
        invoke_body(&generation_data.body, &function_id, args)
    }

    /// Enter a frame pinned to the current generation, acquiring a Frame handle.
    pub fn enter(&mut self, module: &ModuleId, export: &str) -> Result<Frame, RuntimeError> {
        let generation = self.current_generation_id(module)?;
        self.enter_generation(module, generation, export)
    }

    /// Enter a frame pinned to a specific active generation.
    pub fn enter_generation(
        &mut self,
        module: &ModuleId,
        generation: GenerationId,
        export: &str,
    ) -> Result<Frame, RuntimeError> {
        let generation_data = self.locate_generation(module, generation)?;
        let function_id = lookup_export(&generation_data, module, export)?;
        let handle_id = self.allocate_handle(
            module.clone(),
            generation_data.generation,
            HandleKind::Frame,
        )?;
        Ok(Frame {
            generation_data,
            handle_id,
            function_id,
        })
    }

    fn current_generation_id(&self, module: &ModuleId) -> Result<GenerationId, RuntimeError> {
        let state = self.modules.get(module).ok_or_else(|| {
            RuntimeError::new(
                RuntimeErrorCode::UnknownModule,
                format!("unknown module `{}`", module.as_str()),
            )
        })?;
        let current = state.current.as_ref().ok_or_else(|| {
            RuntimeError::new(
                RuntimeErrorCode::UnknownGeneration,
                format!("module `{}` has no current generation", module.as_str()),
            )
        })?;
        Ok(current.generation)
    }

    fn locate_generation(
        &self,
        module: &ModuleId,
        generation: GenerationId,
    ) -> Result<Arc<GenerationData>, RuntimeError> {
        let state = self.modules.get(module).ok_or_else(|| {
            RuntimeError::new(
                RuntimeErrorCode::UnknownModule,
                format!("unknown module `{}`", module.as_str()),
            )
        })?;
        if state.current.is_none() {
            return Err(RuntimeError::new(
                RuntimeErrorCode::UnknownGeneration,
                format!("module `{}` has no current generation", module.as_str()),
            ));
        }
        if let Some(current) = &state.current {
            if current.generation == generation {
                return Ok(Arc::clone(current));
            }
        }
        if let Some(old) = &state.old {
            if old.generation == generation {
                return Ok(Arc::clone(old));
            }
        }
        Err(RuntimeError::new(
            RuntimeErrorCode::GenerationMismatch,
            format!(
                "generation {} is stale or reclaimed for module `{}`",
                generation,
                module.as_str()
            ),
        ))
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

fn lookup_export(
    generation_data: &GenerationData,
    module: &ModuleId,
    export: &str,
) -> Result<String, RuntimeError> {
    let entry = generation_data.export_table.get(export).ok_or_else(|| {
        RuntimeError::new(
            RuntimeErrorCode::UnknownExport,
            format!(
                "unknown export `{}` in module `{}`",
                export,
                module.as_str()
            ),
        )
    })?;
    Ok(entry.function.clone())
}

fn build_export_table(resolved: Vec<ResolvedExport>, generation: GenerationId) -> ExportTable {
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
    export_table
}

fn map_type_token(token: TypeToken) -> ValueType {
    match token {
        TypeToken::I64 => ValueType::I64,
        TypeToken::Bool => ValueType::Bool,
        TypeToken::Unit => ValueType::Unit,
        TypeToken::Text => ValueType::Text,
        TypeToken::Bytes => ValueType::Bytes,
        TypeToken::Fn => ValueType::Fn,
    }
}

fn resolve_container_exports(
    validated: &ValidatedModule,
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
        let function = validated
            .functions()
            .iter()
            .find(|function| function.function_id == spec.function)
            .ok_or_else(|| {
                RuntimeError::new(
                    RuntimeErrorCode::InvalidExportTable,
                    format!(
                        "export `{}` targets unknown function `{}`",
                        spec.name, spec.function
                    ),
                )
            })?;
        let ty = ExportType {
            params: function
                .params
                .iter()
                .map(|(_, token)| map_type_token(*token))
                .collect(),
            result: map_type_token(function.result),
        };
        resolved.push((spec.name.clone(), function.function_id.clone(), ty));
    }
    Ok(resolved)
}

/// Decision: the container header generation id is interpreted only in the
/// canonical runtime form `gen-<decimal>` (exactly `GenerationId`'s Display
/// output, e.g. `gen-0001`). Opaque or legacy forms such as `gen.fixture.0001`
/// are rejected fail-closed as `RT-12` so a container cannot smuggle a
/// mismatched generation identity into dispatch.
fn parse_container_generation(raw: &str) -> Result<u64, RuntimeError> {
    let reject = |reason: &str| {
        RuntimeError::new(
            RuntimeErrorCode::GenerationMismatch,
            format!("invalid container generation id `{}`: {}", raw, reason),
        )
    };
    let digits = raw
        .strip_prefix("gen-")
        .ok_or_else(|| reject("expected gen-<decimal>"))?;
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(reject("expected decimal digits"));
    }
    let value = digits
        .parse::<u64>()
        .map_err(|_| reject("generation number out of range"))?;
    if value == 0 {
        return Err(reject("generation number must be non-zero"));
    }
    if raw != format!("gen-{:04}", value) {
        return Err(reject("not canonical gen-<decimal>"));
    }
    Ok(value)
}
