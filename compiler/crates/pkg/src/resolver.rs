use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use themis_tir::Value;

use crate::digest::{package_content_hash, Digest};
use crate::error::{
    ambiguous_source, hash_mismatch, mutable_dep, mvs_conflict, schema, yanked_exact, Result,
};
use crate::json_util::canonical;
use crate::lock::{build_lock_value, BuildProfile, LockRecord, Pin, YankStatus};
use crate::manifest::{Manifest, Source, SourceKind};
use crate::semver::{Requirement, Version};
use crate::store;
use crate::yank::YankIndex;

#[derive(Debug, Clone)]
pub struct Candidate {
    pub manifest: Manifest,
    pub source: Source,
}

#[derive(Debug, Clone)]
pub struct ResolveOptions {
    pub profile: BuildProfile,
    pub existing: Option<LockRecord>,
}

#[derive(Debug, Clone)]
pub struct ResolveOutcome {
    pub lock: Vec<u8>,
    pub lock_record: LockRecord,
    pub pins: Vec<Pin>,
    pub warnings: Vec<String>,
    pub requirement_graph: Vec<Value>,
}

pub trait CandidateProvider {
    fn candidates(&mut self, source: &Source) -> Result<Vec<Manifest>>;
}

pub struct DirProvider<'a> {
    pub root_dir: &'a Path,
    pub store_dir: Option<&'a Path>,
}

impl<'a> CandidateProvider for DirProvider<'a> {
    fn candidates(&mut self, source: &Source) -> Result<Vec<Manifest>> {
        match source.kind {
            SourceKind::LocalPath => {
                let package_dir = self.root_dir.join(&source.locator);
                let manifest = Manifest::from_file(&package_dir.join("themis.manifest.json"))?;
                let recomputed = package_content_hash(&package_dir)?;
                let recorded = manifest.content_hash()?;
                if recomputed != recorded {
                    return Err(hash_mismatch(format!(
                        "local_path package {} content_hash {} != recomputed {}",
                        source.locator,
                        recorded.locator(),
                        recomputed.locator()
                    )));
                }
                Ok(vec![manifest])
            }
            SourceKind::Store => {
                let store_dir = self.store_dir.ok_or_else(|| {
                    schema("store directory is required to resolve a store source")
                })?;
                Ok(vec![store::load_entry_manifest(
                    store_dir,
                    &source.locator,
                )?])
            }
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct MemoryProvider {
    pub map: BTreeMap<String, Vec<Manifest>>,
}

impl CandidateProvider for MemoryProvider {
    fn candidates(&mut self, source: &Source) -> Result<Vec<Manifest>> {
        Ok(self.map.get(&source.key()).cloned().unwrap_or_default())
    }
}

fn load_source_candidates(
    source: &Source,
    provider: &mut dyn CandidateProvider,
    cache: &mut BTreeMap<String, Vec<Candidate>>,
    availability: &mut BTreeMap<(String, Version), (Candidate, Source)>,
) -> Result<()> {
    let cache_key = source.canonical_text();
    if !cache.contains_key(&cache_key) {
        let manifests = provider.candidates(source)?;
        let mut list = Vec::with_capacity(manifests.len());
        for manifest in manifests {
            manifest.version()?;
            manifest.content_hash()?;
            list.push(Candidate {
                manifest,
                source: source.clone(),
            });
        }
        cache.insert(cache_key.clone(), list);
    }
    let candidates = match cache.get(&cache_key) {
        Some(list) => list.clone(),
        None => Vec::new(),
    };
    for mut candidate in candidates {
        let name = candidate.manifest.name().to_string();
        let version = candidate.manifest.version()?;
        let content_hash = candidate.manifest.content_hash()?;
        let key = (name.clone(), version);
        if let Some((existing, existing_source)) = availability.get_mut(&key) {
            let existing_hash = existing.manifest.content_hash()?;
            if existing_hash != content_hash {
                return Err(ambiguous_source(format!(
                    "package {} {} is offered with different content_hash values",
                    name,
                    version.to_text()
                )));
            }
            let new_text = source.canonical_text();
            let old_text = existing_source.canonical_text();
            if new_text.as_bytes() < old_text.as_bytes() {
                candidate.source = source.clone();
                *existing = candidate;
                *existing_source = source.clone();
            }
        } else {
            candidate.source = source.clone();
            availability.insert(key, (candidate, source.clone()));
        }
    }
    Ok(())
}

fn candidate_signature(candidate: &Candidate) -> Result<(Version, Digest, String)> {
    Ok((
        candidate.manifest.version()?,
        candidate.manifest.content_hash()?,
        candidate.source.canonical_text(),
    ))
}

fn selected_equal(
    left: &BTreeMap<String, Candidate>,
    right: &BTreeMap<String, Candidate>,
) -> Result<bool> {
    if left.len() != right.len() {
        return Ok(false);
    }
    for (key, lvalue) in left {
        match right.get(key) {
            Some(rvalue) => {
                if candidate_signature(lvalue)? != candidate_signature(rvalue)? {
                    return Ok(false);
                }
            }
            None => return Ok(false),
        }
    }
    Ok(true)
}

fn select_version(
    name: &str,
    reqs: &[(Requirement, Source)],
    availability: &BTreeMap<(String, Version), (Candidate, Source)>,
    yanks: &YankIndex,
    options: &ResolveOptions,
) -> Result<Candidate> {
    if options.profile == BuildProfile::Release {
        for (_, source) in reqs {
            if source.kind == SourceKind::LocalPath {
                return Err(mutable_dep(format!(
                    "release build dependency '{}' uses a local_path source",
                    name
                )));
            }
        }
    }
    let lower_bound = reqs
        .iter()
        .map(|(req, _)| req.lower_bound())
        .max()
        .ok_or_else(|| mvs_conflict(format!("package {} has no requirements", name)))?;
    let mut exacts: BTreeSet<Version> = BTreeSet::new();
    for (req, _) in reqs {
        if let Requirement::Exact(version) = req {
            exacts.insert(*version);
        }
    }
    if exacts.len() >= 2 {
        return Err(mvs_conflict(format!(
            "package {} has conflicting exact requirements",
            name
        )));
    }
    if let Some(exact) = exacts.iter().next().copied() {
        if exact < lower_bound {
            return Err(mvs_conflict(format!(
                "exact version {} of {} is below lower bound {}",
                exact.to_text(),
                name,
                lower_bound.to_text()
            )));
        }
        for (req, _) in reqs {
            if !req.allows(exact) {
                return Err(mvs_conflict(format!(
                    "exact version {} of {} violates requirement '{}'",
                    exact.to_text(),
                    name,
                    req.to_text()
                )));
            }
        }
        let (candidate, _) = availability
            .get(&(name.to_string(), exact))
            .ok_or_else(|| {
                mvs_conflict(format!(
                    "version {} is required but not available in any source for {}",
                    exact.to_text(),
                    name
                ))
            })?;
        if yanks.contains(name, exact) {
            let has_existing = options
                .existing
                .as_ref()
                .map(|lock| {
                    lock.pins()
                        .iter()
                        .any(|pin| pin.name == name && pin.version == exact)
                })
                .unwrap_or(false);
            if !has_existing {
                return Err(yanked_exact(format!(
                    "package {} {} is yanked and not pinned in an existing lock",
                    name,
                    exact.to_text()
                )));
            }
        }
        return Ok(candidate.clone());
    }
    for ((candidate_name, version), (candidate, source)) in availability.iter() {
        if candidate_name != name {
            continue;
        }
        if *version < lower_bound {
            continue;
        }
        if !reqs.iter().all(|(req, _)| req.allows(*version)) {
            continue;
        }
        if yanks.contains(name, *version) {
            continue;
        }
        if options.profile == BuildProfile::Release && source.kind == SourceKind::LocalPath {
            continue;
        }
        return Ok(candidate.clone());
    }
    Err(mvs_conflict(format!(
        "no version of {} satisfies every requirement",
        name
    )))
}

pub fn resolve(
    root: &Manifest,
    provider: &mut dyn CandidateProvider,
    yanks: &YankIndex,
    options: &ResolveOptions,
) -> Result<ResolveOutcome> {
    let mut cache: BTreeMap<String, Vec<Candidate>> = BTreeMap::new();
    let mut availability: BTreeMap<(String, Version), (Candidate, Source)> = BTreeMap::new();
    let mut selected: BTreeMap<String, Candidate> = BTreeMap::new();
    let mut converged = false;

    for _round in 0..64 {
        let mut requirements: BTreeMap<String, Vec<(Requirement, Source)>> = BTreeMap::new();
        let mut visited: BTreeSet<(String, Version)> = BTreeSet::new();
        let mut manifests: Vec<&Manifest> = Vec::new();
        manifests.push(root);
        for candidate in selected.values() {
            manifests.push(&candidate.manifest);
        }
        for manifest in manifests {
            let node_key = (manifest.name().to_string(), manifest.version()?);
            if !visited.insert(node_key) {
                continue;
            }
            for dep in manifest.dependencies()? {
                if options.profile == BuildProfile::Release
                    && dep.source.kind == SourceKind::LocalPath
                {
                    return Err(mutable_dep(format!(
                        "release build dependency '{}' uses a local_path source",
                        dep.name
                    )));
                }
                requirements
                    .entry(dep.name.clone())
                    .or_default()
                    .push((dep.requirement, dep.source.clone()));
                load_source_candidates(&dep.source, provider, &mut cache, &mut availability)?;
            }
        }

        let mut new_selected: BTreeMap<String, Candidate> = BTreeMap::new();
        for (name, reqs) in &requirements {
            let candidate = select_version(name, reqs, &availability, yanks, options)?;
            new_selected.insert(name.clone(), candidate);
        }
        if selected_equal(&selected, &new_selected)? {
            selected = new_selected;
            converged = true;
            break;
        }
        selected = new_selected;
    }
    if !converged {
        return Err(mvs_conflict("resolution did not converge"));
    }

    let mut pins = Vec::with_capacity(selected.len());
    let mut warnings = Vec::new();
    for (name, candidate) in &selected {
        let version = candidate.manifest.version()?;
        let content_hash = candidate.manifest.content_hash()?;
        let existing_yanked = options
            .existing
            .as_ref()
            .and_then(|lock| {
                lock.pins()
                    .iter()
                    .find(|pin| pin.name == *name && pin.version == version)
            })
            .map(|pin| pin.yank_status == YankStatus::Yanked)
            .unwrap_or(false);
        let yank_status = if existing_yanked || yanks.contains(name, version) {
            YankStatus::Yanked
        } else {
            YankStatus::Current
        };
        if yank_status == YankStatus::Yanked {
            warnings.push(format!(
                "{}: pin {} {} is yanked and resolves from the content-addressed store",
                crate::error::PKG_WARN_YANKED_PIN,
                name,
                version.to_text()
            ));
        }
        pins.push(Pin {
            name: name.clone(),
            version,
            content_hash,
            source: candidate.source.clone(),
            yank_status,
        });
    }

    let requirement_graph: Vec<Value> = availability
        .values()
        .map(|(candidate, _)| candidate.manifest.value.clone())
        .collect();
    let lock_value = build_lock_value(root, options.profile, &pins)?;
    let lock = canonical(&lock_value)?;
    let lock_record = LockRecord::parse_value(lock_value)?;
    Ok(ResolveOutcome {
        lock,
        lock_record,
        pins,
        warnings,
        requirement_graph,
    })
}
