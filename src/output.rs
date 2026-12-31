use crate::{
    diagnostic::{Expansion, SourceLine, Span},
    fragment::{Annotations, Detail, Excerpt, SourceRange},
    grouping::Diagnostics,
};
use alloc::collections::BTreeSet;
use std::io::{self, Write};
fn detail(writer: &mut impl Write, info: &Detail) -> io::Result<()> {
    write!(writer, "<Detail")?;
    if let Some(code) = info.code.as_ref() {
        write!(writer, " code=\"{code}\"")?;
    }
    writeln!(writer, ">{}</Detail>", info.message)
}
fn open_range(
    writer: &mut impl Write,
    tag: &str,
    range: SourceRange,
    path: Option<&str>,
) -> io::Result<()> {
    write!(writer, "<{tag}")?;
    if let Some(name) = path {
        write!(writer, " path=\"{name}\"")?;
    }
    write!(
        writer,
        " start=\"{}:{}\" end=\"{}:{}\">",
        range.line_start, range.column_start, range.line_end, range.column_end
    )
}
fn line_number(start: usize, offset: usize) -> io::Result<usize> {
    start
        .checked_add(offset)
        .ok_or_else(|| io::Error::other("source line number overflow"))
}
fn plain_source(writer: &mut impl Write, text: &[SourceLine]) -> io::Result<()> {
    for line in text {
        writeln!(writer, "{}", line.text)?;
    }
    Ok(())
}
fn highlight_range(start: usize, text: &[SourceLine]) -> io::Result<Option<SourceRange>> {
    let Some((last, preceding)) = text.split_last() else {
        return Ok(None);
    };
    Ok(Some(SourceRange {
        line_start: start,
        column_start: text[0].highlight_start,
        line_end: line_number(start, preceding.len())?,
        column_end: last.highlight_end,
    }))
}
fn source(
    writer: &mut impl Write,
    text: &[SourceLine],
    highlight: Option<SourceRange>,
) -> io::Result<()> {
    let Some(range) = highlight else {
        return plain_source(writer, text);
    };
    open_range(writer, "Highlight", range, None)?;
    if text.len() == 1 {
        return writeln!(writer, "{}</Highlight>", text[0].text);
    }
    writeln!(writer)?;
    plain_source(writer, text)?;
    writeln!(writer, "</Highlight>")
}
fn location(writer: &mut impl Write, tag: &str, span: &Span) -> io::Result<()> {
    open_range(writer, tag, SourceRange::from(span), Some(&span.file_name))?;
    writeln!(writer)?;
    if tag == "CallSite" {
        for (offset, line) in span.text.iter().enumerate() {
            let number = line_number(span.line_start, offset)?;
            writeln!(writer, "<Line number=\"{number}\">{}</Line>", line.text)?;
        }
    } else {
        let highlight = highlight_range(span.line_start, &span.text)?;
        source(writer, &span.text, highlight)?;
    }
    expansion(writer, span.expansion.as_deref())?;
    writeln!(writer, "</{tag}>")
}
fn expansion(writer: &mut impl Write, source: Option<&Expansion>) -> io::Result<()> {
    if let Some(origin) = source {
        writeln!(writer, "<Expansion macro=\"{}\">", origin.macro_decl_name)?;
        location(writer, "CallSite", &origin.span)?;
        if let Some(definition) = origin.def_site_span.as_ref() {
            location(writer, "Definition", definition)?;
        }
        writeln!(writer, "</Expansion>")?;
    }
    Ok(())
}
fn snippet(
    writer: &mut impl Write,
    excerpt: &Excerpt,
    annotations: &Annotations,
    notes: &BTreeSet<Detail>,
) -> io::Result<()> {
    let highlight = highlight_range(excerpt.range.line_start, &excerpt.text)?
        .filter(|range| *range != excerpt.range);
    let mut details = annotations.details.difference(notes).peekable();
    open_range(writer, "Snippet", excerpt.range, None)?;
    if excerpt.text.len() == 1
        && highlight.is_none()
        && annotations.labels.is_empty()
        && details.peek().is_none()
        && excerpt.expansion.is_none()
    {
        return writeln!(writer, "{}</Snippet>", excerpt.text[0].text);
    }
    writeln!(writer)?;
    source(writer, &excerpt.text, highlight)?;
    for label in &annotations.labels {
        writeln!(writer, "<Label>{label}</Label>")?;
    }
    for info in details {
        detail(writer, info)?;
    }
    expansion(writer, excerpt.expansion.as_deref())?;
    writeln!(writer, "</Snippet>")
}
pub fn write<W>(diagnostics: &Diagnostics, writer: &mut W) -> io::Result<()>
where
    W: Write,
{
    for (severity, problems) in &diagnostics.0 {
        let tag = if severity.tag == "Other" {
            severity.level.as_str()
        } else {
            severity.tag
        };
        writeln!(writer, "<{tag}>")?;
        for (issue, problem) in problems {
            let code = issue.code.as_deref().unwrap_or("Issue");
            let issue_tag = code.strip_prefix("clippy::").unwrap_or(code);
            writeln!(writer, "<{issue_tag}>")?;
            writeln!(writer, "<Message>{}</Message>", issue.message)?;
            for note in &problem.notes {
                detail(writer, note)?;
            }
            for (path, snippets) in &problem.files {
                writeln!(writer, "<{path}>")?;
                for (excerpt, annotations) in snippets {
                    snippet(writer, excerpt, annotations, &problem.notes)?;
                }
                writeln!(writer, "</{path}>")?;
            }
            writeln!(writer, "</{issue_tag}>")?;
        }
        writeln!(writer, "</{tag}>")?;
    }
    Ok(())
}
