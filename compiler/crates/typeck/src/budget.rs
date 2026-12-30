// SPDX-License-Identifier: Apache-2.0

//! Compile-time budget declarations, build-profile parsing and const values.

use themis_parser::{stringify_json, Diagnostic, Json, Span};

use crate::diag::*;

const DEFAULT_RECURSION_DEPTH: u64 = 128;
const DEFAULT_TYPE_LENGTH: u64 = 1_048_576;
const DEFAULT_CONST_EVAL_FUEL: u64 = 1_000_000;

const DEFAULT_INSTANTIATION_DEPTH: u64 = 128;
const DEFAULT_SPECIALIZATIONS_PER_ITEM: u64 = 1024;
const DEFAULT_CODE_SIZE_BYTES: u64 = 67_108_864;
const DEFAULT_BUILD_TIME_SECONDS: u64 = 300;

pub(crate) const COMPILE_TIME_KEYS: &str =
    "valid keys: recursion_depth, type_length, const_eval_fuel";
pub(crate) const MONO_KEYS: &str =
    "valid keys: instantiation_depth, specializations_per_item, code_size_bytes, build_time_seconds";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimitSource {
    Default,
    BuildProfile,
}

impl LimitSource {
    pub fn as_str(&self) -> &'static str {
        match self {
            LimitSource::Default => "default",
            LimitSource::BuildProfile => "build_profile",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limit {
    pub value: u64,
    pub source: LimitSource,
}

impl Limit {
    fn default(value: u64) -> Limit {
        Limit {
            value,
            source: LimitSource::Default,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompileTimeBudgets {
    pub recursion_depth: Limit,
    pub type_length: Limit,
    pub const_eval_fuel: Limit,
}

impl Default for CompileTimeBudgets {
    fn default() -> CompileTimeBudgets {
        CompileTimeBudgets {
            recursion_depth: Limit::default(DEFAULT_RECURSION_DEPTH),
            type_length: Limit::default(DEFAULT_TYPE_LENGTH),
            const_eval_fuel: Limit::default(DEFAULT_CONST_EVAL_FUEL),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonomorphizationCaps {
    pub instantiation_depth: Limit,
    pub specializations_per_item: Limit,
    pub code_size_bytes: Limit,
    pub build_time_seconds: Limit,
}

impl Default for MonomorphizationCaps {
    fn default() -> MonomorphizationCaps {
        MonomorphizationCaps {
            instantiation_depth: Limit::default(DEFAULT_INSTANTIATION_DEPTH),
            specializations_per_item: Limit::default(DEFAULT_SPECIALIZATIONS_PER_ITEM),
            code_size_bytes: Limit::default(DEFAULT_CODE_SIZE_BYTES),
            build_time_seconds: Limit::default(DEFAULT_BUILD_TIME_SECONDS),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuildProfile {
    pub budgets: CompileTimeBudgets,
    pub caps: MonomorphizationCaps,
}

impl Default for BuildProfile {
    fn default() -> BuildProfile {
        BuildProfile {
            budgets: CompileTimeBudgets::default(),
            caps: MonomorphizationCaps::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConstValue {
    Int(i64),
    Bool(bool),
    Text(String),
    Unit,
}

pub(crate) fn synthetic_span(file: &str) -> Span {
    Span {
        file: file.to_string(),
        start_byte: 0,
        end_byte: 0,
        start_line: 1,
        start_col: 1,
        end_line: 1,
        end_col: 1,
    }
}

fn override_diagnostic(
    file: &str,
    category: &str,
    code: &str,
    actual: String,
    constraint: &str,
) -> Diagnostic {
    crate::diag::make_in(
        code,
        category,
        &synthetic_span(file),
        vec!["declared finite integer budget override >= 1".to_string()],
        actual,
        vec![constraint.to_string()],
        Vec::new(),
    )
}

fn valid_override(value: &Json) -> Option<u64> {
    match value {
        Json::Num(raw) if !raw.is_empty() && raw.chars().all(|c| c.is_ascii_digit()) => {
            raw.parse::<u64>().ok().filter(|n| *n >= 1)
        }
        _ => None,
    }
}

fn apply_limit(
    target: &mut Limit,
    source: &LimitSource,
    file: &str,
    category: &str,
    code: &str,
    key: &str,
    value: &Json,
    constraint: &str,
    diags: &mut Vec<Diagnostic>,
) {
    match valid_override(value) {
        Some(n) => {
            target.value = n;
            target.source = *source;
        }
        None => {
            let actual = format!("{}={}", key, stringify_json(value));
            diags.push(override_diagnostic(
                file, category, code, actual, constraint,
            ));
        }
    }
}

fn parse_compile_time_section(
    file: &str,
    value: &Json,
    budgets: &mut CompileTimeBudgets,
    diags: &mut Vec<Diagnostic>,
) {
    let Some(entries) = value.as_obj() else {
        let actual = format!("compile_time_budgets={}", stringify_json(value));
        diags.push(override_diagnostic(
            file,
            "budget",
            C_BUDGET_OVERRIDE_UNBOUNDED,
            actual,
            COMPILE_TIME_KEYS,
        ));
        return;
    };
    let source = LimitSource::BuildProfile;
    for (key, item) in entries.iter() {
        match key.as_str() {
            "recursion_depth" => apply_limit(
                &mut budgets.recursion_depth,
                &source,
                file,
                "budget",
                C_BUDGET_OVERRIDE_UNBOUNDED,
                "recursion_depth",
                item,
                COMPILE_TIME_KEYS,
                diags,
            ),
            "type_length" => apply_limit(
                &mut budgets.type_length,
                &source,
                file,
                "budget",
                C_BUDGET_OVERRIDE_UNBOUNDED,
                "type_length",
                item,
                COMPILE_TIME_KEYS,
                diags,
            ),
            "const_eval_fuel" => apply_limit(
                &mut budgets.const_eval_fuel,
                &source,
                file,
                "budget",
                C_BUDGET_OVERRIDE_UNBOUNDED,
                "const_eval_fuel",
                item,
                COMPILE_TIME_KEYS,
                diags,
            ),
            unknown => {
                let actual = format!("{}={}", unknown, stringify_json(item));
                diags.push(override_diagnostic(
                    file,
                    "budget",
                    C_BUDGET_OVERRIDE_UNBOUNDED,
                    actual,
                    COMPILE_TIME_KEYS,
                ));
            }
        }
    }
}

fn parse_mono_section(
    file: &str,
    value: &Json,
    caps: &mut MonomorphizationCaps,
    diags: &mut Vec<Diagnostic>,
) {
    let Some(entries) = value.as_obj() else {
        let actual = format!("monomorphization_caps={}", stringify_json(value));
        diags.push(override_diagnostic(
            file,
            "monomorphization",
            C_MONO_OVERRIDE_UNBOUNDED,
            actual,
            MONO_KEYS,
        ));
        return;
    };
    let source = LimitSource::BuildProfile;
    for (key, item) in entries.iter() {
        match key.as_str() {
            "instantiation_depth" => apply_limit(
                &mut caps.instantiation_depth,
                &source,
                file,
                "monomorphization",
                C_MONO_OVERRIDE_UNBOUNDED,
                "instantiation_depth",
                item,
                MONO_KEYS,
                diags,
            ),
            "specializations_per_item" => apply_limit(
                &mut caps.specializations_per_item,
                &source,
                file,
                "monomorphization",
                C_MONO_OVERRIDE_UNBOUNDED,
                "specializations_per_item",
                item,
                MONO_KEYS,
                diags,
            ),
            "code_size_bytes" => apply_limit(
                &mut caps.code_size_bytes,
                &source,
                file,
                "monomorphization",
                C_MONO_OVERRIDE_UNBOUNDED,
                "code_size_bytes",
                item,
                MONO_KEYS,
                diags,
            ),
            "build_time_seconds" => apply_limit(
                &mut caps.build_time_seconds,
                &source,
                file,
                "monomorphization",
                C_MONO_OVERRIDE_UNBOUNDED,
                "build_time_seconds",
                item,
                MONO_KEYS,
                diags,
            ),
            unknown => {
                let actual = format!("{}={}", unknown, stringify_json(item));
                diags.push(override_diagnostic(
                    file,
                    "monomorphization",
                    C_MONO_OVERRIDE_UNBOUNDED,
                    actual,
                    MONO_KEYS,
                ));
            }
        }
    }
}

pub fn parse_build_profile(file: &str, text: &str) -> Result<BuildProfile, Vec<Diagnostic>> {
    let mut profile = BuildProfile::default();
    let parsed = match themis_parser::parse_json(text) {
        Ok(value) => value,
        Err(error) => {
            return Err(vec![override_diagnostic(
                file,
                "budget",
                C_BUDGET_OVERRIDE_UNBOUNDED,
                error,
                COMPILE_TIME_KEYS,
            )]);
        }
    };
    let Some(entries) = parsed.as_obj() else {
        return Err(vec![override_diagnostic(
            file,
            "budget",
            C_BUDGET_OVERRIDE_UNBOUNDED,
            stringify_json(&parsed),
            COMPILE_TIME_KEYS,
        )]);
    };
    let mut diags = Vec::new();
    for (key, value) in entries.iter() {
        match key.as_str() {
            "compile_time_budgets" => {
                parse_compile_time_section(file, value, &mut profile.budgets, &mut diags)
            }
            "monomorphization_caps" => {
                parse_mono_section(file, value, &mut profile.caps, &mut diags)
            }
            unknown => {
                let actual = format!("{}={}", unknown, stringify_json(value));
                diags.push(override_diagnostic(
                    file,
                    "budget",
                    C_BUDGET_OVERRIDE_UNBOUNDED,
                    actual,
                    COMPILE_TIME_KEYS,
                ));
            }
        }
    }
    if diags.is_empty() {
        Ok(profile)
    } else {
        Err(diags)
    }
}
