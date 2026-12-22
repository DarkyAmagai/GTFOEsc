//! Lo que se ve en la terminal.
//!
//! Los datos vienen de internet, así que todo texto pasa por `limpiar` antes de escribirse: un
//! código de escape metido en un comando podría esconder parte de lo que se va a copiar.

use std::io::{self, Write};

use anstyle::Style;
use gtfoesc_nucleo::{es_visible, limpiar};
use serde::Serialize;

use crate::consulta::{Ejemplo, Ficha, Uso};
use crate::gtfo_client::{BASE_URL, Dataset};

const TITULO: Style = Style::new().bold();
const TENUE: Style = Style::new().dimmed();

/// Un aviso para la persona. Va por stderr para no mezclarse con la respuesta.
pub fn avisar(texto: &str) {
    // Si no se puede ni avisar, no hay nada más que hacer.
    let _ = writeln!(anstream::stderr(), "aviso: {}", limpio(texto));
}

pub fn limpio(texto: &str) -> String {
    limpiar(&texto.to_string())
}

/// Para los nombres: si traen un salto de línea, no puede parecer que son dos.
fn en_linea(texto: &str) -> String {
    limpio(texto).replace(['\n', '\t'], " ")
}

/// JSON que se puede ver en la terminal sin perder nada: lo que no es visible va como `\uXXXX`.
pub fn json(w: &mut impl Write, valor: &impl Serialize) -> io::Result<()> {
    let texto = serde_json::to_string_pretty(valor)?;
    for c in texto.chars() {
        if es_visible(c) {
            write!(w, "{c}")?;
        } else {
            // Todo lo que no es visible cabe en cuatro cifras.
            write!(w, "\\u{:04x}", u32::from(c))?;
        }
    }
    writeln!(w)
}

pub fn ficha(w: &mut impl Write, ficha: &Ficha) -> io::Result<()> {
    write!(w, "{TITULO}{}{TITULO:#}", en_linea(&ficha.ejecutable))?;
    if let Some(real) = &ficha.alias_de {
        write!(w, " es alias de {TITULO}{}{TITULO:#}", en_linea(real))?;
    }
    writeln!(w)?;
    if let Some(c) = &ficha.comentario {
        parrafo(w, "", c)?;
    }
    for funcion in &ficha.funciones {
        writeln!(
            w,
            "\n{TITULO}{}{TITULO:#} {TENUE}({}){TENUE:#}",
            en_linea(&funcion.etiqueta),
            en_linea(&funcion.nombre)
        )?;
        for (i, e) in funcion.ejemplos.iter().enumerate() {
            if i > 0 {
                writeln!(w)?;
            }
            ejemplo(w, e)?;
        }
    }
    let real = ficha.alias_de.as_ref().unwrap_or(&ficha.ejecutable);
    writeln!(
        w,
        "\n{TENUE}Más detalles: {BASE_URL}/gtfobins/{}/{TENUE:#}",
        en_linea(real)
    )
}

fn ejemplo(w: &mut impl Write, e: &Ejemplo) -> io::Result<()> {
    if let Some(c) = &e.comentario {
        parrafo(w, "  ", c)?;
    }
    if let Some(v) = &e.version {
        parrafo(w, "  ", &format!("Requiere: {v}"))?;
    }
    if let Some(otro) = &e.abre {
        parrafo(
            w,
            "  ",
            &format!("Da acceso a lo de `{otro}`: gtfoesc ver {otro}"),
        )?;
    }
    // Muchos contextos comparten el mismo comando: se escribe una sola vez.
    let iguales = |a: &Uso, b: &Uso| {
        a.comando == b.comando
            && a.comentario == b.comentario
            && a.capacidades == b.capacidades
            && a.nota == b.nota
    };
    for grupo in e.usos.chunk_by(iguales) {
        let Some(uso) = grupo.first() else { continue };
        let contextos: Vec<&str> = grupo.iter().map(|u| u.contexto.as_str()).collect();
        write!(w, "  [{}]", en_linea(&contextos.join(", ")))?;
        if !uso.capacidades.is_empty() {
            write!(w, " con {}", en_linea(&uso.capacidades.join(", ")))?;
        }
        writeln!(w)?;
        for nota in uso.comentario.iter().chain(&uso.nota) {
            parrafo(w, "    ", nota)?;
        }
        match &uso.comando {
            Some(comando) => {
                for linea in limpio(comando).lines() {
                    writeln!(w, "    {linea}")?;
                }
            }
            None => writeln!(w, "    {TENUE}GTFOBins no trae comando.{TENUE:#}")?,
        }
    }
    Ok(())
}

fn parrafo(w: &mut impl Write, sangria: &str, texto: &str) -> io::Result<()> {
    for linea in limpio(texto).lines() {
        writeln!(w, "{sangria}{TENUE}{linea}{TENUE:#}")?;
    }
    Ok(())
}

pub fn lista(w: &mut impl Write, nombres: &[&str]) -> io::Result<()> {
    for nombre in nombres {
        writeln!(w, "{}", en_linea(nombre))?;
    }
    Ok(())
}

pub fn catalogo(w: &mut impl Write, datos: &Dataset) -> io::Result<()> {
    writeln!(w, "{TITULO}Contextos{TITULO:#} (-c)")?;
    for (nombre, c) in &datos.contexts {
        writeln!(
            w,
            "\n  {TITULO}{}{TITULO:#}: {}",
            en_linea(nombre),
            en_linea(&c.label)
        )?;
        parrafo(w, "    ", &c.description)?;
    }
    writeln!(w, "\n{TITULO}Funciones{TITULO:#} (-f)")?;
    for (nombre, f) in &datos.functions {
        write!(
            w,
            "\n  {TITULO}{}{TITULO:#}: {}",
            en_linea(nombre),
            en_linea(&f.label)
        )?;
        if !f.mitre.is_empty() {
            write!(
                w,
                " {TENUE}ATT&CK {}{TENUE:#}",
                en_linea(&f.mitre.join(", "))
            )?;
        }
        writeln!(w)?;
        parrafo(w, "    ", &f.description)?;
    }
    Ok(())
}
