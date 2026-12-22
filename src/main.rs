mod cache;
mod gtfo_client;
mod output;
mod query;
mod source;

use std::io::{self, BufWriter, ErrorKind, Write as _};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};
use reqwest::Url;

use query::{Filter, Index};
use source::Source;

/// Look up GTFOBins from the terminal: what an executable can do, and in which context.
///
/// Use it only in labs, CTFs and on systems you have permission to test.
///
/// Exits with 0 if it found something, 1 if there are no results and 2 if something failed.
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
    #[command(flatten)]
    source: SourceArgs,
}

#[derive(Args)]
struct SourceArgs {
    /// Use this `api.json` instead of the local copy or the network
    #[arg(long, global = true, value_name = "FILE", conflicts_with_all = ["offline", "url"])]
    data: Option<PathBuf>,
    /// Use only the local copy, even if it is old
    #[arg(long, global = true)]
    offline: bool,
    /// Site to download from, for example a copy of GTFOBins on your machine
    #[arg(long, global = true, default_value = gtfo_client::BASE_URL, value_parser = gtfo_client::parse_url)]
    url: Url,
}

#[derive(Subcommand)]
enum Command {
    /// Show what can be done with an executable
    Show {
        executable: String,
        #[command(flatten)]
        filters: FilterArgs,
        /// Your file, in place of `/path/to/input-file`. Inserted as is, without quoting
        #[arg(short, long, value_name = "PATH")]
        input: Option<String>,
        /// Answer in JSON
        #[arg(long)]
        json: bool,
    },
    /// List the executables, one per line
    List {
        #[command(flatten)]
        filters: FilterArgs,
        /// Answer in JSON
        #[arg(long)]
        json: bool,
    },
    /// Explain the contexts and functions that can be used as filters
    Catalog,
    /// Download the data again and replace the local copy
    Update,
}

#[derive(Args)]
struct FilterArgs {
    /// Only what works in this context: sudo, suid, capabilities or unprivileged
    #[arg(short, long)]
    context: Option<String>,
    /// Only this function, for example shell or file-read
    #[arg(short, long)]
    function: Option<String>,
}

impl FilterArgs {
    fn with_input(self, input: Option<String>) -> Filter {
        Filter {
            context: self.context,
            function: self.function,
            input,
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    match run(Cli::parse()).await {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        // Whoever was reading the output has had enough, as in `gtfoesc list | head`.
        Err(e) if is_broken_pipe(&e) => ExitCode::SUCCESS,
        Err(e) => {
            let text = output::clean(&format!("{e:#}"));
            let _ = writeln!(anstream::stderr(), "error: {text}");
            ExitCode::from(2)
        }
    }
}

fn is_broken_pipe(e: &anyhow::Error) -> bool {
    e.downcast_ref::<io::Error>()
        .is_some_and(|e| e.kind() == ErrorKind::BrokenPipe)
}

/// `false` if there were no results.
async fn run(Cli { command, source }: Cli) -> anyhow::Result<bool> {
    let origin = match (&source.data, source.offline) {
        _ if matches!(command, Command::Update) => {
            anyhow::ensure!(
                source.data.is_none() && !source.offline,
                "`update` needs the network: remove --data or --offline"
            );
            Source::Network(&source.url)
        }
        (Some(path), _) => Source::File(path),
        (None, true) => Source::Offline(&source.url),
        (None, false) => Source::Auto(&source.url),
    };
    let dataset = source::load(origin).await?;
    let index = Index::new(&dataset);
    let mut w = BufWriter::new(anstream::stdout().lock());

    let found = match command {
        Command::Show {
            executable,
            filters,
            input,
            json,
        } => {
            let filter = filters.with_input(input);
            index.check(&filter)?;
            let Some(report) = index.report(&executable, &filter)? else {
                let similar = index.similar(&executable);
                output::warn(&format!("GTFOBins does not have `{executable}`"));
                if !similar.is_empty() {
                    output::warn(&format!("similar names: {}", similar.join(", ")));
                }
                return Ok(false);
            };
            let found = !report.functions.is_empty();
            if json {
                output::json(&mut w, &report)?;
            } else if found {
                output::report(&mut w, &report)?;
            } else {
                output::warn(&format!("`{executable}` has nothing for that filter"));
            }
            found
        }
        Command::List { filters, json } => {
            let filter = filters.with_input(None);
            index.check(&filter)?;
            let names = index.list(&filter);
            if json {
                output::json(&mut w, &names)?;
            } else {
                output::list(&mut w, &names)?;
            }
            !names.is_empty()
        }
        Command::Catalog => {
            output::catalog(&mut w, &dataset)?;
            true
        }
        Command::Update => {
            writeln!(
                w,
                "Updated: {} executables, {} functions and {} contexts.",
                dataset.executables.len(),
                dataset.functions.len(),
                dataset.contexts.len()
            )?;
            true
        }
    };
    w.flush()?;
    Ok(found)
}
