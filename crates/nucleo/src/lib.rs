//! La lógica de GTFOEsc que está demostrada con fidus y Verus.
//!
//! `nucleo.rs` lo genera fidus desde `contratos/nucleo.rs`: no se edita a mano. Ahí está qué garantiza
//! cada función.

#[allow(unused, clippy::all)]
#[rustfmt::skip]
mod nucleo;

pub use nucleo::{
    Contexto, Ejecutable, Entrada, buscar, cabe, comando_para, es_visible, filtrar, limpiar,
    rellenar, resolver, vigente,
};
