use crate::{
    AllowedTypes, CheckResult, ConfigurationSummary, Diagnostic, Diagnostics, Field, INPUT_LIMIT,
    Level, Policy, Source, Status, TUNABLE_CODES, valid_scope, valid_type,
};
use std::collections::HashSet;
use toml::de::{DeTable, DeValue};

const PATTERN_LIST_LIMIT: usize = 64;
const PATTERN_BYTE_LIMIT: usize = 128;

fn parse_pattern_list(
    name: &str,
    value: &toml::Spanned<DeValue<'_>>,
    ds: &mut Diagnostics,
) -> Vec<String> {
    let span = value.span();
    let Some(array) = value.get_ref().as_array() else {
        ds.push(
            Diagnostic::new(
                "config.value.invalid",
                "Invalid value for this configuration field.",
                Source::Configuration,
            )
            .field(name, None)
            .at(span.start, span.end),
        );
        return Vec::new();
    };
    if array.is_empty() || array.len() > PATTERN_LIST_LIMIT {
        ds.push(
            Diagnostic::new(
                "config.value.invalid",
                "Expected a nonempty array of at most 64 entries.",
                Source::Configuration,
            )
            .field(name, None)
            .at(span.start, span.end),
        );
        return Vec::new();
    }
    let mut seen = HashSet::new();
    let mut values = Vec::with_capacity(array.len());
    for (index, item) in array.iter().enumerate() {
        if ds.full() {
            break;
        }
        if let Some(text) = item.get_ref().as_str()
            && !text.is_empty()
            && text.len() <= PATTERN_BYTE_LIMIT
            && !text.chars().any(char::is_control)
            && seen.insert(text)
        {
            values.push(text.to_owned());
        } else {
            let s = item.span();
            ds.push(
                Diagnostic::new(
                    "config.value.invalid",
                    "Expected a unique nonempty string up to 128 bytes without control characters.",
                    Source::Configuration,
                )
                .field(name, Some(index))
                .at(s.start, s.end),
            );
        }
    }
    values
}

/// Prepare rules from TOML in memory, or defaults. Never reads files.
///
/// # Errors
///
/// Returns a [`CheckResult`] with [`Status::Error`] when the input exceeds
/// [`INPUT_LIMIT`], contains invalid TOML syntax, or violates the `[commit]`
/// configuration schema.
pub fn prepare_policy(input: Option<&str>) -> Result<Policy, CheckResult> {
    let mut p = Policy {
        allowed_types: AllowedTypes::Default,
        allowed_scopes: None,
        max_title_length: None,
        ignore_merges: true,
        ignore_reverts: true,
        ignore_prefixes: Vec::new(),
        strip_comments: false,
        levels: [Level::Error; TUNABLE_CODES.len()],
        summary: ConfigurationSummary {
            source: if input.is_some() { "file" } else { "defaults" },
            used_sections: vec![],
            unrecognized_sections: vec![],
        },
    };
    let Some(input) = input else {
        return Ok(p);
    };
    if input.len() > INPUT_LIMIT {
        return Err(CheckResult::error(Diagnostic::new(
            "config.limit_exceeded",
            "Configuration exceeds the byte limit.",
            Source::Configuration,
        )));
    }
    let table = DeTable::parse(input).map_err(|e| {
        let mut d = Diagnostic::new(
            "config.syntax.invalid",
            "Invalid TOML syntax.",
            Source::Configuration,
        );
        if let Some(s) = e.span() {
            d = d.at(s.start, s.end);
        }
        CheckResult::error(d)
    })?;
    let table = table.get_ref();
    for key in table.keys() {
        if key.get_ref().as_ref() == "commit" {
            p.summary.used_sections.push("commit".into());
        } else {
            p.summary
                .unrecognized_sections
                .push(key.get_ref().to_string());
        }
    }
    let Some(commit) = table.get("commit") else {
        return Ok(p);
    };
    let Some(section) = commit.get_ref().as_table() else {
        let range = commit.span();
        let mut result = CheckResult::error(
            Diagnostic::new(
                "config.value.invalid",
                "commit must be a table.",
                Source::Configuration,
            )
            .field("", None)
            .at(range.start, range.end),
        );
        result.configuration = Some(p.summary);
        return Err(result);
    };
    let mut ds = Diagnostics::new();
    // Version is a prerequisite: never interpret a different schema.
    let version_error = match section.get("version") {
        None => Some(
            Diagnostic::new(
                "config.version.missing",
                "commit.version is required.",
                Source::Configuration,
            )
            .field("version", None),
        ),
        Some(v) => {
            let code = match v.get_ref() {
                DeValue::Integer(i) => {
                    if i64::from_str_radix(i.as_str(), i.radix()).ok() == Some(1) {
                        None
                    } else {
                        Some("config.version.unsupported")
                    }
                }
                _ => Some("config.value.invalid"),
            };
            code.map(|code| {
                let s = v.span();
                Diagnostic::new(
                    code,
                    "commit.version must be the supported integer 1.",
                    Source::Configuration,
                )
                .field("version", None)
                .at(s.start, s.end)
            })
        }
    };
    if let Some(d) = version_error {
        ds.push(d);
        return Err(ds.result(Status::Valid, Status::Error, Some(p.summary)));
    }
    for (key, value) in section {
        if ds.full() {
            break;
        }
        let name: &str = key.get_ref().as_ref();
        let v = value.get_ref();
        let span = value.span();
        let bad = || {
            Diagnostic::new(
                "config.value.invalid",
                "Invalid value for this configuration field.",
                Source::Configuration,
            )
            .field(name, None)
            .at(span.start, span.end)
        };
        match name {
            "version" => {}
            "allowed-types" | "allowed-scopes" => {
                let Some(array) = v.as_array() else {
                    ds.push(bad());
                    continue;
                };
                if array.is_empty() {
                    ds.push(bad());
                    continue;
                }
                let mut seen = HashSet::new();
                let mut values = Vec::new();
                for (index, value) in array.iter().enumerate() {
                    if ds.full() {
                        break;
                    }
                    let text = value.get_ref().as_str();
                    if let Some(text) = text
                        && (if name == "allowed-types" {
                            valid_type(text)
                        } else {
                            valid_scope(text)
                        })
                        && seen.insert(text)
                    {
                        values.push(text.to_owned());
                    } else {
                        let s = value.span();
                        ds.push(
                            Diagnostic::new(
                                "config.value.invalid",
                                "Expected a valid, unique nonempty string.",
                                Source::Configuration,
                            )
                            .field(name, Some(index))
                            .at(s.start, s.end),
                        );
                    }
                }
                if name == "allowed-types" {
                    p.allowed_types = AllowedTypes::Custom(values);
                } else {
                    p.allowed_scopes = Some(values);
                }
            }
            "max-title-length" => {
                let n = v
                    .as_integer()
                    .and_then(|i| {
                        u64::from_str_radix(i.as_str().trim_start_matches('+'), i.radix()).ok()
                    })
                    .filter(|n| *n > 0 && i64::try_from(*n).is_ok());
                if let Some(n) = n {
                    p.max_title_length = Some(n);
                } else {
                    ds.push(bad());
                }
            }
            "ignore-prefixes" => {
                p.ignore_prefixes = parse_pattern_list(name, value, &mut ds);
            }
            "ignore-merges" | "ignore-reverts" | "strip-comments" => {
                if let Some(b) = v.as_bool() {
                    match name {
                        "ignore-merges" => p.ignore_merges = b,
                        "ignore-reverts" => p.ignore_reverts = b,
                        _ => p.strip_comments = b,
                    }
                } else {
                    ds.push(bad());
                }
            }
            "severity" => {
                let Some(rules) = v.as_table() else {
                    ds.push(bad());
                    continue;
                };
                for (rule, level) in rules {
                    if ds.full() {
                        break;
                    }
                    let code: &str = rule.get_ref().as_ref();
                    let field = Some(vec![
                        Field::Key("commit".into()),
                        Field::Key("severity".into()),
                        Field::Key(code.into()),
                    ]);
                    let Some(index) = TUNABLE_CODES.iter().position(|c| *c == code) else {
                        let s = rule.span();
                        let mut d = Diagnostic::new(
                            "config.key.unknown",
                            "Severity is only configurable for policy rules.",
                            Source::Configuration,
                        )
                        .at(s.start, s.end);
                        d.field = field;
                        ds.push(d);
                        continue;
                    };
                    match level.get_ref().as_str() {
                        Some("error") => p.levels[index] = Level::Error,
                        Some("warning") => p.levels[index] = Level::Warning,
                        Some("off") => p.levels[index] = Level::Off,
                        _ => {
                            let s = level.span();
                            let mut d = Diagnostic::new(
                                "config.value.invalid",
                                "Expected \"error\", \"warning\" or \"off\".",
                                Source::Configuration,
                            )
                            .at(s.start, s.end);
                            d.field = field;
                            ds.push(d);
                        }
                    }
                }
            }
            _ => {
                let s = key.span();
                ds.push(
                    Diagnostic::new(
                        "config.key.unknown",
                        "Unknown key in commit configuration.",
                        Source::Configuration,
                    )
                    .field(name, None)
                    .at(s.start, s.end),
                );
            }
        }
    }
    if ds.items.is_empty() {
        Ok(p)
    } else {
        Err(ds.result(Status::Valid, Status::Error, Some(p.summary)))
    }
}
