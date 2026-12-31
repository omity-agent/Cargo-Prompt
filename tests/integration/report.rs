use cargo_prompt::{BuildStatus, format};
fn render(input: &str) -> String {
    let mut bytes = Vec::new();
    format(input.as_bytes(), &mut bytes).unwrap();
    String::from_utf8(bytes).unwrap()
}
#[test]
fn groups_diagnostics_without_losing_local_context() {
    let output = render(&include_str!("diagnostic-records.jsonl").repeat(2));
    assert_eq!(output.matches("<Warning>").count(), 1);
    assert_eq!(output.matches("<example>").count(), 1);
    assert_eq!(output.matches("</example>").count(), 1);
    assert_eq!(output.matches("<Snippet ").count(), 4);
    assert_eq!(output.matches("<src/").count(), 3);
    assert!(output.contains("<Message>use <T> & \"value\"</Message>"));
    assert!(output.contains(concat!(
        "<Snippet start=\"1:3\" end=\"1:8\">\n",
        "  let value = \"<T>&\";\n",
        "<Label>"
    )));
    assert!(output.contains(include_str!("expanded-snippet.xml")));
    assert!(output.contains(concat!(
        "<Snippet start=\"12:1\" end=\"14:5\">\n",
        "<Highlight start=\"12:1\" end=\"13:5\">\n",
        "drop(\n    value);\n</Highlight>\n",
        "</Snippet>"
    )));
    assert_eq!(output.matches("<Highlight ").count(), 3);
    assert_eq!(output.matches("<Label>secondary</Label>").count(), 1);
    let beta = output.split("<src/beta.rs>").nth(1).unwrap();
    let beta_end = beta.split("</src/beta.rs>").next().unwrap();
    assert!(beta_end.contains(concat!(
        "<Snippet start=\"2:1\" end=\"2:5\">\n",
        "<Highlight start=\"2:2\" end=\"2:5\">drop(value);</Highlight>"
    )));
    for detail in ["replace <value>", "local explanation"] {
        let tag = format!("<Detail>{detail}</Detail>");
        assert_eq!(beta_end.matches(&tag).count(), 1);
    }
    let general = "<Detail>general <T> & explanation</Detail>";
    assert_eq!(output.matches(general).count(), 1);
    assert!(!beta_end.contains("drop(&value)"));
}
#[test]
fn handles_non_diagnostics_and_rejects_invalid_json() {
    let mut output = Vec::new();
    for (success, status) in [(true, BuildStatus::Succeeded), (false, BuildStatus::Failed)] {
        let event = format!(r#"{{"reason":"build-finished","success":{success}}}"#);
        assert_eq!(format(event.as_bytes(), &mut output).unwrap(), status);
    }
    assert_eq!(output.as_slice(), b"");
    let _error = format(b"{invalid}\n".as_slice(), &mut output).unwrap_err();
}
#[test]
fn filters_boilerplate_while_preserving_sources_and_descendants() {
    let output = render(include_str!("boilerplate.jsonl"));
    assert_eq!(
        output
            .lines()
            .filter(|line| line.starts_with("<Detail") || line.starts_with("<Message>"))
            .collect::<Vec<_>>(),
        [
            "<Message>mismatched types</Message>",
            "<Detail>consider using `--verbose` to print the full type name to the console</Detail>",
            "<Message>keep the primary warning</Message>",
            "<Detail>`#[warn(clippy::sample)]` on by default</Detail>",
            "<Detail>`a` implied by `b` but keep this context</Detail>",
            "<Detail>useful nested detail</Detail>",
            "<Message>useful standalone detail</Message>",
        ],
    );
    assert!(output.contains("let guide = \"for further information visit"));
    assert!(output.contains("<Label>`label` implied by `source`</Label>"));
    assert!(output.contains("<src/hint.rs>"));
}
#[test]
fn keeps_errors_and_notes_without_replacement_output() {
    let output = render(include_str!("protected.jsonl"));
    assert!(output.contains("<Message>`a` implied by `b`</Message>"));
    assert!(output.contains("<Message>try</Message>"));
    assert!(output.contains("<Detail code=\"custom\">try</Detail>"));
    assert!(output.contains("<Detail>retained explanation</Detail>"));
    assert!(!output.contains("<Detail>try</Detail>"));
    assert!(!output.contains("<Replacement"));
    assert!(output.contains("<Message>1 warning emitted</Message>"));
    assert!(output.contains("<Message>5 warnings emitted</Message>"));
    assert!(output.contains(r#"<Snippet start="8:5" end="8:9">    log();</Snippet>"#));
}
