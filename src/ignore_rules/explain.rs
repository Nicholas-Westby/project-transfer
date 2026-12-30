//! Explain a single path with the same compiled rules and ancestor walk
//! as a transfer. A preview carries the evidence for both sides. Outside
//! a preview only directories along the requested path can need reading.
use super::{Active, DEFAULT_IGNORES, IgnoreSpec, Matcher, ProjectIgnores, TEMP_SUFFIX};
use crate::manifest::Manifest;
use crate::transfer::{safe_join, validate_rel};
use anyhow::Context;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct Query {
    pub id: uuid::Uuid,
    pub rules: Rules,
    pub root: Option<std::path::PathBuf>,
    pub path: String,
}

pub type Markers = BTreeMap<String, BTreeMap<usize, String>>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Evidence {
    pub(crate) paths: Vec<String>,
    here: Markers,
    there: Markers,
    active: Active,
}

impl Evidence {
    pub fn pair(src: &Manifest, dst: &Manifest, local_src: bool) -> Self {
        let (here, there) = if local_src { (src, dst) } else { (dst, src) };
        Self {
            paths: super::suggest::pair(src, dst),
            here: here.markers.clone(),
            there: plain(&there.markers),
            active: src.conditions.clone().unwrap_or_default(),
        }
    }
}

/// The other computer's file names stand in a sentence of this app's, so
/// they are made plain as its other names are. One that shows nothing
/// goes, and the sentence then says only that a file there matched.
fn plain(markers: &Markers) -> Markers {
    let shown = |names: &BTreeMap<usize, String>| {
        let names = names.iter().map(|(i, name)| (*i, crate::plain::name(name)));
        names.filter(|(_, name)| !name.is_empty()).collect()
    };
    let dirs = markers
        .iter()
        .map(|(dir, names)| (dir.clone(), shown(names)));
    dirs.collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rules {
    pub spec: IgnoreSpec,
    pub project: ProjectIgnores,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub ignored: bool,
    pub reason: String,
    pub detail: String,
}

impl Rules {
    pub fn local(&self, input: &str, root: Option<&Path>) -> anyhow::Result<Answer> {
        self.explain(input, root, None, "the other computer")
    }

    pub fn preview(&self, input: &str, evidence: &Evidence, peer: &str) -> anyhow::Result<Answer> {
        self.explain(input, None, Some(evidence), peer)
    }

    fn explain(
        &self,
        input: &str,
        root: Option<&Path>,
        preview: Option<&Evidence>,
        peer: &str,
    ) -> anyhow::Result<Answer> {
        let m = Matcher::new(&self.spec)?;
        let path = input.trim().replace('\\', "/");
        let path = path.strip_prefix('/').unwrap_or(&path);
        let rel = path.strip_suffix('/').unwrap_or(path);
        validate_rel(rel).map_err(anyhow::Error::msg)?;
        let mut local = Evidence::default();
        let mut kept = None;
        for end in rel.match_indices('/').map(|(i, _)| i).chain([rel.len()]) {
            let at = &rel[..end];
            let parent = at.rsplit_once('/').map_or("", |(dir, _)| dir);
            let dir = end < rel.len()
                || path.ends_with('/')
                || root.is_some_and(|root| {
                    safe_join(root, at)
                        .and_then(|p| p.symlink_metadata())
                        .is_ok_and(|m| m.is_dir())
                });
            let shown = if dir { format!("{at}/") } else { at.to_owned() };
            let skipped = |reason, detail: String| Answer {
                ignored: true,
                reason,
                detail: format!("{shown} was skipped.{detail}"),
            };
            if at.ends_with(TEMP_SUFFIX) {
                return Ok(skipped("Transfer temporary file".into(), String::new()));
            }
            if m.send_everything {
                continue;
            }
            let read = &*m.read(at);
            let include = m.included.matched_path_or_any_parents(read, dir);
            if let ignore::Match::Ignore(glob) = include {
                kept = Some(format!("Always include · {}", glob.original()));
                continue;
            }
            let ordinary = m.ignored.matched_path_or_any_parents(read, dir);
            let source = |pattern: &str| {
                let is_it = |p: &String| m.read(p) == pattern;
                if self.project.patterns.iter().any(is_it) {
                    "Project pattern"
                } else if DEFAULT_IGNORES.contains(&pattern) {
                    "Built-in pattern"
                } else {
                    "Global pattern"
                }
            };
            match ordinary {
                ignore::Match::Ignore(g) => {
                    return Ok(skipped(
                        format!("{} · {}", source(g.original()), g.original()),
                        String::new(),
                    ));
                }
                ignore::Match::Whitelist(g) if at == rel => {
                    kept = Some(format!("{} · {}", source(g.original()), g.original()))
                }
                _ => {}
            }
            if !m.waits_for_siblings(at, dir) {
                continue;
            }
            if let Some(base) = root {
                let path = safe_join(base, at)?;
                let folder = path.parent().context("Choose a path inside the folder.")?;
                let listing = match folder.read_dir() {
                    Ok(items) => items,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                    Err(e) => return Err(e).context("Could not check the files in this folder"),
                };
                let mut hits = Vec::new();
                for item in listing {
                    let item = item?;
                    if item.file_type()?.is_file()
                        && let Some(name) = item.file_name().to_str()
                    {
                        m.observe(name, parent, &mut local.active, &mut local.here, &mut hits);
                    }
                }
            }
            let found = preview.unwrap_or(&local);
            if let Some(i) = m.condition_rule(at, dir, &found.active) {
                let rule = &self.spec.conditional[i];
                let scope = if i
                    >= self
                        .spec
                        .conditional
                        .len()
                        .saturating_sub(self.project.conditional.len())
                {
                    "Project condition"
                } else if rule.built_in() {
                    "Built-in condition"
                } else {
                    "Global condition"
                };
                let reason = format!("{scope} · {} alongside {}", rule.pattern, rule.alongside);
                let mut detail = String::new();
                for (files, side) in [(&found.here, "this computer"), (&found.there, peer)] {
                    if let Some(name) = files.get(parent).and_then(|v| v.get(&i)) {
                        detail.push_str(&format!(" Matched {name} on {side}."));
                    }
                }
                if detail.is_empty() {
                    detail = format!(" A file on {peer} matched {}.", rule.alongside);
                }
                return Ok(skipped(reason, detail));
            }
        }
        let reason = if m.send_everything {
            "Send everything is on".to_string()
        } else {
            kept.unwrap_or_else(|| "No ignore rule applies".to_string())
        };
        Ok(Answer {
            ignored: false,
            reason,
            detail: "The ignore list allows this path.".into(),
        })
    }
}
