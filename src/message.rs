use crate::{
    CheckResult, Diagnostic, Diagnostics, INPUT_LIMIT, Level, Policy, Source, Status, SubjectCase,
    valid_scope, valid_type,
};

/// Validate the exact UTF-8 text, preserving original byte positions.
#[must_use]
pub fn check_message(text: &str, policy: &Policy) -> CheckResult {
    let summary = || Some(policy.summary.clone());
    if text.len() > INPUT_LIMIT {
        let mut r = CheckResult::error(Diagnostic::new(
            "input.limit_exceeded",
            "Message exceeds the byte limit.",
            Source::Message,
        ));
        r.configuration = summary();
        return r;
    }
    let bytes = text.as_bytes();
    if (bytes.contains(&0) || bytes.contains(&b'\r'))
        && let Some(i) = bytes.iter().enumerate().find_map(|(i, &b)| {
            (b == 0 || (b == b'\r' && bytes.get(i + 1) != Some(&b'\n'))).then_some(i)
        })
    {
        let mut r = CheckResult::error(
            Diagnostic::new(
                "input.content.unsupported",
                "NUL and bare CR are unsupported.",
                Source::Message,
            )
            .at(i, i + 1),
        );
        r.configuration = summary();
        return r;
    }
    // Content validation above makes trimming CR/LF equivalent to dropping
    // trailing empty lines. Keep offsets in the original text; do not allocate
    // one entry per line for newline-heavy inputs.
    let mut lines = Lines::new(text, policy.strip_comments);
    let (title, title_start) = lines.next().unwrap_or(("", 0));
    if let Some(reason) = ignored(title, lines.clone().map(|(line, _)| line), policy) {
        return CheckResult {
            status: Status::Ignored,
            reason: Some(reason),
            diagnostics_complete: true,
            diagnostics: vec![],
            configuration: summary(),
        };
    }
    let mut ds = Diagnostics::new();
    if ["fixup!", "squash!", "amend!"]
        .iter()
        .any(|p| title.starts_with(p))
    {
        let level = policy.level("commit.temporary.not_allowed");
        if level == Level::Off {
            return CheckResult {
                status: Status::Ignored,
                reason: Some("temporary"),
                diagnostics_complete: true,
                diagnostics: vec![],
                configuration: summary(),
            };
        }
        ds.push_rule(
            policy,
            Diagnostic::new(
                "commit.temporary.not_allowed",
                "Temporary commit messages are not allowed.",
                Source::Message,
            )
            .at(title_start, title_start + title.len()),
        );
        if level == Level::Warning {
            return ds.result(Status::Valid, Status::Invalid, summary());
        }
    } else {
        let parsed = header(title);
        if let Some(hdr) = parsed {
            if !valid_type(hdr.kind) {
                ds.push(
                    Diagnostic::new(
                        "commit.type.case",
                        "Commit types must be lowercase ASCII.",
                        Source::Message,
                    )
                    .at(title_start, title_start + hdr.kind.len()),
                );
            } else if !policy.is_allowed_type(hdr.kind) {
                ds.push_rule(
                    policy,
                    Diagnostic::new(
                        "commit.type.not_allowed",
                        "Commit type is not allowed.",
                        Source::Message,
                    )
                    .at(title_start, title_start + hdr.kind.len()),
                );
            }
            if let (Some(scope), Some(allowed)) = (hdr.scope, &policy.allowed_scopes)
                && !allowed.iter().any(|s| s == scope)
            {
                ds.push_rule(
                    policy,
                    Diagnostic::new(
                        "commit.scope.not_allowed",
                        "Commit scope is not allowed.",
                        Source::Message,
                    )
                    .at(
                        title_start + hdr.kind.len() + 1,
                        title_start + hdr.kind.len() + 1 + scope.len(),
                    ),
                );
            }
            if policy.require_scope && hdr.scope.is_none() {
                let pos = title_start + hdr.kind.len();
                ds.push_rule(
                    policy,
                    Diagnostic::new(
                        "commit.scope.missing",
                        "Commit scope is required.",
                        Source::Message,
                    )
                    .at(pos, pos),
                );
            }
            if policy.subject_case == SubjectCase::Lowercase {
                let trimmed = hdr.description.trim_start();
                if let Some(first) = trimmed.chars().next()
                    && first.is_uppercase()
                {
                    let lead = hdr.description.len() - trimmed.len();
                    let start = title_start + hdr.description_offset + lead;
                    ds.push_rule(
                        policy,
                        Diagnostic::new(
                            "commit.description.case",
                            "Commit description must not start with an uppercase letter.",
                            Source::Message,
                        )
                        .at(start, start + first.len_utf8()),
                    );
                }
            }
            if policy.forbid_trailing_period {
                let trimmed = hdr.description.trim_end();
                if trimmed.ends_with('.') {
                    let dot_end = title_start + hdr.description_offset + trimmed.len();
                    ds.push_rule(
                        policy,
                        Diagnostic::new(
                            "commit.description.trailing_period",
                            "Commit description must not end with a period.",
                            Source::Message,
                        )
                        .at(dot_end - 1, dot_end),
                    );
                }
            }
        } else {
            ds.push(
                Diagnostic::new(
                    "commit.header.invalid",
                    "Expected type, optional scope/!, colon, space and a nonblank description.",
                    Source::Message,
                )
                .at(title_start, title_start + title.len()),
            );
        }
    }
    let max_title_length = policy
        .max_title_length
        .filter(|_| policy.level("commit.title.too_long") != Level::Off);
    let min_title_length = policy
        .min_title_length
        .filter(|_| policy.level("commit.title.too_short") != Level::Off);
    if max_title_length.is_some() || min_title_length.is_some() {
        let title_chars = title.chars().count() as u64;
        if max_title_length.is_some_and(|max| title_chars > max) {
            ds.push_rule(
                policy,
                Diagnostic::new(
                    "commit.title.too_long",
                    "Commit title exceeds the configured length.",
                    Source::Message,
                )
                .at(title_start, title_start + title.len()),
            );
        }
        if min_title_length.is_some_and(|min| title_chars < min) {
            ds.push_rule(
                policy,
                Diagnostic::new(
                    "commit.title.too_short",
                    "Commit title is shorter than the configured minimum length.",
                    Source::Message,
                )
                .at(title_start, title_start + title.len()),
            );
        }
    }
    if !policy.forbidden_title_words.is_empty()
        && policy.level("commit.title.forbidden_word") != Level::Off
    {
        check_forbidden_words(title, title_start, policy, &mut ds);
    }
    let check_tickets = !policy.require_ticket_prefixes.is_empty()
        && policy.level("commit.ticket.missing") != Level::Off;
    let check_signed_off_by = policy.require_signed_off_by
        && policy.level("commit.footer.signed_off_by_missing") != Level::Off;
    let max_body_line_length = policy
        .max_body_line_length
        .filter(|_| policy.level("commit.body.line_too_long") != Level::Off);
    let min_body_length = policy
        .min_body_length
        .filter(|_| policy.level("commit.body.too_short") != Level::Off);
    let mut has_ticket = check_tickets && line_has_ticket(title, &policy.require_ticket_prefixes);
    let mut has_signed_off_by = false;
    if let Some((s, i)) = lines.next().filter(|(s, _)| !s.is_empty()) {
        ds.push(
            Diagnostic::new(
                "commit.body.invalid",
                "Body must be separated from the title by an empty line.",
                Source::Message,
            )
            .at(i, i + s.len()),
        );
        if check_tickets && !has_ticket {
            has_ticket = line_has_ticket(s, &policy.require_ticket_prefixes)
                || lines.any(|(line, _)| line_has_ticket(line, &policy.require_ticket_prefixes));
        }
    } else {
        let mut in_footers = false;
        let mut current: Option<(usize, usize, bool, bool)> = None;
        let mut previous_empty = true;
        let mut body_counter = BodyCounter::default();
        for (line, start) in lines {
            if ds.full() {
                break;
            }
            if check_tickets
                && !has_ticket
                && line_has_ticket(line, &policy.require_ticket_prefixes)
            {
                has_ticket = true;
            }
            if max_body_line_length.is_some_and(|max| {
                !line.contains("http://")
                    && !line.contains("https://")
                    && line.chars().count() as u64 > max
            }) {
                ds.push_rule(
                    policy,
                    Diagnostic::new(
                        "commit.body.line_too_long",
                        "Body line exceeds the configured length.",
                        Source::Message,
                    )
                    .at(start, start + line.len()),
                );
            }
            let eligible = in_footers || previous_empty;
            previous_empty = line.is_empty();
            if let Some((token, is_colon, value)) = eligible.then(|| footer(line)).flatten() {
                if let Some((a, b, nonblank, is_dco)) = current.take() {
                    if !nonblank {
                        ds.push(
                            Diagnostic::new(
                                "commit.footer.invalid",
                                "Footer value must not be blank.",
                                Source::Message,
                            )
                            .at(a, b),
                        );
                    } else if is_dco {
                        has_signed_off_by = true;
                    }
                }
                in_footers = true;
                current = Some((
                    start,
                    start + line.len(),
                    value.chars().any(|c| !c.is_whitespace()),
                    check_signed_off_by && is_colon && token == "Signed-off-by",
                ));
            } else if let Some((_, end, nonblank, _)) = current.as_mut() {
                *end = start + line.len();
                *nonblank |= line.chars().any(|c| !c.is_whitespace());
            } else if min_body_length.is_some() {
                body_counter.push_line(line, start);
            }
        }
        if let Some((a, b, nonblank, is_dco)) = current {
            if !nonblank {
                ds.push(
                    Diagnostic::new(
                        "commit.footer.invalid",
                        "Footer value must not be blank.",
                        Source::Message,
                    )
                    .at(a, b),
                );
            } else if is_dco {
                has_signed_off_by = true;
            }
        }
        if min_body_length.is_some_and(|min| body_counter.chars < min) {
            let (span_start, span_end) = body_counter
                .span
                .unwrap_or((title_start, title_start + title.len()));
            ds.push_rule_priority(
                policy,
                Diagnostic::new(
                    "commit.body.too_short",
                    "Commit body is shorter than the configured minimum length.",
                    Source::Message,
                )
                .at(span_start, span_end),
            );
        }
    }
    if check_signed_off_by && !has_signed_off_by {
        ds.push_rule_priority(
            policy,
            Diagnostic::new(
                "commit.footer.signed_off_by_missing",
                "Commit must include a Signed-off-by footer.",
                Source::Message,
            )
            .at(title_start, title_start + title.len()),
        );
    }
    if check_tickets && !has_ticket {
        ds.push_rule_priority(
            policy,
            Diagnostic::new(
                "commit.ticket.missing",
                "Commit must reference a ticket matching a configured prefix.",
                Source::Message,
            )
            .at(title_start, title_start + title.len()),
        );
    }
    ds.result(Status::Valid, Status::Invalid, summary())
}

const SCISSORS_LINE: &str = "# ------------------------ >8 ------------------------";

fn is_horizontal_blank(line: &str) -> bool {
    line.bytes().all(|b| matches!(b, b' ' | b'\t'))
}

#[derive(Clone)]
struct Lines<'a> {
    rest: &'a str,
    offset: usize,
    strip_comments: bool,
    started: bool,
    next_content_at: usize,
    done: bool,
}

impl<'a> Lines<'a> {
    fn new(text: &'a str, strip_comments: bool) -> Self {
        let rest = if strip_comments {
            text
        } else {
            text.trim_end_matches(['\r', '\n'])
        };
        Self {
            rest,
            offset: 0,
            strip_comments,
            started: false,
            next_content_at: 0,
            done: false,
        }
    }

    fn next_raw(&mut self) -> Option<(&'a str, usize)> {
        if self.done {
            return None;
        }
        let start = self.offset;
        if let Some(nl) = self.rest.find('\n') {
            let raw = &self.rest[..nl];
            self.rest = &self.rest[nl + 1..];
            self.offset += nl + 1;
            Some((raw.strip_suffix('\r').unwrap_or(raw), start))
        } else {
            let raw = self.rest;
            self.rest = "";
            self.done = true;
            Some((raw.strip_suffix('\r').unwrap_or(raw), start))
        }
    }

    fn find_next_content(&self) -> Option<usize> {
        let mut probe = self.clone();
        while let Some((line, start)) = probe.next_raw() {
            if line == SCISSORS_LINE {
                return None;
            }
            if line.starts_with('#') || is_horizontal_blank(line) {
                continue;
            }
            return Some(start);
        }
        None
    }
}

impl<'a> Iterator for Lines<'a> {
    type Item = (&'a str, usize);

    fn next(&mut self) -> Option<Self::Item> {
        if !self.strip_comments {
            return self.next_raw();
        }
        while let Some((line, start)) = self.next_raw() {
            if line == SCISSORS_LINE {
                self.done = true;
                return None;
            }
            if line.starts_with('#') {
                continue;
            }
            // Expose blank lines as empty without changing original byte offsets.
            let line = if is_horizontal_blank(line) { "" } else { line };
            if !self.started && line.is_empty() {
                continue;
            }
            if line.is_empty() && start >= self.next_content_at {
                if let Some(pos) = self.find_next_content() {
                    self.next_content_at = pos;
                } else {
                    self.done = true;
                    return None;
                }
            }
            self.started = true;
            return Some((line, start));
        }
        None
    }
}
struct Header<'a> {
    kind: &'a str,
    scope: Option<&'a str>,
    description: &'a str,
    description_offset: usize,
}

#[derive(Default)]
struct BodyCounter {
    started: bool,
    chars: u64,
    pending_ws: u64,
    span: Option<(usize, usize)>,
}

impl BodyCounter {
    fn push_line(&mut self, line: &str, start: usize) {
        if self.started {
            self.pending_ws += 1;
        }
        for (idx, ch) in line.char_indices() {
            if !ch.is_whitespace() {
                if self.started {
                    self.chars += self.pending_ws;
                    self.pending_ws = 0;
                    if let Some((_, end)) = self.span.as_mut() {
                        *end = start + idx + ch.len_utf8();
                    }
                } else {
                    self.started = true;
                    self.span = Some((start + idx, start + idx + ch.len_utf8()));
                }
                self.chars += 1;
            } else if self.started {
                self.pending_ws += 1;
            }
        }
    }
}

fn line_has_ticket(line: &str, prefixes: &[String]) -> bool {
    let lbytes = line.as_bytes();
    prefixes.iter().any(|prefix| {
        let pbytes = prefix.as_bytes();
        if pbytes.len() >= lbytes.len() {
            return false;
        }
        (0..(lbytes.len() - pbytes.len())).any(|i| {
            (i == 0 || !lbytes[i - 1].is_ascii_alphanumeric())
                && lbytes[i..i + pbytes.len()] == *pbytes
                && lbytes[i + pbytes.len()].is_ascii_digit()
        })
    })
}

fn check_forbidden_words(title: &str, title_start: usize, policy: &Policy, ds: &mut Diagnostics) {
    let bytes = title.as_bytes();
    for word in &policy.forbidden_title_words {
        let wbytes = word.as_bytes();
        let wlen = wbytes.len();
        if wlen == 0 || wlen > bytes.len() {
            continue;
        }
        let mut i = 0;
        while i + wlen <= bytes.len() {
            if ds.full() {
                return;
            }
            let before_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
            let after_ok = i + wlen == bytes.len() || !bytes[i + wlen].is_ascii_alphanumeric();
            if before_ok && after_ok && bytes[i..i + wlen].eq_ignore_ascii_case(wbytes) {
                ds.push_rule(
                    policy,
                    Diagnostic::new(
                        "commit.title.forbidden_word",
                        "Commit title contains a forbidden word.",
                        Source::Message,
                    )
                    .at(title_start + i, title_start + i + wlen),
                );
                i += wlen;
            } else {
                i += 1;
            }
        }
    }
}

fn header(title: &str) -> Option<Header<'_>> {
    if !title.contains(": ") {
        return None;
    }
    let end = title.find(['(', '!', ':'])?;
    let (kind, mut rest) = title.split_at(end);
    if !kind.bytes().next()?.is_ascii_alphabetic()
        || !kind.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return None;
    }
    let scope = if rest.starts_with('(') {
        let close = rest.find(')')?;
        let scope = &rest[1..close];
        if !valid_scope(scope) {
            return None;
        }
        rest = &rest[close + 1..];
        Some(scope)
    } else {
        None
    };
    let rest = rest.strip_prefix('!').unwrap_or(rest);
    let description = rest.strip_prefix(": ")?;
    let description_offset = title.len() - description.len();
    description
        .chars()
        .any(|c| !c.is_whitespace())
        .then_some(Header {
            kind,
            scope,
            description,
            description_offset,
        })
}
fn footer(line: &str) -> Option<(&str, bool, &str)> {
    for (token, marker) in [
        ("BREAKING CHANGE", "BREAKING CHANGE: "),
        ("BREAKING-CHANGE", "BREAKING-CHANGE: "),
    ] {
        if let Some(value) = line.strip_prefix(marker) {
            return Some((token, true, value));
        }
    }
    let end = line
        .bytes()
        .position(|b| !b.is_ascii_alphanumeric() && b != b'-')?;
    let (token, rest) = line.split_at(end);
    let (is_colon, value) = if let Some(v) = rest.strip_prefix(": ") {
        (true, v)
    } else {
        (false, rest.strip_prefix(" #")?)
    };
    // Reserved rupture tokens only accept the colon separator.
    if token == "BREAKING-CHANGE" || token == "BREAKING CHANGE" {
        return None;
    }
    token
        .split('-')
        .all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric()))
        .then_some((token, is_colon, value))
}
fn ignored<'a>(
    title: &str,
    lines: impl Iterator<Item = &'a str>,
    p: &Policy,
) -> Option<&'static str> {
    let word = |s: &str| !s.is_empty() && !s.chars().any(|c| c.is_whitespace() || c.is_control());
    if p.ignore_merges {
        if let Some(rest) = title.strip_prefix("Merge pull request #")
            && let Some((number, source)) = rest.split_once(" from ")
            && !number.starts_with('0')
            && !number.is_empty()
            && number.bytes().all(|b| b.is_ascii_digit())
            && word(source)
        {
            return Some("merge.github");
        }
        if let Some(rest) = title.strip_prefix("Merge branch '")
            && let Some((source, tail)) = rest.split_once('\'')
            && word(source)
            && (tail.is_empty() || tail.strip_prefix(" into ").is_some_and(word))
        {
            return Some("merge.git");
        }
    }
    if p.ignore_reverts && is_git_revert(title, lines) {
        return Some("revert.git");
    }
    if p.ignore_prefixes
        .iter()
        .any(|prefix| title.starts_with(prefix))
    {
        return Some("prefix");
    }
    None
}
fn is_git_revert<'a>(title: &str, mut lines: impl Iterator<Item = &'a str>) -> bool {
    let subject = title
        .strip_prefix("Revert \"")
        .or_else(|| title.strip_prefix("Reapply \""));
    if subject.is_none_or(|s| s.strip_suffix('"').is_none_or(str::is_empty)) {
        return false;
    }
    if !lines.next().is_some_and(str::is_empty) {
        return false;
    }
    let hash =
        |s: &str| (s.len() == 40 || s.len() == 64) && s.bytes().all(|c| c.is_ascii_hexdigit());
    let Some(reference) = lines
        .next()
        .and_then(|l| l.strip_prefix("This reverts commit "))
    else {
        return false;
    };
    if !reference.strip_suffix('.').is_some_and(hash) {
        let Some(first) = reference.strip_suffix(", reversing") else {
            return false;
        };
        let Some(second) = lines
            .next()
            .and_then(|l| l.strip_prefix("changes made to "))
            .and_then(|l| l.strip_suffix('.'))
        else {
            return false;
        };
        if !hash(first) || !hash(second) || first.len() != second.len() {
            return false;
        }
    }
    lines.next().is_none_or(str::is_empty)
}
