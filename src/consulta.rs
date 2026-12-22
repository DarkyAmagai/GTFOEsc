//! Pasa los datos de GTFOBins al núcleo demostrado y arma la respuesta.
//!
//! Este archivo no está demostrado: es la parte delgada que une los tipos de serde con el núcleo.

use anyhow::{Context as _, bail};
use gtfoesc_nucleo::{
    Contexto, Ejecutable, Entrada, buscar, comando_para, filtrar, rellenar, resolver,
};
use serde::Serialize;

use crate::gtfo_client::{Dataset, Entry, Executable};

const ARCHIVO_DE_EJEMPLO: &str = "/path/to/input-file";
/// Del que menos privilegios pide al que más. Los que no conozca van después.
const ORDEN: [&str; 4] = ["unprivileged", "sudo", "suid", "capabilities"];

#[derive(Default)]
pub struct Filtro {
    pub contexto: Option<String>,
    pub funcion: Option<String>,
    /// Va en lugar de `/path/to/input-file`.
    pub archivo: Option<String>,
}

#[derive(Serialize)]
pub struct Ficha {
    pub ejecutable: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alias_de: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comentario: Option<String>,
    pub funciones: Vec<Funcion>,
}

#[derive(Serialize)]
pub struct Funcion {
    pub nombre: String,
    pub etiqueta: String,
    pub ejemplos: Vec<Ejemplo>,
}

#[derive(Serialize)]
pub struct Ejemplo {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comentario: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub abre: Option<String>,
    pub usos: Vec<Uso>,
}

#[derive(Serialize)]
pub struct Uso {
    pub contexto: String,
    /// `None` si GTFOBins no trae un comando para este contexto.
    pub comando: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comentario: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub capacidades: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nota: Option<String>,
}

pub struct Indice<'a> {
    datos: &'a Dataset,
    /// Un renglón por ejecutable, para `buscar` y `resolver`.
    tabla: Vec<Ejecutable>,
}

impl<'a> Indice<'a> {
    pub fn nuevo(datos: &'a Dataset) -> Self {
        let tabla = datos
            .executables
            .iter()
            .map(|(nombre, e)| Ejecutable {
                nombre: nombre.clone(),
                alias: e.alias.clone(),
            })
            .collect();
        Self { datos, tabla }
    }

    /// Falla si el contexto o la función no existen, para no confundirlo con "no hay resultados".
    pub fn revisar(&self, filtro: &Filtro) -> anyhow::Result<()> {
        if let Some(c) = &filtro.contexto
            && !self.datos.contexts.contains_key(c)
        {
            let validos: Vec<_> = self.datos.contexts.keys().map(String::as_str).collect();
            bail!(
                "no existe el contexto `{c}`. Los que hay: {}",
                validos.join(", ")
            );
        }
        if let Some(f) = &filtro.funcion
            && !self.datos.functions.contains_key(f)
        {
            let validas: Vec<_> = self.datos.functions.keys().map(String::as_str).collect();
            bail!(
                "no existe la función `{f}`. Las que hay: {}",
                validas.join(", ")
            );
        }
        Ok(())
    }

    /// `None` si GTFOBins no tiene ese ejecutable.
    pub fn ficha(&self, nombre: &str, filtro: &Filtro) -> anyhow::Result<Option<Ficha>> {
        let nombre = nombre.to_string();
        let Some(posicion) = buscar(&self.tabla, &nombre) else {
            return Ok(None);
        };
        let (real, ejecutable) = self
            .destino(posicion)
            .with_context(|| format!("`{nombre}` es un alias que no lleva a ningún ejecutable"))?;
        let funciones = ejecutable
            .functions
            .iter()
            .filter(|(f, _)| filtro.funcion.as_ref().is_none_or(|pedida| pedida == *f))
            .map(|(f, entradas)| Funcion {
                nombre: f.clone(),
                etiqueta: self
                    .datos
                    .functions
                    .get(f)
                    .map_or_else(|| f.clone(), |def| def.label.clone()),
                ejemplos: self.ejemplos(entradas, filtro),
            })
            .filter(|f| !f.ejemplos.is_empty())
            .collect();
        Ok(Some(Ficha {
            alias_de: (*real != nombre).then(|| real.clone()),
            ejecutable: nombre,
            comentario: ejecutable.comment.clone(),
            funciones,
        }))
    }

    /// Los ejecutables que cumplen el filtro. Un alias cuenta como el ejecutable al que lleva.
    pub fn lista(&self, filtro: &Filtro) -> Vec<&str> {
        let cumple = |ejecutable: &Executable| {
            ejecutable.functions.iter().any(|(f, entradas)| {
                filtro.funcion.as_ref().is_none_or(|pedida| pedida == f)
                    && match &filtro.contexto {
                        None => !entradas.is_empty(),
                        Some(c) => {
                            let entradas = entradas.iter().map(para_el_nucleo).collect();
                            !filtrar(&entradas, c).is_empty()
                        }
                    }
            })
        };
        self.tabla
            .iter()
            .enumerate()
            .filter(|(i, _)| self.destino(*i).is_some_and(|(_, e)| cumple(e)))
            .map(|(_, e)| e.nombre.as_str())
            .collect()
    }

    /// Los nombres más parecidos a `texto`, por si fue un error de dedo.
    pub fn parecidos(&self, texto: &str) -> Vec<&str> {
        let mut parecidos: Vec<(f64, &str)> = self
            .tabla
            .iter()
            .map(|e| (strsim::jaro_winkler(texto, &e.nombre), e.nombre.as_str()))
            .filter(|(parecido, _)| *parecido > 0.85)
            .collect();
        parecidos.sort_by(|a, b| b.0.total_cmp(&a.0));
        parecidos.into_iter().take(3).map(|(_, n)| n).collect()
    }

    /// Sigue los alias del renglón `posicion`.
    fn destino(&self, posicion: usize) -> Option<(&String, &'a Executable)> {
        let real = &self.tabla.get(resolver(&self.tabla, posicion)?)?.nombre;
        Some((real, self.datos.executables.get(real)?))
    }

    fn ejemplos(&self, entradas: &[Entry], filtro: &Filtro) -> Vec<Ejemplo> {
        let para_nucleo: Vec<Entrada> = entradas.iter().map(para_el_nucleo).collect();
        let elegidas = match &filtro.contexto {
            Some(c) => filtrar(&para_nucleo, c),
            None => (0..entradas.len()).collect(),
        };
        elegidas
            .into_iter()
            .filter_map(|i| Some((entradas.get(i)?, para_nucleo.get(i)?)))
            .map(|(original, entrada)| Ejemplo {
                comentario: original.comment.clone(),
                version: original.version.clone(),
                abre: original.from.clone(),
                usos: self.usos(original, entrada, filtro),
            })
            .collect()
    }

    fn usos(&self, original: &Entry, entrada: &Entrada, filtro: &Filtro) -> Vec<Uso> {
        let mut contextos: Vec<&String> = original
            .contexts
            .keys()
            .filter(|c| filtro.contexto.as_ref().is_none_or(|pedido| pedido == *c))
            .collect();
        contextos.sort_by_key(|c| ORDEN.iter().position(|o| o == c).unwrap_or(ORDEN.len()));
        contextos
            .into_iter()
            .map(|contexto| {
                let comando =
                    comando_para(entrada, contexto).map(|comando| match &filtro.archivo {
                        Some(archivo) => {
                            rellenar(comando, &ARCHIVO_DE_EJEMPLO.to_string(), archivo)
                        }
                        None => comando.clone(),
                    });
                let propio = original.contexts.get(contexto).and_then(Option::as_ref);
                Uso {
                    contexto: contexto.clone(),
                    comando,
                    comentario: propio.and_then(|p| p.comment.clone()),
                    capacidades: propio.map(|p| p.list.clone()).unwrap_or_default(),
                    nota: propio
                        .and_then(|p| p.shell)
                        .and_then(|shell| self.nota_de_shell(contexto, shell)),
                }
            })
            .collect()
    }

    /// Lo que GTFOBins advierte según si el ejecutable usa la shell del sistema.
    fn nota_de_shell(&self, contexto: &str, shell: bool) -> Option<String> {
        let extra = &self.datos.contexts.get(contexto)?.extra;
        let nota = extra.get("shell")?.get(shell.to_string())?;
        nota.as_str().map(str::to_string)
    }
}

fn para_el_nucleo(e: &Entry) -> Entrada {
    let contextos = e.contexts.iter().map(|(nombre, c)| Contexto {
        nombre: nombre.clone(),
        codigo: c.as_ref().and_then(|c| c.code.clone()),
    });
    Entrada {
        codigo: e.code.clone(),
        contextos: contextos.collect(),
    }
}
