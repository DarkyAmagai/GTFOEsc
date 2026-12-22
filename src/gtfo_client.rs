//! Downloads the GTFOBins JSON API and turns it into types.

use std::collections::BTreeMap;
use std::time::Duration;

use anyhow::{Context as _, bail, ensure};
use gtfoesc_logic::fits;
use reqwest::Url;
use reqwest::redirect::Policy;
use serde::Deserialize;

pub const BASE_URL: &str = "https://gtfobins.org";

/// The API is about 200 kB. With this limit, an endless response cannot eat all the memory.
const MAX_SIZE: usize = 16 * 1024 * 1024;

#[derive(Debug, Deserialize)]
pub struct Dataset {
    pub functions: BTreeMap<String, FunctionDef>,
    pub contexts: BTreeMap<String, ContextDef>,
    pub executables: BTreeMap<String, Executable>,
}

#[derive(Debug, Deserialize)]
pub struct FunctionDef {
    pub label: String,
    pub description: String,
    #[serde(default)]
    pub mitre: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct ContextDef {
    pub label: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub extra: serde_json::Value,
}

/// An executable that is only an alias of another one has no `functions`.
#[derive(Debug, Deserialize)]
pub struct Executable {
    #[serde(default)]
    pub functions: BTreeMap<String, Vec<Entry>>,
    pub alias: Option<String>,
    pub comment: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct Entry {
    /// Can be missing if every context brings its own.
    pub code: Option<String>,
    pub comment: Option<String>,
    pub version: Option<String>,
    /// In the `inherit` function, the executable whose functions become available.
    pub from: Option<String>,
    pub contexts: BTreeMap<String, Option<Context>>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Context {
    pub code: Option<String>,
    pub comment: Option<String>,
    /// In `capabilities`, the ones that are needed.
    #[serde(default)]
    pub list: Vec<String>,
    /// In `suid`, whether the executable runs commands through the system shell.
    pub shell: Option<bool>,
}

impl Dataset {
    pub fn parse(json: &[u8]) -> anyhow::Result<Self> {
        let dataset: Self =
            serde_json::from_slice(json).context("the data does not look like GTFOBins")?;
        ensure!(
            !dataset.executables.is_empty(),
            "the data has no executables"
        );
        Ok(dataset)
    }
}

/// Checks the address given by the user. Without TLS, anyone on the network could change the
/// commands, so `http` is only accepted for this same machine.
pub fn parse_url(text: &str) -> anyhow::Result<Url> {
    let url: Url = text.parse()?;
    ensure!(
        url.scheme() == "https" || (is_local(&url) && url.scheme() == "http"),
        "it does not use https"
    );
    ensure!(
        url.username().is_empty() && url.password().is_none(),
        "it cannot include a username or password"
    );
    Ok(url)
}

fn is_local(url: &Url) -> bool {
    matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
}

pub struct Client {
    client: reqwest::Client,
    base_url: Url,
}

impl Client {
    pub fn new(base_url: &Url) -> anyhow::Result<Self> {
        let mut builder = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .user_agent(concat!("GTFOEsc/", env!("CARGO_PKG_VERSION")));
        builder = if is_local(base_url) {
            // Local stays local: neither a proxy nor a redirect can take it out without TLS.
            builder.no_proxy().redirect(Policy::none())
        } else {
            builder.https_only(true)
        };
        let client = builder.build().context("could not set up the connection")?;

        Ok(Self {
            client,
            base_url: base_url.clone(),
        })
    }

    /// The `api.json` exactly as it arrives, not checked yet.
    pub async fn download(&self) -> anyhow::Result<Vec<u8>> {
        let mut url = self.base_url.clone();
        url.path_segments_mut()
            .map_err(|()| anyhow::anyhow!("{} cannot be used as a base address", self.base_url))?
            .pop_if_empty()
            .push("api.json");

        let mut response = self
            .client
            .get(url.clone())
            .send()
            .await?
            .error_for_status()?;
        let status = response.status();
        ensure!(status.is_success(), "{url} answered {status}");

        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            if !fits(body.len(), chunk.len(), MAX_SIZE) {
                bail!("{url} sent more than {MAX_SIZE} bytes");
            }
            body.extend_from_slice(&chunk);
        }
        Ok(body)
    }
}
