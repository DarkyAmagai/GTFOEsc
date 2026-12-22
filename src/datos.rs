//! De dónde salen los datos: un archivo, la copia local o la red.

use std::path::Path;

use anyhow::{Context as _, bail};
use reqwest::Url;

use crate::copia::{Copia, Guardada};
use crate::gtfo_client::{Client, Dataset};
use crate::salida::avisar;

pub enum Origen<'a> {
    Archivo(&'a Path),
    /// Solo la copia local, sin importar su edad.
    SinRed(&'a Url),
    /// La copia local si es reciente, y si no la red.
    Normal(&'a Url),
    /// La red, sin mirar la copia.
    Red(&'a Url),
}

pub async fn obtener(origen: Origen<'_>) -> anyhow::Result<Dataset> {
    match origen {
        Origen::Archivo(ruta) => std::fs::read(ruta)
            .map_err(anyhow::Error::from)
            .and_then(|json| Dataset::leer(&json))
            .with_context(|| format!("no pude usar {}", ruta.display())),
        Origen::SinRed(url) => match Copia::de(url)?.leer()? {
            Some(guardada) => Dataset::leer(&guardada.json).context("la copia local está dañada"),
            None => bail!("todavía no hay copia local; corre `gtfoesc actualizar` con red"),
        },
        Origen::Red(url) => descargar(url).await,
        Origen::Normal(url) => {
            let copia = Copia::de(url)?;
            let guardada = copia.leer().unwrap_or_else(|e| {
                avisar(&format!("{e:#}"));
                None
            });
            if let Some(datos) = guardada.as_ref().filter(|g| g.vigente()).and_then(usar) {
                return Ok(datos);
            }
            match descargar(url).await {
                Ok(datos) => Ok(datos),
                Err(e) => {
                    let Some((guardada, datos)) =
                        guardada.as_ref().and_then(|g| Some((g, usar(g)?)))
                    else {
                        return Err(e);
                    };
                    avisar(&format!(
                        "{e:#}. Uso la copia local, de hace {} días",
                        guardada.dias()
                    ));
                    Ok(datos)
                }
            }
        }
    }
}

fn usar(guardada: &Guardada) -> Option<Dataset> {
    Dataset::leer(&guardada.json)
        .inspect_err(|e| avisar(&format!("no uso la copia local: {e:#}")))
        .ok()
}

/// Descarga, revisa y solo entonces reemplaza la copia local.
async fn descargar(url: &Url) -> anyhow::Result<Dataset> {
    let json = Client::new(url)?
        .descargar()
        .await
        .context("no pude descargar los datos")?;
    let datos = Dataset::leer(&json)?;
    let copia = Copia::de(url)?;
    if let Err(e) = copia.guardar(&json) {
        avisar(&format!(
            "no pude guardar la copia en {}: {e:#}",
            copia.ruta().display()
        ));
    }
    Ok(datos)
}
