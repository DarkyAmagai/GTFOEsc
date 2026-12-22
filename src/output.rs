//! What is shown in the terminal.
//!
//! The data comes from the internet, so all text goes through `sanitize` before it is written: an
//! escape code inside a command could hide part of what is about to be copied.

use std::io::{self, Write};

use anstyle::Style;
use gtfoesc_logic::{is_visible, sanitize};
use serde::Serialize;

use crate::gtfo_client::{BASE_URL, Dataset};
use crate::query::{Example, Report, Usage};

const TITLE: Style = Style::new().bold();
const DIM: Style = Style::new().dimmed();

/// A warning for the user. It goes to stderr so it does not mix with the answer.
pub fn warn(text: &str) {
    // If not even a warning can be written, there is nothing else to do.
    let _ = writeln!(anstream::stderr(), "warning: {}", clean(text));
}

pub fn clean(text: &str) -> String {
    sanitize(&text.to_string())
}

/// For names: one with a line break must not look like two.
fn inline(text: &str) -> String {
    clean(text).replace(['\n', '\t'], " ")
}

/// JSON that is safe to view in a terminal and loses nothing: what is not visible goes as `\uXXXX`.
pub fn json(w: &mut impl Write, value: &impl Serialize) -> io::Result<()> {
    let text = serde_json::to_string_pretty(value)?;
    for c in text.chars() {
        if is_visible(c) {
            write!(w, "{c}")?;
        } else {
            // Everything that is not visible fits in four digits.
            write!(w, "\\u{:04x}", u32::from(c))?;
        }
    }
    writeln!(w)
}

pub fn report(w: &mut impl Write, report: &Report) -> io::Result<()> {
    write!(w, "{TITLE}{}{TITLE:#}", inline(&report.executable))?;
    if let Some(target) = &report.alias_of {
        write!(w, " is an alias of {TITLE}{}{TITLE:#}", inline(target))?;
    }
    writeln!(w)?;
    if let Some(c) = &report.comment {
        paragraph(w, "", c)?;
    }
    for function in &report.functions {
        writeln!(
            w,
            "\n{TITLE}{}{TITLE:#} {DIM}({}){DIM:#}",
            inline(&function.label),
            inline(&function.name)
        )?;
        for (i, e) in function.examples.iter().enumerate() {
            if i > 0 {
                writeln!(w)?;
            }
            example(w, e)?;
        }
    }
    let target = report.alias_of.as_ref().unwrap_or(&report.executable);
    writeln!(
        w,
        "\n{DIM}More details: {BASE_URL}/gtfobins/{}/{DIM:#}",
        inline(target)
    )
}

fn example(w: &mut impl Write, e: &Example) -> io::Result<()> {
    if let Some(c) = &e.comment {
        paragraph(w, "  ", c)?;
    }
    if let Some(v) = &e.version {
        paragraph(w, "  ", &format!("Requires: {v}"))?;
    }
    if let Some(other) = &e.inherits_from {
        paragraph(
            w,
            "  ",
            &format!("Gives access to what `{other}` can do: gtfoesc show {other}"),
        )?;
    }
    // Many contexts share the same command, so it is written only once.
    let same = |a: &Usage, b: &Usage| {
        a.command == b.command
            && a.comment == b.comment
            && a.capabilities == b.capabilities
            && a.note == b.note
    };
    for group in e.usages.chunk_by(same) {
        let Some(usage) = group.first() else { continue };
        let contexts: Vec<&str> = group.iter().map(|u| u.context.as_str()).collect();
        write!(w, "  [{}]", inline(&contexts.join(", ")))?;
        if !usage.capabilities.is_empty() {
            write!(w, " with {}", inline(&usage.capabilities.join(", ")))?;
        }
        writeln!(w)?;
        for note in usage.comment.iter().chain(&usage.note) {
            paragraph(w, "    ", note)?;
        }
        match &usage.command {
            Some(command) => {
                for line in clean(command).lines() {
                    writeln!(w, "    {line}")?;
                }
            }
            None => writeln!(w, "    {DIM}GTFOBins has no command for this.{DIM:#}")?,
        }
    }
    Ok(())
}

fn paragraph(w: &mut impl Write, indent: &str, text: &str) -> io::Result<()> {
    for line in clean(text).lines() {
        writeln!(w, "{indent}{DIM}{line}{DIM:#}")?;
    }
    Ok(())
}

pub fn list(w: &mut impl Write, names: &[&str]) -> io::Result<()> {
    for name in names {
        writeln!(w, "{}", inline(name))?;
    }
    Ok(())
}

pub fn catalog(w: &mut impl Write, dataset: &Dataset) -> io::Result<()> {
    writeln!(w, "{TITLE}Contexts{TITLE:#} (-c)")?;
    for (name, c) in &dataset.contexts {
        writeln!(
            w,
            "\n  {TITLE}{}{TITLE:#}: {}",
            inline(name),
            inline(&c.label)
        )?;
        paragraph(w, "    ", &c.description)?;
    }
    writeln!(w, "\n{TITLE}Functions{TITLE:#} (-f)")?;
    for (name, f) in &dataset.functions {
        write!(
            w,
            "\n  {TITLE}{}{TITLE:#}: {}",
            inline(name),
            inline(&f.label)
        )?;
        if !f.mitre.is_empty() {
            write!(w, " {DIM}ATT&CK {}{DIM:#}", inline(&f.mitre.join(", ")))?;
        }
        writeln!(w)?;
        paragraph(w, "    ", &f.description)?;
    }
    Ok(())
}
