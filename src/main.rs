mod consulta;
mod copia;
mod datos;
mod gtfo_client;
mod salida;

use std::io::{self, BufWriter, ErrorKind, Write as _};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};
use reqwest::Url;

use consulta::{Filtro, Indice};
use datos::Origen;

/// Consulta GTFOBins desde la terminal: qué permite hacer un ejecutable y en qué contexto.
///
/// Úsalo solo en laboratorios, CTF y sistemas donde tengas permiso.
///
/// Sale con 0 si encontró algo, 1 si no hay resultados y 2 si algo falló.
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    orden: Orden,
    #[command(flatten)]
    fuente: Fuente,
}

#[derive(Args)]
struct Fuente {
    /// Usa este `api.json` en vez de la copia local o la red
    #[arg(long, global = true, value_name = "ARCHIVO", conflicts_with_all = ["sin_red", "url"])]
    datos: Option<PathBuf>,
    /// Usa solo la copia local, aunque sea vieja
    #[arg(long, global = true)]
    sin_red: bool,
    /// Sitio de donde se descarga, por ejemplo una copia de GTFOBins en tu máquina
    #[arg(long, global = true, default_value = gtfo_client::BASE_URL, value_parser = gtfo_client::leer_url)]
    url: Url,
}

#[derive(Subcommand)]
enum Orden {
    /// Muestra qué se puede hacer con un ejecutable
    Ver {
        ejecutable: String,
        #[command(flatten)]
        filtros: Filtros,
        /// Tu archivo, en lugar de `/path/to/input-file`. Se pone tal cual, sin comillas
        #[arg(short, long, value_name = "RUTA")]
        archivo: Option<String>,
        /// Responde en JSON
        #[arg(long)]
        json: bool,
    },
    /// Lista los ejecutables, uno por línea
    Lista {
        #[command(flatten)]
        filtros: Filtros,
        /// Responde en JSON
        #[arg(long)]
        json: bool,
    },
    /// Explica los contextos y las funciones que se pueden usar como filtro
    Catalogo,
    /// Descarga los datos otra vez y reemplaza la copia local
    Actualizar,
}

#[derive(Args)]
struct Filtros {
    /// Solo lo que sirve en este contexto: sudo, suid, capabilities o unprivileged
    #[arg(short, long)]
    contexto: Option<String>,
    /// Solo esta función, por ejemplo shell o file-read
    #[arg(short, long)]
    funcion: Option<String>,
}

impl Filtros {
    fn con_archivo(self, archivo: Option<String>) -> Filtro {
        Filtro {
            contexto: self.contexto,
            funcion: self.funcion,
            archivo,
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    match correr(Cli::parse()).await {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        // Quien leía la salida ya no la quiere, como en `gtfoesc lista | head`.
        Err(e) if es_tuberia_cerrada(&e) => ExitCode::SUCCESS,
        Err(e) => {
            let texto = salida::limpio(&format!("{e:#}"));
            let _ = writeln!(anstream::stderr(), "error: {texto}");
            ExitCode::from(2)
        }
    }
}

fn es_tuberia_cerrada(e: &anyhow::Error) -> bool {
    e.downcast_ref::<io::Error>()
        .is_some_and(|e| e.kind() == ErrorKind::BrokenPipe)
}

/// `false` si no hubo resultados.
async fn correr(Cli { orden, fuente }: Cli) -> anyhow::Result<bool> {
    let origen = match (&fuente.datos, fuente.sin_red) {
        _ if matches!(orden, Orden::Actualizar) => {
            anyhow::ensure!(
                fuente.datos.is_none() && !fuente.sin_red,
                "`actualizar` necesita la red: quita --datos o --sin-red"
            );
            Origen::Red(&fuente.url)
        }
        (Some(ruta), _) => Origen::Archivo(ruta),
        (None, true) => Origen::SinRed(&fuente.url),
        (None, false) => Origen::Normal(&fuente.url),
    };
    let datos = datos::obtener(origen).await?;
    let indice = Indice::nuevo(&datos);
    let mut w = BufWriter::new(anstream::stdout().lock());

    let hubo = match orden {
        Orden::Ver {
            ejecutable,
            filtros,
            archivo,
            json,
        } => {
            let filtro = filtros.con_archivo(archivo);
            indice.revisar(&filtro)?;
            let Some(ficha) = indice.ficha(&ejecutable, &filtro)? else {
                let parecidos = indice.parecidos(&ejecutable);
                salida::avisar(&format!("GTFOBins no tiene `{ejecutable}`"));
                if !parecidos.is_empty() {
                    salida::avisar(&format!("se parecen: {}", parecidos.join(", ")));
                }
                return Ok(false);
            };
            let hubo = !ficha.funciones.is_empty();
            if json {
                salida::json(&mut w, &ficha)?;
            } else if hubo {
                salida::ficha(&mut w, &ficha)?;
            } else {
                salida::avisar(&format!("`{ejecutable}` no tiene nada con ese filtro"));
            }
            hubo
        }
        Orden::Lista { filtros, json } => {
            let filtro = filtros.con_archivo(None);
            indice.revisar(&filtro)?;
            let nombres = indice.lista(&filtro);
            if json {
                salida::json(&mut w, &nombres)?;
            } else {
                salida::lista(&mut w, &nombres)?;
            }
            !nombres.is_empty()
        }
        Orden::Catalogo => {
            salida::catalogo(&mut w, &datos)?;
            true
        }
        Orden::Actualizar => {
            writeln!(
                w,
                "Listo: {} ejecutables, {} funciones y {} contextos.",
                datos.executables.len(),
                datos.functions.len(),
                datos.contexts.len()
            )?;
            true
        }
    };
    w.flush()?;
    Ok(hubo)
}
