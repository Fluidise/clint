use fluidise_clint::*;
fn policy() -> Policy {
    prepare_policy(None).unwrap()
}
#[test]
fn approved_catalogue() {
    let cases: serde_json::Value = serde_json::from_str(include_str!("catalogue.json")).unwrap();
    for c in cases.as_array().unwrap() {
        let r = check_message(c["message"].as_str().unwrap(), &policy());
        assert_eq!(
            r.status == Status::Valid,
            c["valid"].as_bool().unwrap(),
            "{}: {:?}",
            c["id"],
            r
        );
    }
}
#[test]
fn configuration_replacement_scopes_and_unicode_length() {
    let p = prepare_policy(Some(
        "[commit]\nversion=1\nallowed-types=['deps']\nallowed-scopes=['cli']\nmax-title-length=12",
    ))
    .unwrap();
    assert_eq!(check_message("deps: éééééé", &p).status, Status::Valid);
    for s in ["feat: a", "deps(CLI): a", "deps: abcdefg"] {
        assert_eq!(check_message(s, &p).status, Status::Invalid);
    }
    let p = prepare_policy(Some("[commit]\nversion=1\nmax-title-length=6")).unwrap();
    assert_eq!(check_message("fix: é\r\n\r\nx", &p).status, Status::Valid);
    let r = check_message("fix: e\u{301}", &p);
    assert_eq!(r.diagnostics[0].code, "commit.title.too_long");
    assert_eq!(r.diagnostics[0].span, Some(Span { start: 0, end: 8 }));
}
#[test]
fn config_validation_and_prerequisites() {
    for s in [
        "[commit]\nversion='1'",
        "[commit]\nversion=1.0",
        "[commit]\nversion=2",
        "[commit]",
        "commit=1",
        "[commit]\nversion=1\nallowed-types=[]",
        "[commit]\nversion=1\nallowed-types=['feat','feat']",
        "[commit]\nversion=1\nallowed-types=['FEAT']",
        "[commit]\nversion=1\nallowed-scopes=[' cli']",
        "[commit]\nversion=1\nallowed-scopes=['a(b)']",
        "[commit]\nversion=1\nmax-title-length=0",
        "[commit]\nversion=1\nmax-title-length=1.0",
        "[commit]\nversion=1\nignore-merges='true'",
        "[commit]\nversion=1\nother=1",
    ] {
        let r = prepare_policy(Some(s)).unwrap_err();
        assert_eq!(r.status, Status::Error, "{s}");
        assert!(!r.diagnostics.is_empty());
    }
    let r = prepare_policy(Some("[commit]\nversion=999\nunknown=1\nallowed-types=[]")).unwrap_err();
    assert_eq!(r.diagnostics.len(), 1);
    for v in ["1", "+1", "0x1", "0b1", "0o1"] {
        assert!(
            prepare_policy(Some(&format!("[commit]\nversion={v}"))).is_ok(),
            "{v}"
        );
    }
    assert!(prepare_policy(Some("[foreign]\nversion='future'\nanything={deep=['ok']}")).is_ok());
    assert_eq!(
        prepare_policy(Some("[foreign]\nbad="))
            .unwrap_err()
            .diagnostics[0]
            .code,
        "config.syntax.invalid"
    );
}
#[test]
fn config_diagnostics_are_bounded_and_located() {
    let s = format!(
        "[commit]\nversion=1\nallowed-types=[{}]\n",
        vec!["''"; 1000].join(",")
    );
    let r = prepare_policy(Some(&s)).unwrap_err();
    assert_eq!(r.diagnostics.len(), 20);
    assert!(!r.diagnostics_complete);
    for (i, d) in r.diagnostics.iter().enumerate() {
        assert_eq!(
            d.field,
            Some(vec![
                Field::Key("commit".into()),
                Field::Key("allowed-types".into()),
                Field::Index(i)
            ])
        );
        let span = d.span.as_ref().unwrap();
        assert_eq!(&s[span.start..span.end], "''");
    }
    let r = prepare_policy(Some("[commit]\nunknown=1")).unwrap_err();
    assert!(r.diagnostics[0].span.is_none());
}
#[test]
fn input_content_and_boundaries() {
    let p = policy();
    for s in ["fix: a\0", "fix: a\rb"] {
        assert_eq!(
            check_message(s, &p).diagnostics[0].code,
            "input.content.unsupported"
        );
    }
    assert_eq!(check_message("\u{feff}fix: a", &p).status, Status::Invalid);
    for s in ["fix: a", "fix: a\n", "fix: a\n\n", "fix: a\r\n\r\nbody\n"] {
        assert_eq!(check_message(s, &p).status, Status::Valid);
    }
    let mut s = "fix: ".to_string();
    s.push_str(&"a".repeat(INPUT_LIMIT - s.len()));
    assert_eq!(check_message(&s, &p).status, Status::Valid);
    s.push('a');
    assert_eq!(
        check_message(&s, &p).diagnostics[0].code,
        "input.limit_exceeded"
    );
    assert_eq!(
        prepare_policy(Some(&" ".repeat(INPUT_LIMIT + 1)))
            .unwrap_err()
            .diagnostics[0]
            .code,
        "config.limit_exceeded"
    );
    let deep = format!("x={}0{}", "[".repeat(100), "]".repeat(100));
    assert_eq!(
        prepare_policy(Some(&deep)).unwrap_err().diagnostics[0].code,
        "config.syntax.invalid"
    );
}
#[test]
fn merges_reverts_and_no_provenance_assumption() {
    let p = policy();
    for title in [
        "Merge branch 'topic'",
        "Merge branch 'topic' into main",
        "Merge pull request #42 from patch-1",
        "Merge pull request #123456789012345678901234567890 from owner/branch",
    ] {
        let r = check_message(&format!("{title}\nopaque body"), &p);
        assert_eq!(r.status, Status::Ignored, "{title}");
        assert_eq!(r.status.exit_code(), 0);
    }
    for title in [
        "Merge branch ''",
        "Merge branch 'two words'",
        "Merge branch 'topic' garbage",
        "Merge pull request #01 from topic",
        "Merge pull request #0 from topic",
        "Merge pull request #42 from topic x",
    ] {
        assert_eq!(check_message(title, &p).status, Status::Invalid, "{title}");
    }
    for size in [40, 64] {
        for action in ["Revert", "Reapply"] {
            let first = "a".repeat(size);
            let second = "B".repeat(size);
            for reference in [
                format!("This reverts commit {first}."),
                format!("This reverts commit {first}, reversing\nchanges made to {second}."),
            ] {
                let text = format!("{action} \"Revert \"feat: a\"\"\n\n{reference}");
                assert_eq!(check_message(&text, &p).reason, Some("revert.git"));
                assert_eq!(
                    check_message(&(text.clone() + "\n\nReason."), &p).status,
                    Status::Ignored
                );
                assert_eq!(
                    check_message(&(text + "\nReason."), &p).status,
                    Status::Invalid
                );
            }
        }
    }
    for s in [
        "Revert \"feat: a\"",
        "Revert \"feat: a\"\n\nThis reverts commit abc123.",
    ] {
        assert_eq!(check_message(s, &p).status, Status::Invalid);
    }
    let p = prepare_policy(Some(
        "[commit]\nversion=1\nignore-merges=false\nignore-reverts=false",
    ))
    .unwrap();
    assert_eq!(
        check_message("Merge branch 'topic'", &p).status,
        Status::Invalid
    );
    assert_eq!(
        check_message(
            &format!(
                "Revert \"feat: a\"\n\nThis reverts commit {}.",
                "a".repeat(40)
            ),
            &p
        )
        .status,
        Status::Invalid
    );
}
#[test]
fn footer_continuation_boundaries_and_independent_errors() {
    let r = check_message("fix: a\r\n\r\nRefs #\r\nReviewed-by: ", &policy());
    assert_eq!(r.diagnostics.len(), 2);
    assert_eq!(r.diagnostics[0].span, Some(Span { start: 10, end: 16 }));
    let r = check_message("fix: a\n\nRefs #\ncontinued\n\nReviewed-by: x", &policy());
    assert_eq!(r.status, Status::Valid);
    let s = format!("fix: a\n\n{}", vec!["Refs #"; 30].join("\n"));
    let r = check_message(&s, &policy());
    assert_eq!(r.diagnostics.len(), 20);
    assert!(!r.diagnostics_complete);
    assert_eq!(check_message("feat!: a", &policy()).status, Status::Valid);
}
#[test]
fn diagnostic_text_bound() {
    let d = Diagnostic::new("test", &"é".repeat(1000), Source::Tool);
    assert_eq!(d.message.chars().count(), 512);
    assert!(d.message.ends_with("..."));
}

#[test]
fn regression_scope_separator_is_outside_parentheses() {
    let p = prepare_policy(Some(
        "[commit]\nversion=1\nallowed-scopes=['a: b', 'é: x!']",
    ))
    .unwrap();
    for message in ["fix(a: b): desc", "fix(a: b)!: desc", "fix(é: x!): desc"] {
        assert_eq!(
            check_message(message, &p).status,
            Status::Valid,
            "{message}"
        );
    }
    for message in [
        "fix(a: b: desc",
        "fix(a(b)): desc",
        "fix(a: b)!!: desc",
        "fix(a: b): ",
    ] {
        assert_eq!(
            check_message(message, &p).status,
            Status::Invalid,
            "{message}"
        );
    }
}

#[test]
fn regression_footer_separator_is_before_its_value() {
    for footer in ["Refs #123: text", "Refs: text #123"] {
        let message = format!("fix: a\n\n{footer}\nBREAKING CHANGE: ");
        let result = check_message(&message, &policy());
        assert_eq!(result.status, Status::Invalid, "{footer}");
        assert_eq!(result.diagnostics.len(), 1);
        assert_eq!(result.diagnostics[0].code, "commit.footer.invalid");
        let span = result.diagnostics[0].span.as_ref().unwrap();
        assert_eq!(&message[span.start..span.end], "BREAKING CHANGE: ");
        assert_eq!(
            check_message(&(message + "\nactual change"), &policy()).status,
            Status::Valid
        );
    }
}

#[test]
fn trailing_empty_lines_preserve_complete_results() {
    let p = policy();
    let revert = format!(
        "Revert \"feat: é\"\n\nThis reverts commit {}.",
        "a".repeat(40)
    );
    let reversing = format!(
        "Reapply \"feat: é\"\n\nThis reverts commit {}, reversing\nchanges made to {}.",
        "a".repeat(40),
        "b".repeat(40)
    );
    for base in [
        "",
        "feat: é",
        "feat: é\nbody",
        "feat: é\n\nbody",
        "feat: é\n\nRefs #",
        "feat: é\n\nRefs #\ncontinued",
        "feat: é\n\nRefs #\nReviewed-by: ",
        "Merge branch 'topic'",
        &revert,
        &reversing,
    ] {
        for newline in ["\n", "\r\n"] {
            let text = base.replace('\n', newline);
            let expected = format!("{:?}", check_message(&text, &p));
            for count in [1, 2, 20] {
                let actual = check_message(&(text.clone() + &newline.repeat(count)), &p);
                assert_eq!(format!("{actual:?}"), expected, "{text:?}, {count}");
            }
        }
    }
}

#[test]
fn dense_lines_keep_limits_and_original_footer_spans() {
    let p = policy();
    for newline in ["\n", "\r\n"] {
        let prefix = format!(
            "feat: é{newline}{newline}{}",
            format!("x{newline}").repeat(10_000)
        );
        let message = format!("{prefix}{newline}Refs #{newline}Reviewed-by: {newline}{newline}");
        let result = check_message(&message, &p);
        assert_eq!(result.diagnostics.len(), 2);
        assert!(result.diagnostics_complete);
        for diagnostic in &result.diagnostics {
            assert_eq!(diagnostic.code, "commit.footer.invalid");
            let span = diagnostic.span.as_ref().unwrap();
            assert!(matches!(
                &message[span.start..span.end],
                "Refs #" | "Reviewed-by: "
            ));
        }
    }
    let mut text = "feat: a\n\n".to_string();
    text.push_str(&"\n".repeat(INPUT_LIMIT - text.len()));
    assert_eq!(check_message(&text, &p).status, Status::Valid);
    text.push('\r');
    // Size validation precedes content validation, including for newline floods.
    let result = check_message(&text, &p);
    assert_eq!(result.status, Status::Error);
    assert_eq!(result.diagnostics[0].code, "input.limit_exceeded");
    text.truncate(INPUT_LIMIT);
    text.replace_range(INPUT_LIMIT - 1.., "\r");
    assert_eq!(
        check_message(&text, &p).diagnostics[0].code,
        "input.content.unsupported"
    );
}

fn with_severity(rules: &str) -> Policy {
    prepare_policy(Some(&format!(
        "[commit]\nversion=1\nallowed-types=['feat']\nallowed-scopes=['cli']\nmax-title-length=10\n[commit.severity]\n{rules}"
    )))
    .unwrap()
}
#[test]
fn severity_levels_drive_status_without_changing_codes() {
    let message = "fix(api): longer than ten";
    let strict = check_message(message, &with_severity(""));
    assert_eq!(strict.status, Status::Invalid);
    assert!(
        strict
            .diagnostics
            .iter()
            .all(|d| d.severity == Severity::Error)
    );
    let codes = |r: &CheckResult| r.diagnostics.iter().map(|d| d.code).collect::<Vec<_>>();
    let all = "'commit.type.not_allowed'='warning'\n'commit.scope.not_allowed'='warning'\n'commit.title.too_long'='warning'";
    let warned = check_message(message, &with_severity(all));
    assert_eq!(warned.status, Status::Valid);
    assert_eq!(codes(&warned), codes(&strict));
    assert!(
        warned
            .diagnostics
            .iter()
            .all(|d| d.severity == Severity::Warning)
    );
    let off = all.replace("'warning'", "'off'");
    let r = check_message(message, &with_severity(&off));
    assert_eq!(r.status, Status::Valid);
    assert!(r.diagnostics.is_empty());
    // An error anywhere keeps the message invalid, alongside the warnings.
    let mixed = check_message(
        "fix(a): b\nbody",
        &with_severity("'commit.type.not_allowed'='warning'"),
    );
    assert_eq!(mixed.status, Status::Invalid);
    assert_eq!(
        codes(&mixed),
        [
            "commit.type.not_allowed",
            "commit.scope.not_allowed",
            "commit.body.invalid"
        ]
    );
    assert_eq!(mixed.diagnostics[0].severity, Severity::Warning);
}
#[test]
fn temporary_commits_follow_their_configured_level() {
    for title in [
        "fixup! feat: add search",
        "squash! feat: add search",
        "amend! feat: add search",
    ] {
        let r = check_message(title, &policy());
        assert_eq!(r.status, Status::Invalid, "{title}");
        assert_eq!(r.diagnostics[0].code, "commit.temporary.not_allowed");
        let p = prepare_policy(Some(
            "[commit]\nversion=1\nmax-title-length=10\n[commit.severity]\n'commit.temporary.not_allowed'='warning'",
        ))
        .unwrap();
        let r = check_message(title, &p);
        assert_eq!(r.status, Status::Valid, "{title}");
        assert_eq!(r.diagnostics.len(), 1);
        assert_eq!(r.diagnostics[0].severity, Severity::Warning);
        let p = prepare_policy(Some(
            "[commit]\nversion=1\n[commit.severity]\n'commit.temporary.not_allowed'='off'",
        ))
        .unwrap();
        let r = check_message(title, &p);
        assert_eq!(r.status, Status::Ignored, "{title}");
        assert_eq!(r.reason, Some("temporary"));
        assert!(r.diagnostics.is_empty());
    }
}
#[test]
fn severity_table_rejects_specification_rules_and_bad_values() {
    for (rules, code) in [
        ("'commit.header.invalid'='warning'", "config.key.unknown"),
        ("'commit.type.case'='off'", "config.key.unknown"),
        ("'commit.body.invalid'='warning'", "config.key.unknown"),
        ("'commit.footer.invalid'='warning'", "config.key.unknown"),
        ("'no.such.rule'='error'", "config.key.unknown"),
        ("'commit.title.too_long'='warn'", "config.value.invalid"),
        ("'commit.title.too_long'=true", "config.value.invalid"),
    ] {
        let s = format!("[commit]\nversion=1\n[commit.severity]\n{rules}");
        let r = prepare_policy(Some(&s)).unwrap_err();
        assert_eq!(r.status, Status::Error, "{rules}");
        let d = &r.diagnostics[0];
        assert_eq!(d.code, code, "{rules}");
        let Some(Field::Key(key)) = d.field.as_ref().and_then(|f| f.get(2)) else {
            panic!("{rules}: {:?}", d.field);
        };
        assert!(rules.starts_with(&format!("'{key}'")));
    }
    let r = prepare_policy(Some("[commit]\nversion=1\nseverity='warning'")).unwrap_err();
    assert_eq!(r.diagnostics[0].code, "config.value.invalid");
}

#[test]
fn strip_comments_config_and_or_semantics() {
    for bad in [
        "[commit]\nversion=1\nstrip-comments='true'",
        "[commit]\nversion=1\nstrip-comments=1",
    ] {
        let r = prepare_policy(Some(bad)).unwrap_err();
        assert_eq!(r.status, Status::Error, "{bad}");
        assert_eq!(r.diagnostics[0].code, "config.value.invalid");
        assert_eq!(
            r.diagnostics[0].field,
            Some(vec![
                Field::Key("commit".into()),
                Field::Key("strip-comments".into()),
            ])
        );
    }

    let verbose = "feat: add search\n# comment\n# ------------------------ >8 ------------------------\ndiff --git a/x b/x\n";
    let default_policy = policy();
    assert_eq!(
        check_message(verbose, &default_policy).status,
        Status::Invalid
    );
    assert_eq!(
        check_message(verbose, &default_policy.with_strip_comments()).status,
        Status::Valid
    );

    let cfg_false = prepare_policy(Some("[commit]\nversion=1\nstrip-comments=false")).unwrap();
    assert_eq!(check_message(verbose, &cfg_false).status, Status::Invalid);
    assert_eq!(
        check_message(verbose, &cfg_false.with_strip_comments()).status,
        Status::Valid
    );

    let cfg_true = prepare_policy(Some("[commit]\nversion=1\nstrip-comments=true")).unwrap();
    assert_eq!(check_message(verbose, &cfg_true).status, Status::Valid);
    assert_eq!(
        check_message(verbose, &cfg_true.with_strip_comments()).status,
        Status::Valid
    );
}

#[test]
fn strip_comments_leading_blanks_scissors_and_original_spans() {
    let p = prepare_policy(Some(
        "[commit]\nversion=1\nallowed-types=['feat']\nallowed-scopes=['cli']\nmax-title-length=12\nstrip-comments=true",
    ))
    .unwrap();

    // Leading comments and leading blank lines (LF and CRLF) are dropped (matching git stripspace).
    for msg in [
        "# leading\nfeat(cli): a\n",
        "# leading\n\n# second\n\nfeat(cli): a\n",
        "# leading\r\n\r\nfeat(cli): a\r\n",
        "\n# comment\n\nfeat(cli): a\n",
        "\n\nfeat(cli): a\n",
    ] {
        assert_eq!(check_message(msg, &p).status, Status::Valid, "{msg:?}");
    }

    // Without strip-comments, leading blank lines remain invalid at [0..0).
    let strict = policy();
    for msg in ["\n# comment\n\nfeat(cli): a\n", "\n\nfeat(cli): a\n"] {
        let r = check_message(msg, &strict);
        assert_eq!(r.status, Status::Invalid, "{msg:?}");
        assert_eq!(r.diagnostics[0].code, "commit.header.invalid");
        assert_eq!(r.diagnostics[0].span, Some(Span { start: 0, end: 0 }));
    }

    // Title diagnostics keep exact original byte offsets after leading comments.
    let bad_title = "# é\n\nFIX(api): too long title\n";
    let r = check_message(bad_title, &p);
    assert_eq!(r.status, Status::Invalid);
    let title_offset = bad_title.find("FIX").unwrap();
    assert_eq!(r.diagnostics[0].code, "commit.type.case");
    assert_eq!(
        r.diagnostics[0].span,
        Some(Span {
            start: title_offset,
            end: title_offset + 3
        })
    );
    assert_eq!(r.diagnostics[1].code, "commit.scope.not_allowed");
    assert_eq!(
        r.diagnostics[1].span,
        Some(Span {
            start: title_offset + 4,
            end: title_offset + 7
        })
    );
    assert_eq!(r.diagnostics[2].code, "commit.title.too_long");
    assert_eq!(
        r.diagnostics[2].span,
        Some(Span {
            start: title_offset,
            end: title_offset + "FIX(api): too long title".len()
        })
    );

    let temp_msg = "# note\n\nfixup! feat: a\n";
    let r = check_message(temp_msg, &p);
    assert_eq!(r.diagnostics[0].code, "commit.temporary.not_allowed");
    let span = r.diagnostics[0].span.as_ref().unwrap();
    assert_eq!(&temp_msg[span.start..span.end], "fixup! feat: a");

    // Empty stripped messages report commit.header.invalid at [0..0).
    for empty in [
        "# only comment\n",
        "# c1\n\n# c2\n\n",
        "# ------------------------ >8 ------------------------\nfeat(cli): a\n",
    ] {
        let r = check_message(empty, &p);
        assert_eq!(r.status, Status::Invalid, "{empty:?}");
        assert_eq!(r.diagnostics.len(), 1);
        assert_eq!(r.diagnostics[0].code, "commit.header.invalid");
        assert_eq!(r.diagnostics[0].span, Some(Span { start: 0, end: 0 }));
    }

    // Non-exact scissors markers are ordinary '#' comments (matching Git's wt_status_locate_end).
    for not_scissors in [
        "# ---- >8 ----\nfeat(cli): a\n",
        "# -------- >8 --------\nfeat(cli): a\n",
        "# ------------------------ >8 ------------------------ \nfeat(cli): a\n",
        "#\t------------------------ >8 ------------------------\nfeat(cli): a\n",
        "# ------------------------ 8< ------------------------\nfeat(cli): a\n",
    ] {
        assert_eq!(
            check_message(not_scissors, &p).status,
            Status::Valid,
            "{not_scissors:?}"
        );
    }

    // Short scissors marker does not hide an invalid footer that Git itself keeps.
    let short_marker_footer = "feat(cli): x\n\n# ---- >8 ----\nRefs #\n";
    let r = check_message(short_marker_footer, &p);
    assert_eq!(r.status, Status::Invalid);
    assert_eq!(r.diagnostics[0].code, "commit.footer.invalid");
    let span = r.diagnostics[0].span.as_ref().unwrap();
    assert_eq!(&short_marker_footer[span.start..span.end], "Refs #");

    // Indented '#' is not a comment.
    let indented = "feat(cli): a\n # not a comment\n";
    let r = check_message(indented, &p);
    assert_eq!(r.status, Status::Invalid);
    assert_eq!(r.diagnostics[0].code, "commit.body.invalid");
    let span = r.diagnostics[0].span.as_ref().unwrap();
    assert_eq!(&indented[span.start..span.end], " # not a comment");
}

#[test]
fn strip_comments_footers_merges_reverts_and_raw_limits() {
    let p = policy().with_strip_comments();

    // '#' between a footer and its continuation is skipped.
    assert_eq!(
        check_message("feat: a\n\nRefs #\n# comment\ncontinued\n", &p).status,
        Status::Valid
    );
    let blank_cont = "feat: a\n\nRefs #\n# comment\n   \n# tail\n";
    let r = check_message(blank_cont, &p);
    assert_eq!(r.status, Status::Invalid);
    assert_eq!(r.diagnostics.len(), 1);
    assert_eq!(r.diagnostics[0].code, "commit.footer.invalid");
    let span = r.diagnostics[0].span.as_ref().unwrap();
    assert_eq!(&blank_cont[span.start..span.end], "Refs #\n# comment\n   ");

    let trailing_comment = "feat: a\n\nRefs #\n\n# comment\n";
    let r = check_message(trailing_comment, &p);
    assert_eq!(r.diagnostics[0].code, "commit.footer.invalid");
    let span = r.diagnostics[0].span.as_ref().unwrap();
    assert_eq!(&trailing_comment[span.start..span.end], "Refs #");

    // Ignored merges/reverts work after stripping leading/trailing comments.
    assert_eq!(
        check_message("# note\n\nMerge branch 'topic'\n# tail\n", &p).reason,
        Some("merge.git")
    );
    let revert = format!(
        "# note\n\nRevert \"feat: a\"\n\nThis reverts commit {}.\n\n# Please enter...\n",
        "a".repeat(40)
    );
    assert_eq!(check_message(&revert, &p).reason, Some("revert.git"));

    // Raw NUL, bare CR, and 1 MiB checks still run BEFORE stripping (even after scissors).
    for bad in [
        "feat: a\n# ------------------------ >8 ------------------------\n\0",
        "feat: a\n# ------------------------ >8 ------------------------\n\rx",
    ] {
        let r = check_message(bad, &p);
        assert_eq!(r.status, Status::Error, "{bad:?}");
        assert_eq!(r.diagnostics[0].code, "input.content.unsupported");
    }
    let mut oversize =
        "feat: a\n# ------------------------ >8 ------------------------\n".to_string();
    oversize.push_str(&"x".repeat(INPUT_LIMIT - oversize.len() + 1));
    let r = check_message(&oversize, &p);
    assert_eq!(r.status, Status::Error);
    assert_eq!(r.diagnostics[0].code, "input.limit_exceeded");

    // Streaming 1 MiB newline-only inputs complete cleanly without per-line Vec allocation.
    let newlines_only = "\n".repeat(INPUT_LIMIT);
    let r = check_message(&newlines_only, &p);
    assert_eq!(r.status, Status::Invalid);
    assert_eq!(r.diagnostics[0].code, "commit.header.invalid");
    assert_eq!(r.diagnostics[0].span, Some(Span { start: 0, end: 0 }));

    let mut valid_newlines = "feat: a\n\n".to_string();
    valid_newlines.push_str(&"\n".repeat(INPUT_LIMIT - valid_newlines.len()));
    assert_eq!(check_message(&valid_newlines, &p).status, Status::Valid);
}

#[test]
fn ignore_prefixes_matching_case_sensitivity_utf8_precedence_and_strip_comments() {
    let p = prepare_policy(Some(
        "[commit]\nversion=1\nignore-prefixes=['Bump ', '🚀 release: ', 'Merge ', 'Revert ', 'fixup!', 'squash!', 'amend!']\n",
    ))
    .unwrap();

    // Matching prefix returns Ignored with reason "prefix", empty diagnostics, complete, exit 0.
    for msg in [
        "Bump serde from 1.0 to 1.1\n\nopaque body\n",
        "🚀 release: v1.0.0",
    ] {
        let r = check_message(msg, &p);
        assert_eq!(r.status, Status::Ignored, "{msg:?}");
        assert_eq!(r.reason, Some("prefix"), "{msg:?}");
        assert!(r.diagnostics.is_empty());
        assert!(r.diagnostics_complete);
        assert_eq!(r.status.exit_code(), 0);
    }

    // Non-matching prefix and case-sensitivity (exact case-sensitive match).
    for msg in [
        "bump serde from 1.0 to 1.1",
        "BUMP serde from 1.0 to 1.1",
        "release: v1.0.0",
        "other non-conventional title",
    ] {
        let r = check_message(msg, &p);
        assert_eq!(r.status, Status::Invalid, "{msg:?}");
        assert_eq!(r.reason, None, "{msg:?}");
    }
    assert_eq!(
        check_message("feat: normal commit", &p).status,
        Status::Valid
    );

    // Precedence 1: ignore-merges / ignore-reverts win over ignore-prefixes.
    let merge_git = check_message("Merge branch 'main'", &p);
    assert_eq!(merge_git.status, Status::Ignored);
    assert_eq!(merge_git.reason, Some("merge.git"));

    let merge_gh = check_message("Merge pull request #42 from owner/branch", &p);
    assert_eq!(merge_gh.status, Status::Ignored);
    assert_eq!(merge_gh.reason, Some("merge.github"));

    let revert = format!(
        "Revert \"feat: a\"\n\nThis reverts commit {}.",
        "a".repeat(40)
    );
    let revert_res = check_message(&revert, &p);
    assert_eq!(revert_res.status, Status::Ignored);
    assert_eq!(revert_res.reason, Some("revert.git"));

    // Non-matching revert body still falls through to ignore-prefixes.
    let partial_revert = check_message("Revert \"feat: a\"", &p);
    assert_eq!(partial_revert.status, Status::Ignored);
    assert_eq!(partial_revert.reason, Some("prefix"));

    // With ignore-merges/ignore-reverts disabled, ignore-prefixes takes over.
    let p_no_merges_reverts = prepare_policy(Some(
        "[commit]\nversion=1\nignore-merges=false\nignore-reverts=false\nignore-prefixes=['Merge ', 'Revert ']\n",
    ))
    .unwrap();
    assert_eq!(
        check_message("Merge branch 'main'", &p_no_merges_reverts).reason,
        Some("prefix")
    );
    assert_eq!(
        check_message(&revert, &p_no_merges_reverts).reason,
        Some("prefix")
    );

    // Precedence 2: ignore-prefixes wins over temporary commits (fixup!/squash!/amend!).
    for temp in [
        "fixup! feat: add search",
        "squash! feat: add search",
        "amend! feat: add search",
    ] {
        let r = check_message(temp, &p);
        assert_eq!(r.status, Status::Ignored, "{temp}");
        assert_eq!(r.reason, Some("prefix"), "{temp}");
        assert!(r.diagnostics.is_empty());
    }

    // Interaction with strip-comments: comments and leading blank lines are stripped before matching.
    let verbose_bot = "# leading comment\n\nBump serde to 1.1\n# ------------------------ >8 ------------------------\ndiff --git a/a b/a\n";
    assert_eq!(check_message(verbose_bot, &p).status, Status::Invalid);
    let r = check_message(verbose_bot, &p.with_strip_comments());
    assert_eq!(r.status, Status::Ignored);
    assert_eq!(r.reason, Some("prefix"));
    assert!(r.diagnostics.is_empty());
}

#[test]
fn ignore_prefixes_config_validation_and_bounds() {
    // Array-level errors: non-array, empty array, > 64 entries.
    let over_limit = format!(
        "[commit]\nversion=1\nignore-prefixes=[{}]\n",
        (0..65)
            .map(|i| format!("'p{i}'"))
            .collect::<Vec<_>>()
            .join(",")
    );
    for bad in [
        "[commit]\nversion=1\nignore-prefixes='Bump '\n",
        "[commit]\nversion=1\nignore-prefixes=true\n",
        "[commit]\nversion=1\nignore-prefixes=1\n",
        "[commit]\nversion=1\nignore-prefixes=[]\n",
        over_limit.as_str(),
    ] {
        let r = prepare_policy(Some(bad)).unwrap_err();
        assert_eq!(r.status, Status::Error, "{bad}");
        assert_eq!(r.diagnostics.len(), 1, "{bad}");
        assert_eq!(r.diagnostics[0].code, "config.value.invalid");
        assert_eq!(
            r.diagnostics[0].field,
            Some(vec![
                Field::Key("commit".into()),
                Field::Key("ignore-prefixes".into()),
            ])
        );
        assert!(r.diagnostics[0].span.is_some());
    }

    // Entry-level errors: empty string, duplicate, non-string, control chars (\n, \r, \t, \0, DEL), > 128 bytes.
    let over_128_ascii = format!(
        "[commit]\nversion=1\nignore-prefixes=['{}']\n",
        "a".repeat(129)
    );
    let over_128_utf8 = format!(
        "[commit]\nversion=1\nignore-prefixes=['{}a']\n",
        "é".repeat(64)
    );
    for (bad, expected_index) in [
        ("[commit]\nversion=1\nignore-prefixes=['']\n", 0),
        (
            "[commit]\nversion=1\nignore-prefixes=['Bump ', 'Bump ']\n",
            1,
        ),
        ("[commit]\nversion=1\nignore-prefixes=[123]\n", 0),
        ("[commit]\nversion=1\nignore-prefixes=[\"a\\nb\"]\n", 0),
        ("[commit]\nversion=1\nignore-prefixes=[\"a\\rb\"]\n", 0),
        ("[commit]\nversion=1\nignore-prefixes=[\"a\\tb\"]\n", 0),
        ("[commit]\nversion=1\nignore-prefixes=[\"a\\u0000b\"]\n", 0),
        ("[commit]\nversion=1\nignore-prefixes=[\"a\\u007fb\"]\n", 0),
        (over_128_ascii.as_str(), 0),
        (over_128_utf8.as_str(), 0),
    ] {
        let r = prepare_policy(Some(bad)).unwrap_err();
        assert_eq!(r.status, Status::Error, "{bad}");
        assert_eq!(r.diagnostics[0].code, "config.value.invalid", "{bad}");
        assert_eq!(
            r.diagnostics[0].field,
            Some(vec![
                Field::Key("commit".into()),
                Field::Key("ignore-prefixes".into()),
                Field::Index(expected_index),
            ]),
            "{bad}"
        );
        assert!(r.diagnostics[0].span.is_some(), "{bad}");
    }

    // Exact boundary values are accepted: 64 entries and 128 bytes (ASCII and UTF-8).
    let at_64 = format!(
        "[commit]\nversion=1\nignore-prefixes=[{}]\n",
        (0..64)
            .map(|i| format!("'p{i}'"))
            .collect::<Vec<_>>()
            .join(",")
    );
    let p64 = prepare_policy(Some(&at_64)).unwrap();
    assert_eq!(check_message("p63: anything", &p64).reason, Some("prefix"));

    let ascii_128 = "a".repeat(128);
    let utf8_128 = "é".repeat(64);
    assert_eq!(utf8_128.len(), 128);
    let at_128 = format!("[commit]\nversion=1\nignore-prefixes=['{ascii_128}', '{utf8_128}']\n");
    let p128 = prepare_policy(Some(&at_128)).unwrap();
    assert_eq!(
        check_message(&format!("{ascii_128} tail"), &p128).reason,
        Some("prefix")
    );
    assert_eq!(
        check_message(&format!("{utf8_128} tail"), &p128).reason,
        Some("prefix")
    );
}
