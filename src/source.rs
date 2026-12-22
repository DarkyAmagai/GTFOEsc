//! Where the data comes from: a file, the local copy or the network.

use std::path::Path;

use anyhow::{Context as _, bail};
use reqwest::Url;

use crate::cache::{Cache, Saved};
use crate::gtfo_client::{Client, Dataset};
use crate::output::warn;

pub enum Source<'a> {
    File(&'a Path),
    /// Only the local copy, however old it is.
    Offline(&'a Url),
    /// The local copy if it is recent, otherwise the network.
    Auto(&'a Url),
    /// The network, without looking at the local copy.
    Network(&'a Url),
}

pub async fn load(source: Source<'_>) -> anyhow::Result<Dataset> {
    match source {
        Source::File(path) => std::fs::read(path)
            .map_err(anyhow::Error::from)
            .and_then(|json| Dataset::parse(&json))
            .with_context(|| format!("could not use {}", path.display())),
        Source::Offline(url) => match Cache::for_url(url)?.read()? {
            Some(saved) => Dataset::parse(&saved.json).context("the local copy is damaged"),
            None => bail!("there is no local copy yet; run `gtfoesc update` while online"),
        },
        Source::Network(url) => download(url).await,
        Source::Auto(url) => {
            let saved = Cache::for_url(url)?.read().unwrap_or_else(|e| {
                warn(&format!("{e:#}"));
                None
            });
            if let Some(dataset) = saved
                .as_ref()
                .filter(|s| s.is_fresh())
                .and_then(parse_saved)
            {
                return Ok(dataset);
            }
            match download(url).await {
                Ok(dataset) => Ok(dataset),
                Err(e) => {
                    let Some((saved, dataset)) =
                        saved.as_ref().and_then(|s| Some((s, parse_saved(s)?)))
                    else {
                        return Err(e);
                    };
                    warn(&format!(
                        "{e:#}. Using the local copy instead (age in days: {})",
                        saved.age_in_days()
                    ));
                    Ok(dataset)
                }
            }
        }
    }
}

fn parse_saved(saved: &Saved) -> Option<Dataset> {
    Dataset::parse(&saved.json)
        .inspect_err(|e| warn(&format!("ignoring the local copy: {e:#}")))
        .ok()
}

/// Downloads, checks, and only then replaces the local copy.
async fn download(url: &Url) -> anyhow::Result<Dataset> {
    let json = Client::new(url)?
        .download()
        .await
        .context("could not download the data")?;
    let dataset = Dataset::parse(&json)?;
    let cache = Cache::for_url(url)?;
    if let Err(e) = cache.write(&json) {
        warn(&format!(
            "could not save the local copy to {}: {e:#}",
            cache.path().display()
        ));
    }
    Ok(dataset)
}
