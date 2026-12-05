//! Agent-first commit validation. No filesystem, Git, process exits or output.
//!
//! ```
//! use fluidise_clint::{prepare_policy, check_message, Status};
//! let rules = prepare_policy(None).expect("default rules are valid");
//! let result = check_message("feat: add search", &rules);
//! assert_eq!(result.status, Status::Valid);
//! ```
//!
//! A caller cannot bypass policy validation by mutating internal rules:
//! ```compile_fail
//! let mut rules = fluidise_clint::prepare_policy(None).unwrap();
//! rules.ignore_merges = false;
//! ```
mod configuration;
mod message;
pub use configuration::prepare_policy;
pub use message::check_message;

pub const INPUT_LIMIT: usize = 1_048_576;
pub const OUTPUT_LIMIT: usize = 262_144;
pub const DIAGNOSTIC_LIMIT: usize = 20;
pub const DIAGNOSTIC_TEXT_LIMIT: usize = 512;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Status {
    Valid,
    Ignored,
    Invalid,
    Error,
}
impl Status {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Valid => "valid",
            Self::Ignored => "ignored",
            Self::Invalid => "invalid",
            Self::Error => "error",
        }
    }
    #[must_use]
    pub fn exit_code(self) -> u8 {
        match self {
            Self::Valid | Self::Ignored => 0,
            Self::Invalid => 1,
            Self::Error => 2,
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Severity {
    Error,
    Warning,
}
impl Severity {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Source {
    Message,
    Configuration,
    Arguments,
    Tool,
}
impl Source {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Message => "message",
            Self::Configuration => "configuration",
            Self::Arguments => "arguments",
            Self::Tool => "tool",
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Field {
    Key(String),
    Index(usize),
}
#[derive(Clone, Debug)]
pub struct Diagnostic {
    pub code: &'static str,
    pub message: String,
    pub severity: Severity,
    pub source: Source,
    pub field: Option<Vec<Field>>,
    pub span: Option<Span>,
}
impl Diagnostic {
    #[must_use]
    pub fn new(code: &'static str, message: &str, source: Source) -> Self {
        let text = if message.len() <= DIAGNOSTIC_TEXT_LIMIT {
            message.to_string()
        } else {
            let mut s: String = message.chars().take(DIAGNOSTIC_TEXT_LIMIT).collect();
            if message.chars().nth(DIAGNOSTIC_TEXT_LIMIT).is_some() {
                s = message.chars().take(DIAGNOSTIC_TEXT_LIMIT - 3).collect();
                s.push_str("...");
            }
            s
        };
        Self {
            code,
            message: text,
            severity: Severity::Error,
            source,
            field: None,
            span: None,
        }
    }
    pub(crate) fn at(mut self, start: usize, end: usize) -> Self {
        self.span = Some(Span { start, end });
        self
    }
    pub(crate) fn field(mut self, name: &str, index: Option<usize>) -> Self {
        let mut field = vec![Field::Key("commit".into())];
        if !name.is_empty() {
            field.push(Field::Key(name.into()));
        }
        if let Some(i) = index {
            field.push(Field::Index(i));
        }
        self.field = Some(field);
        self
    }
}
#[derive(Clone, Debug)]
pub struct ConfigurationSummary {
    pub source: &'static str,
    pub used_sections: Vec<String>,
    pub unrecognized_sections: Vec<String>,
}
#[derive(Clone, Debug)]
pub struct CheckResult {
    pub status: Status,
    pub reason: Option<&'static str>,
    pub diagnostics_complete: bool,
    pub diagnostics: Vec<Diagnostic>,
    pub configuration: Option<ConfigurationSummary>,
}
impl CheckResult {
    #[must_use]
    pub fn error(diagnostic: Diagnostic) -> Self {
        Self {
            status: Status::Error,
            reason: None,
            diagnostics_complete: true,
            diagnostics: vec![diagnostic],
            configuration: None,
        }
    }
}
pub(crate) const DEFAULT_TYPES: &[&str] = &[
    "feat", "fix", "docs", "style", "refactor", "perf", "test", "build", "ci", "chore", "revert",
];

#[derive(Clone, Debug)]
pub(crate) enum AllowedTypes {
    Default,
    Custom(Vec<String>),
}

/// Policy rules whose level `[commit.severity]` may change, paired with their default level.
pub(crate) const TUNABLE_RULES: [(&str, Level); 13] = [
    ("commit.type.not_allowed", Level::Error),
    ("commit.scope.not_allowed", Level::Error),
    ("commit.title.too_long", Level::Error),
    ("commit.temporary.not_allowed", Level::Error),
    ("commit.description.case", Level::Warning),
    ("commit.description.trailing_period", Level::Warning),
    ("commit.title.too_short", Level::Warning),
    ("commit.body.line_too_long", Level::Warning),
    ("commit.body.too_short", Level::Warning),
    ("commit.footer.signed_off_by_missing", Level::Error),
    ("commit.ticket.missing", Level::Error),
    ("commit.title.forbidden_word", Level::Error),
    ("commit.scope.missing", Level::Error),
];
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Level {
    Error,
    Warning,
    Off,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SubjectCase {
    Any,
    Lowercase,
}

/// Immutable validated rules. Only `prepare_policy` can construct this type.
#[derive(Clone, Debug)]
#[allow(clippy::struct_excessive_bools)]
pub struct Policy {
    pub(crate) allowed_types: AllowedTypes,
    allowed_scopes: Option<Vec<String>>,
    max_title_length: Option<u64>,
    min_title_length: Option<u64>,
    max_body_line_length: Option<u64>,
    min_body_length: Option<u64>,
    subject_case: SubjectCase,
    forbid_trailing_period: bool,
    require_signed_off_by: bool,
    require_ticket_prefixes: Vec<String>,
    forbidden_title_words: Vec<String>,
    require_scope: bool,
    ignore_merges: bool,
    ignore_reverts: bool,
    ignore_prefixes: Vec<String>,
    strip_comments: bool,
    levels: [Level; TUNABLE_RULES.len()],
    summary: ConfigurationSummary,
}
impl Policy {
    #[must_use]
    pub fn configuration(&self) -> &ConfigurationSummary {
        &self.summary
    }

    /// Return a copy of this policy with Git comment and scissors stripping enabled.
    #[must_use]
    pub fn with_strip_comments(mut self) -> Self {
        self.strip_comments = true;
        self
    }

    pub(crate) fn is_allowed_type(&self, kind: &str) -> bool {
        match &self.allowed_types {
            AllowedTypes::Default => DEFAULT_TYPES.contains(&kind),
            AllowedTypes::Custom(types) => types.iter().any(|t| t == kind),
        }
    }

    pub(crate) fn level(&self, code: &str) -> Level {
        TUNABLE_RULES
            .iter()
            .position(|(c, _)| *c == code)
            .map_or(Level::Error, |i| self.levels[i])
    }
}

pub(crate) struct Diagnostics {
    items: Vec<Diagnostic>,
}
impl Diagnostics {
    pub(crate) fn new() -> Self {
        Self { items: Vec::new() }
    }
    /// True once no further error can be retained: the cap is reached and
    /// holds no warning that an error could replace.
    pub(crate) fn full(&self) -> bool {
        self.items.len() == DIAGNOSTIC_LIMIT
            && self.items.iter().all(|d| d.severity == Severity::Error)
    }
    pub(crate) fn push(&mut self, d: Diagnostic) {
        if self.items.len() < DIAGNOSTIC_LIMIT {
            self.items.push(d);
        } else if d.severity == Severity::Error
            && let Some(i) = self
                .items
                .iter()
                .rposition(|w| {
                    w.severity == Severity::Warning && w.code == "commit.body.line_too_long"
                })
                .or_else(|| {
                    self.items
                        .iter()
                        .rposition(|w| w.severity == Severity::Warning)
                })
        {
            self.items.remove(i);
            self.items.push(d);
        }
    }
    /// Push a policy-rule diagnostic at the level configured for its code.
    pub(crate) fn push_rule(&mut self, policy: &Policy, mut d: Diagnostic) {
        match policy.level(d.code) {
            Level::Off => {}
            Level::Warning => {
                d.severity = Severity::Warning;
                self.push(d);
            }
            Level::Error => self.push(d),
        }
    }
    /// Push a post-loop policy-rule diagnostic, displacing a repeated
    /// `commit.body.line_too_long` warning at the cap so line-level warning
    /// saturation never masks whole-message diagnostics like `commit.body.too_short`.
    pub(crate) fn push_rule_priority(&mut self, policy: &Policy, mut d: Diagnostic) {
        match policy.level(d.code) {
            Level::Off => {}
            Level::Warning => {
                d.severity = Severity::Warning;
                if self.items.len() < DIAGNOSTIC_LIMIT {
                    self.items.push(d);
                } else if let Some(i) = self.items.iter().rposition(|w| {
                    w.severity == Severity::Warning && w.code == "commit.body.line_too_long"
                }) {
                    self.items.remove(i);
                    self.items.push(d);
                }
            }
            Level::Error => self.push(d),
        }
    }
    pub(crate) fn result(
        self,
        success: Status,
        failure: Status,
        summary: Option<ConfigurationSummary>,
    ) -> CheckResult {
        CheckResult {
            status: if self.items.iter().any(|d| d.severity == Severity::Error) {
                failure
            } else {
                success
            },
            reason: None,
            diagnostics_complete: self.items.len() < DIAGNOSTIC_LIMIT,
            diagnostics: self.items,
            configuration: summary,
        }
    }
}
pub(crate) fn valid_type(s: &str) -> bool {
    let mut b = s.bytes();
    b.next().is_some_and(|c| c.is_ascii_lowercase())
        && b.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}
pub(crate) fn valid_scope(s: &str) -> bool {
    !s.is_empty() && s.trim() == s && !s.chars().any(|c| c.is_control() || c == '(' || c == ')')
}

#[cfg(test)]
mod tests {
    use super::*;
    fn warning() -> Diagnostic {
        let mut d = Diagnostic::new("commit.title.too_long", "w", Source::Message);
        d.severity = Severity::Warning;
        d
    }
    #[test]
    fn errors_displace_warnings_at_the_cap() {
        let mut ds = Diagnostics::new();
        for _ in 0..DIAGNOSTIC_LIMIT {
            ds.push(warning());
        }
        assert!(!ds.full());
        ds.push(Diagnostic::new("commit.body.invalid", "e", Source::Message));
        let r = ds.result(Status::Valid, Status::Invalid, None);
        assert_eq!(r.status, Status::Invalid);
        assert_eq!(r.diagnostics.len(), DIAGNOSTIC_LIMIT);
        assert_eq!(r.diagnostics.last().unwrap().code, "commit.body.invalid");
        assert!(!r.diagnostics_complete);
    }
}
