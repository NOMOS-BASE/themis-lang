use crate::error::{schema, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

fn parse_number(part: &str) -> Option<u64> {
    if part.is_empty() {
        return None;
    }
    if part.len() > 1 && part.starts_with('0') {
        return None;
    }
    if !part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    part.parse::<u64>().ok()
}

impl Version {
    pub fn parse(text: &str) -> Result<Version> {
        let mut parts = text.split('.');
        let major = parts.next();
        let minor = parts.next();
        let patch = parts.next();
        let extra = parts.next();
        if extra.is_some() {
            return Err(schema(format!("invalid version '{}'", text)));
        }
        let (major, minor, patch) = match (major, minor, patch) {
            (Some(a), Some(b), Some(c)) => (a, b, c),
            _ => return Err(schema(format!("invalid version '{}'", text))),
        };
        match (
            parse_number(major),
            parse_number(minor),
            parse_number(patch),
        ) {
            (Some(major), Some(minor), Some(patch)) => Ok(Version {
                major,
                minor,
                patch,
            }),
            _ => Err(schema(format!("invalid version '{}'", text))),
        }
    }

    pub fn to_text(&self) -> String {
        format!("{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Requirement {
    Exact(Version),
    Caret { lower: Version, upper: Version },
}

impl Requirement {
    pub fn parse(text: &str) -> Result<Requirement> {
        let mut chars = text.chars();
        let prefix = chars
            .next()
            .ok_or_else(|| schema(format!("invalid requirement '{}'", text)))?;
        let rest = &text[prefix.len_utf8()..];
        let version = Version::parse(rest)?;
        match prefix {
            '=' => Ok(Requirement::Exact(version)),
            '^' => {
                let upper = if version.major > 0 {
                    Version {
                        major: version.major + 1,
                        minor: 0,
                        patch: 0,
                    }
                } else {
                    Version {
                        major: 0,
                        minor: version.minor + 1,
                        patch: 0,
                    }
                };
                Ok(Requirement::Caret {
                    lower: version,
                    upper,
                })
            }
            _ => Err(schema(format!("invalid requirement '{}'", text))),
        }
    }

    pub fn lower_bound(&self) -> Version {
        match self {
            Requirement::Exact(v) => *v,
            Requirement::Caret { lower, .. } => *lower,
        }
    }

    pub fn upper_bound(&self) -> Option<Version> {
        match self {
            Requirement::Exact(_) => None,
            Requirement::Caret { upper, .. } => Some(*upper),
        }
    }

    pub fn allows(&self, v: Version) -> bool {
        match self {
            Requirement::Exact(e) => v == *e,
            Requirement::Caret { lower, upper } => v >= *lower && v < *upper,
        }
    }

    pub fn to_text(&self) -> String {
        match self {
            Requirement::Exact(v) => format!("={}", v.to_text()),
            Requirement::Caret { lower, .. } => format!("^{}", lower.to_text()),
        }
    }
}
