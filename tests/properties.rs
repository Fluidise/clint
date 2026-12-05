use fluidise_clint::{
    DIAGNOSTIC_LIMIT, DIAGNOSTIC_TEXT_LIMIT, Severity, Status, check_message, prepare_policy,
};
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(250))]

    #[test]
    fn arbitrary_input_never_panics_and_respects_limits(input in "\\PC{0,1024}") {
        let policy = prepare_policy(None).expect("default policy is valid");
        let result = check_message(&input, &policy);

        // Invariant 1: Diagnostics never exceed the maximum configured limit
        prop_assert!(result.diagnostics.len() <= DIAGNOSTIC_LIMIT);

        // Invariant 2: Diagnostic text is always bounded
        for diag in &result.diagnostics {
            prop_assert!(diag.message.chars().count() <= DIAGNOSTIC_TEXT_LIMIT);
        }

        // Invariant 3: Valid status implies no diagnostic errors
        if result.status == Status::Valid {
            prop_assert!(result.diagnostics.is_empty());
        }

        // Invariant 4: Non-valid non-ignored status implies at least one diagnostic
        if result.status != Status::Valid && result.status != Status::Ignored {
            prop_assert!(!result.diagnostics.is_empty());
        }
    }

    #[test]
    fn valid_conventional_commit_syntax_evaluates_valid(
        commit_type in prop_oneof![
            Just("feat"),
            Just("fix"),
            Just("docs"),
            Just("style"),
            Just("refactor"),
            Just("perf"),
            Just("test"),
            Just("build"),
            Just("ci"),
            Just("chore"),
        ],
        has_scope in any::<bool>(),
        scope in "[a-z0-9_-]{1,16}",
        desc in "[a-z][a-z0-9 ]{1,40}",
    ) {
        let policy = prepare_policy(None).expect("default policy is valid");
        let message = if has_scope {
            format!("{commit_type}({scope}): {desc}")
        } else {
            format!("{commit_type}: {desc}")
        };

        let result = check_message(&message, &policy);
        prop_assert_eq!(result.status, Status::Valid, "Expected valid for: {}", message);
        prop_assert!(result.diagnostics.is_empty());
    }

    #[test]
    fn revert_and_merge_patterns_never_panic(
        prefix in prop_oneof![
            Just("Merge branch "),
            Just("Merge pull request #"),
            Just("Revert \""),
            Just("Reapply \""),
        ],
        body in "\\PC{0,256}",
    ) {
        let policy = prepare_policy(None).expect("default policy is valid");
        let message = format!("{prefix}{body}");
        let result = check_message(&message, &policy);
        prop_assert!(result.diagnostics.len() <= DIAGNOSTIC_LIMIT);
    }

    #[test]
    fn severity_invariants_hold_for_arbitrary_inputs_and_levels(
        input in "\\PC{0,256}",
        type_lvl in prop_oneof![Just("error"), Just("warning"), Just("off")],
        scope_lvl in prop_oneof![Just("error"), Just("warning"), Just("off")],
        len_lvl in prop_oneof![Just("error"), Just("warning"), Just("off")],
        temp_lvl in prop_oneof![Just("error"), Just("warning"), Just("off")],
    ) {
        let cfg = format!(
            "[commit]\nversion = 1\nallowed-types = [\"feat\"]\nallowed-scopes = [\"cli\"]\nmax-title-length = 12\n\
             [commit.severity]\n\
             \"commit.type.not_allowed\" = \"{type_lvl}\"\n\
             \"commit.scope.not_allowed\" = \"{scope_lvl}\"\n\
             \"commit.title.too_long\" = \"{len_lvl}\"\n\
             \"commit.temporary.not_allowed\" = \"{temp_lvl}\"\n"
        );
        let policy = prepare_policy(Some(&cfg)).expect("generated policy is valid");
        let result = check_message(&input, &policy);

        prop_assert!(result.diagnostics.len() <= DIAGNOSTIC_LIMIT);
        for diag in &result.diagnostics {
            prop_assert!(diag.message.chars().count() <= DIAGNOSTIC_TEXT_LIMIT);
            if let Some(span) = &diag.span {
                prop_assert!(span.start <= span.end && span.end <= input.len());
                prop_assert!(input.is_char_boundary(span.start));
                prop_assert!(input.is_char_boundary(span.end));
            }
        }

        let has_error = result.diagnostics.iter().any(|d| d.severity == Severity::Error);
        match result.status {
            Status::Valid => prop_assert!(!has_error),
            Status::Ignored => {
                prop_assert!(result.diagnostics.is_empty());
                prop_assert!(result.reason.is_some());
            }
            Status::Invalid | Status::Error => prop_assert!(has_error),
        }
    }

    #[test]
    fn temporary_prefixes_respect_configured_level(
        prefix in prop_oneof![Just("fixup!"), Just("squash!"), Just("amend!")],
        rest in "[^\0\r]{0,128}",
        level in prop_oneof![Just("error"), Just("warning"), Just("off")],
    ) {
        let cfg = format!(
            "[commit]\nversion = 1\nmax-title-length = 10\n\
             [commit.severity]\n\
             \"commit.temporary.not_allowed\" = \"{level}\"\n"
        );
        let policy = prepare_policy(Some(&cfg)).expect("temporary policy is valid");
        let message = format!("{prefix}{rest}");
        let result = check_message(&message, &policy);

        match level {
            "off" => {
                prop_assert_eq!(result.status, Status::Ignored);
                prop_assert_eq!(result.reason, Some("temporary"));
                prop_assert!(result.diagnostics.is_empty());
            }
            "warning" => {
                prop_assert_eq!(result.status, Status::Valid);
                prop_assert_eq!(result.diagnostics.len(), 1);
                prop_assert_eq!(result.diagnostics[0].code, "commit.temporary.not_allowed");
                prop_assert_eq!(result.diagnostics[0].severity, Severity::Warning);
            }
            "error" => {
                prop_assert_eq!(result.status, Status::Invalid);
                prop_assert_eq!(result.diagnostics[0].code, "commit.temporary.not_allowed");
                prop_assert_eq!(result.diagnostics[0].severity, Severity::Error);
            }
            _ => unreachable!(),
        }
    }

    #[test]
    fn strip_comments_preserves_invariants_and_original_spans(
        lines in prop::collection::vec(
            prop_oneof![
                "# [^\0\r\n]{0,32}",
                Just("# ------------------------ >8 ------------------------".to_string()),
                Just(String::new()),
                "\\PC{0,64}",
            ],
            0..24,
        ),
        crlf in any::<bool>(),
    ) {
        let sep = if crlf { "\r\n" } else { "\n" };
        let input = lines.join(sep);
        let policy = prepare_policy(Some("[commit]\nversion = 1\nstrip-comments = true\n"))
            .expect("strip-comments policy is valid");
        let result = check_message(&input, &policy);

        prop_assert!(result.diagnostics.len() <= DIAGNOSTIC_LIMIT);
        for diag in &result.diagnostics {
            prop_assert!(diag.message.chars().count() <= DIAGNOSTIC_TEXT_LIMIT);
            if let Some(span) = &diag.span {
                prop_assert!(span.start <= span.end && span.end <= input.len());
                prop_assert!(input.is_char_boundary(span.start));
                prop_assert!(input.is_char_boundary(span.end));
            }
        }

        let has_error = result.diagnostics.iter().any(|d| d.severity == Severity::Error);
        match result.status {
            Status::Valid => prop_assert!(!has_error),
            Status::Ignored => {
                prop_assert!(result.diagnostics.is_empty());
                prop_assert!(result.reason.is_some());
            }
            Status::Invalid | Status::Error => prop_assert!(has_error),
        }
    }

    #[test]
    fn ignore_prefixes_respects_invariants_and_precedence(
        prefix in prop_oneof![
            Just("Bump "),
            Just("Release "),
            Just("fixup!"),
            Just("Merge "),
            Just("Revert "),
        ],
        tail in "[^\0\r]{0,128}",
        use_prefix in any::<bool>(),
    ) {
        let cfg = "[commit]\nversion = 1\nignore-prefixes = [\"Bump \", \"Release \", \"fixup!\", \"Merge \", \"Revert \"]\n";
        let policy = prepare_policy(Some(cfg)).expect("ignore-prefixes policy is valid");
        let input = if use_prefix {
            format!("{prefix}{tail}")
        } else {
            tail
        };
        let result = check_message(&input, &policy);

        prop_assert!(result.diagnostics.len() <= DIAGNOSTIC_LIMIT);
        for diag in &result.diagnostics {
            prop_assert!(diag.message.chars().count() <= DIAGNOSTIC_TEXT_LIMIT);
            if let Some(span) = &diag.span {
                prop_assert!(span.start <= span.end && span.end <= input.len());
                prop_assert!(input.is_char_boundary(span.start));
                prop_assert!(input.is_char_boundary(span.end));
            }
        }

        if use_prefix {
            prop_assert_eq!(result.status, Status::Ignored);
            prop_assert!(result.diagnostics.is_empty());
            prop_assert!(result.diagnostics_complete);
            prop_assert!(matches!(
                result.reason,
                Some("prefix" | "merge.git" | "merge.github" | "revert.git")
            ));
            if !matches!(prefix, "Merge " | "Revert ") {
                prop_assert_eq!(result.reason, Some("prefix"));
            }
        }
    }

    #[test]
    fn textual_policy_rules_preserve_invariants_and_spans(
        lines in prop::collection::vec(
            prop_oneof![
                "\\PC{0,64}",
                Just("feat: İ WIP Add.".to_string()),
                Just("feat(cli): fix JIRA-123".to_string()),
                Just("https://example.com/very/long/url/that/exceeds/limit".to_string()),
                Just("Signed-off-by: Alice <alice@example.com>".to_string()),
                Just("# comment".to_string()),
                Just("# ------------------------ >8 ------------------------".to_string()),
                Just(String::new()),
            ],
            0..28,
        ),
        strip_comments in any::<bool>(),
    ) {
        let input = lines.join("\n");
        let cfg = format!(
            "[commit]\nversion = 1\n\
             strip-comments = {strip_comments}\n\
             subject-case = \"lowercase\"\n\
             forbid-trailing-period = true\n\
             min-title-length = 12\n\
             max-title-length = 60\n\
             max-body-line-length = 20\n\
             min-body-length = 10\n\
             require-signed-off-by = true\n\
             require-ticket-prefixes = [\"JIRA-\", \"#\"]\n\
             forbidden-title-words = [\"WIP\", \"TODO\", \"fixme\"]\n\
             require-scope = true\n"
        );
        let policy = prepare_policy(Some(&cfg)).expect("all-rules policy is valid");
        let result = check_message(&input, &policy);

        prop_assert!(result.diagnostics.len() <= DIAGNOSTIC_LIMIT);
        for diag in &result.diagnostics {
            prop_assert!(diag.message.chars().count() <= DIAGNOSTIC_TEXT_LIMIT);
            if let Some(span) = &diag.span {
                prop_assert!(span.start <= span.end && span.end <= input.len());
                prop_assert!(input.is_char_boundary(span.start));
                prop_assert!(input.is_char_boundary(span.end));
            }
        }

        let has_error = result.diagnostics.iter().any(|d| d.severity == Severity::Error);
        match result.status {
            Status::Valid => prop_assert!(!has_error),
            Status::Ignored => {
                prop_assert!(result.diagnostics.is_empty());
                prop_assert!(result.reason.is_some());
            }
            Status::Invalid | Status::Error => prop_assert!(has_error),
        }
    }
}
