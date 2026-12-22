//! Descarga la API JSON de GTFOBins y la convierte en tipos.

use std::collections::BTreeMap;
use std::time::Duration;

use anyhow::{Context as _, bail, ensure};
use gtfoesc_nucleo::cabe;
use reqwest::Url;
use reqwest::redirect::Policy;
use serde::Deserialize;

pub const BASE_URL: &str = "https://gtfobins.org";

/// La API pesa unos 200 kB. Con este tope, una respuesta sin fin no se come la memoria.
const TAMANO_MAXIMO: usize = 16 * 1024 * 1024;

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

/// Un ejecutable que solo es alias de otro no trae `functions`.
#[derive(Debug, Deserialize)]
pub struct Executable {
    #[serde(default)]
    pub functions: BTreeMap<String, Vec<Entry>>,
    pub alias: Option<String>,
    pub comment: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct Entry {
    /// Puede faltar si cada contexto trae el suyo.
    pub code: Option<String>,
    pub comment: Option<String>,
    pub version: Option<String>,
    /// En la función `inherit`, el ejecutable cuyas funciones quedan al alcance.
    pub from: Option<String>,
    pub contexts: BTreeMap<String, Option<Context>>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Context {
    pub code: Option<String>,
    pub comment: Option<String>,
    /// En `capabilities`, las que hacen falta.
    #[serde(default)]
    pub list: Vec<String>,
    /// En `suid`, si el ejecutable corre los comandos con la shell del sistema.
    pub shell: Option<bool>,
}

impl Dataset {
    pub fn leer(json: &[u8]) -> anyhow::Result<Self> {
        let datos: Self =
            serde_json::from_slice(json).context("los datos no tienen la forma de GTFOBins")?;
        ensure!(
            !datos.executables.is_empty(),
            "los datos no traen ningún ejecutable"
        );
        Ok(datos)
    }
}

/// Revisa la dirección que da la persona. Sin TLS, cualquiera en la red podría cambiar los
/// comandos, así que `http` solo se acepta para esta misma máquina.
pub fn leer_url(texto: &str) -> anyhow::Result<Url> {
    let url: Url = texto.parse()?;
    ensure!(
        url.scheme() == "https" || (es_local(&url) && url.scheme() == "http"),
        "no usa https"
    );
    ensure!(
        url.username().is_empty() && url.password().is_none(),
        "no puede llevar usuario ni contraseña"
    );
    Ok(url)
}

fn es_local(url: &Url) -> bool {
    matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
}

pub struct Client {
    client: reqwest::Client,
    base_url: Url,
}

impl Client {
    pub fn new(base_url: &Url) -> anyhow::Result<Self> {
        let mut opciones = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .user_agent(concat!("GTFOEsc/", env!("CARGO_PKG_VERSION")));
        opciones = if es_local(base_url) {
            // Que lo local se quede aquí: ni un proxy ni una redirección lo sacan sin TLS.
            opciones.no_proxy().redirect(Policy::none())
        } else {
            opciones.https_only(true)
        };
        let client = opciones.build().context("no pude preparar la conexión")?;

        Ok(Self {
            client,
            base_url: base_url.clone(),
        })
    }

    /// El `api.json` tal como llega, todavía sin revisar.
    pub async fn descargar(&self) -> anyhow::Result<Vec<u8>> {
        let mut url = self.base_url.clone();
        url.path_segments_mut()
            .map_err(|()| anyhow::anyhow!("{} no sirve como dirección base", self.base_url))?
            .pop_if_empty()
            .push("api.json");

        let mut respuesta = self
            .client
            .get(url.clone())
            .send()
            .await?
            .error_for_status()?;
        let estado = respuesta.status();
        ensure!(estado.is_success(), "{url} respondió {estado}");

        let mut cuerpo = Vec::new();
        while let Some(trozo) = respuesta.chunk().await? {
            if !cabe(cuerpo.len(), trozo.len(), TAMANO_MAXIMO) {
                bail!("{url} mandó más de {TAMANO_MAXIMO} bytes");
            }
            cuerpo.extend_from_slice(&trozo);
        }
        Ok(cuerpo)
    }
}
