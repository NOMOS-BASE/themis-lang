//! Four-cell verifier result vocabulary from THEMIS-ASSURANCE-SPEC-001 §5.2.

/// The four distinct verifier cells. A partial or out-of-fragment result is
/// never `Absent`; the verifier reports partial analysis as `Unknown` and
/// never emits `Absent` for an out-of-fragment obligation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cell {
    Absent,
    Partial,
    Unsupported,
    Unknown,
}

impl Cell {
    pub fn as_str(self) -> &'static str {
        match self {
            Cell::Absent => "absent",
            Cell::Partial => "partial",
            Cell::Unsupported => "unsupported",
            Cell::Unknown => "unknown",
        }
    }

    pub fn blocks_promotion(self) -> bool {
        !matches!(self, Cell::Absent)
    }
}

impl Default for Cell {
    fn default() -> Self {
        Cell::Unknown
    }
}

/// Absence is established only by the verifier's own ruleset from canonical
/// TIR; anything else fails closed to `Unknown`.
pub fn from_ruleset_absence(established: bool) -> Cell {
    if established {
        Cell::Absent
    } else {
        Cell::Unknown
    }
}
