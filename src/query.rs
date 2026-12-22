//! Hands the GTFOBins data to the proved logic and builds the answer.
//!
//! This file is not proved: it is the thin layer that joins the serde types with the logic.

use anyhow::{Context as _, bail};
use gtfoesc_logic as logic;
use serde::Serialize;

use crate::gtfo_client::{Dataset, Entry, Executable};

const PLACEHOLDER: &str = "/path/to/input-file";
/// From the least privileged to the most. Unknown ones go last.
const ORDER: [&str; 4] = ["unprivileged", "sudo", "suid", "capabilities"];

#[derive(Default)]
pub struct Filter {
    pub context: Option<String>,
    pub function: Option<String>,
    /// Goes in place of `/path/to/input-file`.
    pub input: Option<String>,
}

#[derive(Serialize)]
pub struct Report {
    pub executable: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alias_of: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
    pub functions: Vec<Function>,
}

#[derive(Serialize)]
pub struct Function {
    pub name: String,
    pub label: String,
    pub examples: Vec<Example>,
}

#[derive(Serialize)]
pub struct Example {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inherits_from: Option<String>,
    pub usages: Vec<Usage>,
}

#[derive(Serialize)]
pub struct Usage {
    pub context: String,
    /// `None` if GTFOBins has no command for this context.
    pub command: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub capabilities: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

pub struct Index<'a> {
    dataset: &'a Dataset,
    /// One row per executable, for `find` and `resolve`.
    table: Vec<logic::Executable>,
}

impl<'a> Index<'a> {
    pub fn new(dataset: &'a Dataset) -> Self {
        let table = dataset
            .executables
            .iter()
            .map(|(name, e)| logic::Executable {
                name: name.clone(),
                alias: e.alias.clone(),
            })
            .collect();
        Self { dataset, table }
    }

    /// Fails if the context or function does not exist, so it is not mistaken for "no results".
    pub fn check(&self, filter: &Filter) -> anyhow::Result<()> {
        if let Some(c) = &filter.context
            && !self.dataset.contexts.contains_key(c)
        {
            let valid: Vec<_> = self.dataset.contexts.keys().map(String::as_str).collect();
            bail!("there is no context `{c}`. Available: {}", valid.join(", "));
        }
        if let Some(f) = &filter.function
            && !self.dataset.functions.contains_key(f)
        {
            let valid: Vec<_> = self.dataset.functions.keys().map(String::as_str).collect();
            bail!(
                "there is no function `{f}`. Available: {}",
                valid.join(", ")
            );
        }
        Ok(())
    }

    /// `None` if GTFOBins does not have that executable.
    pub fn report(&self, name: &str, filter: &Filter) -> anyhow::Result<Option<Report>> {
        let name = name.to_string();
        let Some(position) = logic::find(&self.table, &name) else {
            return Ok(None);
        };
        let (target, executable) = self
            .target(position)
            .with_context(|| format!("`{name}` is an alias that leads to no executable"))?;
        let functions = executable
            .functions
            .iter()
            .filter(|(f, _)| filter.function.as_ref().is_none_or(|wanted| wanted == *f))
            .map(|(f, entries)| Function {
                name: f.clone(),
                label: self
                    .dataset
                    .functions
                    .get(f)
                    .map_or_else(|| f.clone(), |def| def.label.clone()),
                examples: self.examples(entries, filter),
            })
            .filter(|f| !f.examples.is_empty())
            .collect();
        Ok(Some(Report {
            alias_of: (*target != name).then(|| target.clone()),
            executable: name,
            comment: executable.comment.clone(),
            functions,
        }))
    }

    /// The executables that match the filter. An alias counts as the executable it leads to.
    pub fn list(&self, filter: &Filter) -> Vec<&str> {
        let matches = |executable: &Executable| {
            executable.functions.iter().any(|(f, entries)| {
                filter.function.as_ref().is_none_or(|wanted| wanted == f)
                    && match &filter.context {
                        None => !entries.is_empty(),
                        Some(c) => {
                            let entries = entries.iter().map(to_logic).collect();
                            !logic::filter(&entries, c).is_empty()
                        }
                    }
            })
        };
        self.table
            .iter()
            .enumerate()
            .filter(|(i, _)| self.target(*i).is_some_and(|(_, e)| matches(e)))
            .map(|(_, e)| e.name.as_str())
            .collect()
    }

    /// The names closest to `text`, in case it was a typo.
    pub fn similar(&self, text: &str) -> Vec<&str> {
        let mut similar: Vec<(f64, &str)> = self
            .table
            .iter()
            .map(|e| (strsim::jaro_winkler(text, &e.name), e.name.as_str()))
            .filter(|(score, _)| *score > 0.85)
            .collect();
        similar.sort_by(|a, b| b.0.total_cmp(&a.0));
        similar.into_iter().take(3).map(|(_, n)| n).collect()
    }

    /// Follows the aliases of the row at `position`.
    fn target(&self, position: usize) -> Option<(&String, &'a Executable)> {
        let name = &self.table.get(logic::resolve(&self.table, position)?)?.name;
        Some((name, self.dataset.executables.get(name)?))
    }

    fn examples(&self, entries: &[Entry], filter: &Filter) -> Vec<Example> {
        let for_logic: Vec<logic::Entry> = entries.iter().map(to_logic).collect();
        let chosen = match &filter.context {
            Some(c) => logic::filter(&for_logic, c),
            None => (0..entries.len()).collect(),
        };
        chosen
            .into_iter()
            .filter_map(|i| Some((entries.get(i)?, for_logic.get(i)?)))
            .map(|(original, entry)| Example {
                comment: original.comment.clone(),
                version: original.version.clone(),
                inherits_from: original.from.clone(),
                usages: self.usages(original, entry, filter),
            })
            .collect()
    }

    fn usages(&self, original: &Entry, entry: &logic::Entry, filter: &Filter) -> Vec<Usage> {
        let mut contexts: Vec<&String> = original
            .contexts
            .keys()
            .filter(|c| filter.context.as_ref().is_none_or(|wanted| wanted == *c))
            .collect();
        contexts.sort_by_key(|c| ORDER.iter().position(|o| o == c).unwrap_or(ORDER.len()));
        contexts
            .into_iter()
            .map(|context| {
                let command =
                    logic::command_for(entry, context).map(|command| match &filter.input {
                        Some(input) => logic::fill(command, &PLACEHOLDER.to_string(), input),
                        None => command.clone(),
                    });
                let own = original.contexts.get(context).and_then(Option::as_ref);
                Usage {
                    context: context.clone(),
                    command,
                    comment: own.and_then(|o| o.comment.clone()),
                    capabilities: own.map(|o| o.list.clone()).unwrap_or_default(),
                    note: own
                        .and_then(|o| o.shell)
                        .and_then(|shell| self.shell_note(context, shell)),
                }
            })
            .collect()
    }

    /// What GTFOBins warns about, depending on whether the executable uses the system shell.
    fn shell_note(&self, context: &str, shell: bool) -> Option<String> {
        let extra = &self.dataset.contexts.get(context)?.extra;
        let note = extra.get("shell")?.get(shell.to_string())?;
        note.as_str().map(str::to_string)
    }
}

fn to_logic(e: &Entry) -> logic::Entry {
    let contexts = e.contexts.iter().map(|(name, c)| logic::Context {
        name: name.clone(),
        code: c.as_ref().and_then(|c| c.code.clone()),
    });
    logic::Entry {
        code: e.code.clone(),
        contexts: contexts.collect(),
    }
}
