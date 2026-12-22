//! La copia local de los datos, para no descargarlos en cada consulta y poder trabajar sin red.

use std::io::{ErrorKind, Write as _};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::Context as _;
use etcetera::BaseStrategy as _;
use gtfoesc_nucleo::vigente;
use reqwest::Url;

use crate::gtfo_client::BASE_URL;

const UN_DIA: u64 = 24 * 60 * 60;
const VIGENCIA: u64 = 7 * UN_DIA;

pub struct Copia {
    ruta: PathBuf,
}

pub struct Guardada {
    pub json: Vec<u8>,
    segundos: u64,
}

impl Copia {
    /// Cada dirección tiene su propia copia, para que un espejo no se confunda con GTFOBins.
    pub fn de(base_url: &Url) -> anyhow::Result<Self> {
        let carpeta = etcetera::choose_base_strategy()
            .context("no encontré tu carpeta personal")?
            .cache_dir()
            .join("gtfoesc");
        let archivo = if base_url.as_str().trim_end_matches('/') == BASE_URL {
            "api.json".to_string()
        } else {
            let mut archivo = String::from("api-");
            for b in base_url.as_str().bytes() {
                if b.is_ascii_alphanumeric() {
                    archivo.push(b.into());
                } else {
                    archivo += &format!("_{b:02x}");
                }
            }
            archivo + ".json"
        };
        Ok(Self {
            ruta: carpeta.join(archivo),
        })
    }

    pub fn ruta(&self) -> &Path {
        &self.ruta
    }

    /// `None` si todavía no hay copia.
    pub fn leer(&self) -> anyhow::Result<Option<Guardada>> {
        let json = match std::fs::read(&self.ruta) {
            Ok(json) => json,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => {
                return Err(e).with_context(|| format!("no pude leer {}", self.ruta.display()));
            }
        };
        let segundos = en_segundos(std::fs::metadata(&self.ruta)?.modified()?);
        Ok(Some(Guardada { json, segundos }))
    }

    /// Escribe en un archivo aparte y lo cambia de golpe: nunca queda una copia a medias.
    pub fn guardar(&self, json: &[u8]) -> anyhow::Result<()> {
        let carpeta = self
            .ruta
            .parent()
            .context("la copia no tiene carpeta donde guardarse")?;
        std::fs::create_dir_all(carpeta)?;
        let mut temporal = tempfile::NamedTempFile::new_in(carpeta)?;
        temporal.write_all(json)?;
        temporal.persist(&self.ruta)?;
        Ok(())
    }
}

impl Guardada {
    pub fn vigente(&self) -> bool {
        vigente(self.segundos, en_segundos(SystemTime::now()), VIGENCIA)
    }

    pub fn dias(&self) -> u64 {
        en_segundos(SystemTime::now()).saturating_sub(self.segundos) / UN_DIA
    }
}

fn en_segundos(momento: SystemTime) -> u64 {
    momento
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
