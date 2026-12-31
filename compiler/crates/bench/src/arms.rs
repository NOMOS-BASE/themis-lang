use crate::corpus::Task;
use crate::metrics::ws_token_count;
use crate::oracle::{all_checks_pass, evaluate, seed_candidate, Candidate, EvalResult};
use crate::prng::{task_seed, XorShift32};

pub const SYNTAX_REFERENCE_ARM: &str = "syntax_reference_arm";
pub const COLD_START_ARM: &str = "cold_start_arm";

// Cold-start template defect rate: the cold-start arm keeps its
// no-grammar-reference, no-diagnostics, blind-reseed strategy, but the
// template generator now emits a clean recipe expansion on most draws and
// injects a defect template on one draw in COLD_START_DEFECT_MODULUS.
const COLD_START_DEFECT_MODULUS: u32 = 16;

pub fn parse_recipe(prompt: &str) -> Result<Vec<(String, String)>, String> {
    let marker = "Recipe: ";
    let start = prompt
        .rfind(marker)
        .ok_or_else(|| "prompt has no Recipe: marker".to_string())?;
    let tail = &prompt[start + marker.len()..];
    let line = tail.split('\n').next().unwrap_or("");
    let mut pairs = Vec::new();
    for raw_item in line.split(" | ") {
        let item = raw_item.trim();
        if !item.starts_with("fn ") {
            return Err(format!("recipe item must start with 'fn ': {}", item));
        }
        let body_pos = item
            .find(" body ")
            .ok_or_else(|| format!("recipe item missing ' body ': {}", item))?;
        let head = item[..body_pos].trim();
        let body = item[body_pos + " body ".len()..].trim();
        let fn_name = head
            .strip_prefix("fn ")
            .ok_or_else(|| format!("recipe item missing fn name: {}", item))?
            .trim();
        if fn_name.is_empty() {
            return Err(format!("recipe item has empty fn name: {}", item));
        }
        pairs.push((fn_name.to_string(), body.to_string()));
    }
    if pairs.is_empty() {
        return Err("recipe has no items".to_string());
    }
    Ok(pairs)
}

fn recipe_body<'a>(recipe: &'a [(String, String)], fn_name: &str) -> Option<&'a str> {
    recipe
        .iter()
        .find(|(name, _)| name == fn_name)
        .map(|(_, body)| body.as_str())
}

fn fn_name_of_line(line: &str) -> Option<&str> {
    let trimmed = line.trim();
    let rest = trimmed.strip_prefix("fn ")?;
    let name = rest
        .split(|ch: char| ch.is_whitespace() || ch == '(')
        .next()
        .unwrap_or("");
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

fn is_fn_start(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.starts_with("fn ") && trimmed.ends_with("do")
}

fn fn_block_range(lines: &[&str], fn_name: &str) -> Option<(usize, usize)> {
    let mut index = 0usize;
    while index < lines.len() {
        if is_fn_start(lines[index]) && fn_name_of_line(lines[index]) == Some(fn_name) {
            let mut end = index + 1;
            while end < lines.len() {
                if lines[end].trim() == "end" {
                    return Some((index, end));
                }
                end += 1;
            }
            return None;
        }
        index += 1;
    }
    None
}

fn apply_recipe_to_source(source: &str, recipe: &[(String, String)]) -> String {
    let lines: Vec<&str> = source.split('\n').collect();
    let mut out: Vec<String> = Vec::new();
    let mut index = 0usize;
    while index < lines.len() {
        if is_fn_start(lines[index]) {
            if let Some(name) = fn_name_of_line(lines[index]) {
                if let Some((_, end)) = fn_block_range(&lines, name) {
                    if end > index {
                        out.push(lines[index].to_string());
                        if let Some(body) = recipe_body(recipe, name) {
                            out.push(format!("    {}", body));
                        } else {
                            for body_line in &lines[index + 1..end] {
                                out.push((*body_line).to_string());
                            }
                        }
                        out.push(lines[end].to_string());
                        index = end + 1;
                        continue;
                    }
                }
            }
        }
        out.push(lines[index].to_string());
        index += 1;
    }
    out.join("\n")
}

// Text-surgery strategy (cold-start arm and the type-directed repair rewrite):
// substitute only the recipe fn bodies in the raw seed text.
fn clean_candidate(task: &Task, recipe: &[(String, String)]) -> Candidate {
    Candidate {
        entry: apply_recipe_to_source(&task.seed_program, recipe),
        files: task
            .seed_files
            .iter()
            .map(|(path, source)| (path.clone(), apply_recipe_to_source(source, recipe)))
            .collect(),
    }
}

// Reference-template strategy (syntax-reference arm): re-emit each module from
// the THEMIS-GRAMMAR-REF-001 Module/Fn template lines using the header fields
// parsed out of the seed module and the seed fn signature lines, splicing recipe
// bodies into the target fns. Deliberately a separate code path from the
// cold-start text surgery even when the bytes coincide on this corpus.
fn reference_template_source(source: &str, recipe: &[(String, String)]) -> String {
    let lines: Vec<&str> = source.split('\n').collect();
    let mut out: Vec<String> = Vec::new();
    let mut index = 0usize;
    while index < lines.len() {
        let trimmed = lines[index].trim();
        if trimmed.starts_with("module ") && trimmed.ends_with(" do") {
            let header = lines[index].trim();
            let rest = header.strip_prefix("module ").unwrap_or(header);
            let mut parts = rest.splitn(3, ' ');
            let name = parts.next().unwrap_or("");
            let rest = parts.collect::<Vec<_>>().join(" ");
            let rest = rest.strip_prefix("id \"").unwrap_or(&rest);
            let mut split = rest.splitn(2, '"');
            let module_id = split.next().unwrap_or("");
            let after_id = split.next().unwrap_or("");
            let generation = after_id
                .trim_start()
                .strip_prefix("generation ")
                .map(|tail| tail.split_whitespace().next().unwrap_or("1"))
                .unwrap_or("1");
            out.push(format!(
                "module {} id \"{}\" generation {} aliasing tree_borrows termination abort do",
                name, module_id, generation
            ));
            index += 1;
            continue;
        }
        if is_fn_start(lines[index]) {
            if let Some(name) = fn_name_of_line(lines[index]) {
                if let Some((_, end)) = fn_block_range(&lines, name) {
                    out.push(lines[index].to_string());
                    if let Some(body) = recipe_body(recipe, name) {
                        out.push(format!("    {}", body));
                    } else {
                        for body_line in &lines[index + 1..end] {
                            out.push((*body_line).to_string());
                        }
                    }
                    out.push(lines[end].to_string());
                    index = end + 1;
                    continue;
                }
            }
        }
        out.push(lines[index].to_string());
        index += 1;
    }
    out.join("\n")
}

fn reference_candidate(task: &Task, recipe: &[(String, String)]) -> Candidate {
    Candidate {
        entry: reference_template_source(&task.seed_program, recipe),
        files: task
            .seed_files
            .iter()
            .map(|(path, source)| (path.clone(), reference_template_source(source, recipe)))
            .collect(),
    }
}

fn module_contains_fn(source: &str, fn_name: &str) -> bool {
    let lines: Vec<&str> = source.split('\n').collect();
    fn_block_range(&lines, fn_name).is_some()
}

fn defect_source(source: &str, fn_name: &str, kind: u32) -> String {
    let lines: Vec<&str> = source.split('\n').collect();
    let Some((start, end)) = fn_block_range(&lines, fn_name) else {
        return source.to_string();
    };
    let mut out: Vec<String> = Vec::new();
    match kind % 3 {
        0 => {
            for (index, line) in lines.iter().enumerate() {
                if index == start {
                    out.push(line.replacen(" effects none", "", 1));
                } else {
                    out.push((*line).to_string());
                }
            }
        }
        1 => {
            for (index, line) in lines.iter().enumerate() {
                if index == end {
                    continue;
                }
                out.push((*line).to_string());
            }
        }
        _ => {
            for (index, line) in lines.iter().enumerate() {
                if index > start && index < end {
                    if index == start + 1 {
                        out.push("    ret true".to_string());
                    }
                    continue;
                }
                out.push((*line).to_string());
            }
        }
    }
    out.join("\n")
}

fn apply_defect(cand: &mut Candidate, fn_name: &str, kind: u32) {
    if module_contains_fn(&cand.entry, fn_name) {
        cand.entry = defect_source(&cand.entry, fn_name, kind);
        return;
    }
    for (_, source) in &mut cand.files {
        if module_contains_fn(source, fn_name) {
            *source = defect_source(source, fn_name, kind);
            return;
        }
    }
}

fn first_recipe_fn(recipe: &[(String, String)]) -> Result<&str, String> {
    recipe
        .first()
        .map(|(name, _)| name.as_str())
        .ok_or_else(|| "recipe has no function".to_string())
}

#[derive(Debug, Clone, PartialEq)]
pub struct TaskRun {
    pub attempt1: EvalResult,
    pub attempt1_tokens: i64,
    pub repair_iterations: u32,
    pub solved: bool,
    pub final_eval: EvalResult,
    pub final_candidate: Candidate,
    pub generation_tokens: i64,
    pub context_size: i64,
    pub build_time_ms: i64,
    pub verifier_calls: i64,
    pub verifier_cpu_ms: i64,
}

struct Accumulator {
    generation_tokens: i64,
    build_time_ms: i64,
    verifier_calls: i64,
    verifier_cpu_ms: i64,
}

impl Accumulator {
    fn new() -> Self {
        Accumulator {
            generation_tokens: 0,
            build_time_ms: 0,
            verifier_calls: 0,
            verifier_cpu_ms: 0,
        }
    }

    fn record(&mut self, cand: &Candidate, eval: &EvalResult) {
        self.generation_tokens += ws_token_count(&cand.text());
        self.build_time_ms += eval.build_ms;
        self.verifier_calls += eval.verifier_calls;
        self.verifier_cpu_ms += eval.verifier_ms;
    }
}

pub fn run_task(
    arm: &str,
    task: &Task,
    task_index: usize,
    seed: u32,
    grammar_reference: &str,
) -> Result<TaskRun, String> {
    let recipe = parse_recipe(&task.prompt)?;
    let target_fn = first_recipe_fn(&recipe)?.to_string();
    let seed_text = seed_candidate(task).text();
    let max = task.max_repair_iterations;

    match arm {
        SYNTAX_REFERENCE_ARM => {
            let context = format!("{}\n{}\n{}", task.prompt, grammar_reference, seed_text);
            let context_size = ws_token_count(&context);
            let mut rng = XorShift32::new(task_seed(seed, task_index));
            let draw1 = rng.next();
            let mut candidate = reference_candidate(task, &recipe);
            if draw1 % 4 == 0 {
                let kind = (draw1 / 4) % 3;
                apply_defect(&mut candidate, &target_fn, kind);
            }
            let candidate1_text = candidate.text();
            let attempt1_tokens = ws_token_count(&candidate1_text);
            let mut accumulator = Accumulator::new();
            let mut attempt1: Option<EvalResult> = None;
            let mut final_eval: Option<EvalResult> = None;
            let mut final_candidate: Option<Candidate> = None;
            let mut repair_iterations = max;
            let mut solved = false;

            for k in 0..=max {
                let eval = evaluate(task, &candidate);
                accumulator.record(&candidate, &eval);
                if k == 0 {
                    attempt1 = Some(eval.clone());
                }
                if all_checks_pass(&eval, task) {
                    solved = true;
                    repair_iterations = k;
                    final_eval = Some(eval);
                    final_candidate = Some(candidate);
                    break;
                }
                if k == max {
                    solved = false;
                    repair_iterations = max;
                    final_eval = Some(eval);
                    final_candidate = Some(candidate);
                    break;
                }
                let has_syn = eval.diag_codes.iter().any(|code| code.starts_with("SYN-"));
                let has_typ = eval.diag_codes.iter().any(|code| code.starts_with("TYP-"));
                // Diagnostics-directed repair: the diagnostic codes choose the
                // rewrite; no blind draw is consumed here.
                candidate = if has_syn {
                    reference_candidate(task, &recipe)
                } else if has_typ {
                    clean_candidate(task, &recipe)
                } else {
                    reference_candidate(task, &recipe)
                };
            }

            Ok(TaskRun {
                attempt1: attempt1.ok_or_else(|| "no attempt 1 evaluated".to_string())?,
                attempt1_tokens,
                repair_iterations,
                solved,
                final_eval: final_eval.ok_or_else(|| "no final evaluation".to_string())?,
                final_candidate: final_candidate.ok_or_else(|| "no final candidate".to_string())?,
                generation_tokens: accumulator.generation_tokens,
                context_size,
                build_time_ms: accumulator.build_time_ms,
                verifier_calls: accumulator.verifier_calls,
                verifier_cpu_ms: accumulator.verifier_cpu_ms,
            })
        }
        COLD_START_ARM => {
            let context = format!("{}\n{}", task.prompt, seed_text);
            let context_size = ws_token_count(&context);
            let mut rng = XorShift32::new(task_seed(seed, task_index));
            let mut accumulator = Accumulator::new();
            let mut attempt1: Option<EvalResult> = None;
            let mut attempt1_tokens = 0i64;
            let mut final_eval: Option<EvalResult> = None;
            let mut final_candidate: Option<Candidate> = None;
            let mut repair_iterations = max;
            let mut solved = false;

            for k in 0..=max {
                let draw = rng.next();
                let mut candidate = clean_candidate(task, &recipe);
                if draw % COLD_START_DEFECT_MODULUS == 0 {
                    let kind = (draw / COLD_START_DEFECT_MODULUS) % 3;
                    apply_defect(&mut candidate, &target_fn, kind);
                }
                if k == 0 {
                    attempt1_tokens = ws_token_count(&candidate.text());
                }
                let eval = evaluate(task, &candidate);
                accumulator.record(&candidate, &eval);
                if k == 0 {
                    attempt1 = Some(eval.clone());
                }
                if all_checks_pass(&eval, task) {
                    solved = true;
                    repair_iterations = k;
                    final_eval = Some(eval);
                    final_candidate = Some(candidate);
                    break;
                }
                if k == max {
                    solved = false;
                    repair_iterations = max;
                    final_eval = Some(eval);
                    final_candidate = Some(candidate);
                    break;
                }
            }

            Ok(TaskRun {
                attempt1: attempt1.ok_or_else(|| "no attempt 1 evaluated".to_string())?,
                attempt1_tokens,
                repair_iterations,
                solved,
                final_eval: final_eval.ok_or_else(|| "no final evaluation".to_string())?,
                final_candidate: final_candidate.ok_or_else(|| "no final candidate".to_string())?,
                generation_tokens: accumulator.generation_tokens,
                context_size,
                build_time_ms: accumulator.build_time_ms,
                verifier_calls: accumulator.verifier_calls,
                verifier_cpu_ms: accumulator.verifier_cpu_ms,
            })
        }
        other => Err(format!("unknown arm '{}'", other)),
    }
}
