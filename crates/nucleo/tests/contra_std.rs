//! Compara el núcleo con otra versión de lo mismo, escrita con la biblioteca estándar, usando
//! datos de GTFOBins. Con `GTFOBINS_API=/ruta/api.json` usa los datos completos.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::collections::HashSet;

use gtfoesc_nucleo::{
    Contexto, Ejecutable, Entrada, buscar, comando_para, filtrar, limpiar, rellenar, resolver,
};
use serde_json::{Map, Value};

fn ejecutables() -> Map<String, Value> {
    let ruta = std::env::var("GTFOBINS_API").unwrap_or_else(|_| {
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/datos/api-recorte.json"
        )
        .into()
    });
    let json = std::fs::read_to_string(ruta).unwrap();
    let mut datos: Value = serde_json::from_str(&json).unwrap();
    let Value::Object(ejecutables) = datos["executables"].take() else {
        panic!("executables no es un objeto")
    };
    ejecutables
}

fn texto(v: &Value) -> Option<String> {
    v.as_str().map(str::to_string)
}

#[test]
fn alias() {
    let datos = ejecutables();
    let tabla: Vec<Ejecutable> = datos
        .iter()
        .map(|(nombre, e)| Ejecutable {
            nombre: nombre.clone(),
            alias: texto(&e["alias"]),
        })
        .collect();
    let mut seguidos = 0;
    for (i, e) in tabla.iter().enumerate() {
        assert_eq!(buscar(&tabla, &e.nombre), Some(i));
        let (mut actual, mut vistos) = (e.nombre.as_str(), HashSet::new());
        let esperado = loop {
            match datos.get(actual).map(|e| e["alias"].as_str()) {
                None => break None,
                Some(None) => break Some(actual),
                Some(Some(_)) if !vistos.insert(actual) => break None,
                Some(Some(siguiente)) => actual = siguiente,
            }
        };
        assert_eq!(
            resolver(&tabla, i).map(|j| tabla[j].nombre.as_str()),
            esperado
        );
        seguidos += usize::from(e.alias.is_some());
    }
    assert!(seguidos > 0, "los datos no traen ningún alias");
}

#[test]
fn comandos() {
    let datos = ejecutables();
    let mut comparados = 0;
    let listas = datos
        .values()
        .filter_map(|e| e["functions"].as_object())
        .flat_map(|f| f.values());
    for lista in listas {
        let lista = lista.as_array().unwrap();
        let entradas: Vec<Entrada> = lista
            .iter()
            .map(|e| Entrada {
                codigo: texto(&e["code"]),
                contextos: e["contexts"]
                    .as_object()
                    .unwrap()
                    .iter()
                    .map(|(nombre, c)| Contexto {
                        nombre: nombre.clone(),
                        codigo: texto(&c["code"]),
                    })
                    .collect(),
            })
            .collect();
        for contexto in ["sudo", "suid", "unprivileged", "capabilities", "no-existe"] {
            let contexto = contexto.to_string();
            let sirven: Vec<usize> = (0..lista.len())
                .filter(|&i| lista[i]["contexts"].get(&contexto).is_some())
                .collect();
            assert_eq!(filtrar(&entradas, &contexto), sirven);
            for i in sirven {
                let propio = &lista[i]["contexts"][&contexto]["code"];
                let esperado = propio.as_str().or(lista[i]["code"].as_str()).unwrap();
                let comando = comando_para(&entradas[i], &contexto).unwrap();
                assert_eq!(comando, esperado);
                assert_eq!(limpiar(comando), esperado);
                for marca in ["/path/to/input-file", "/bin/sh", "aa", "ñ"] {
                    let valor = "/tmp/año aaa";
                    assert_eq!(
                        rellenar(comando, &marca.into(), &valor.into()),
                        esperado.replace(marca, valor)
                    );
                }
                comparados += 1;
            }
        }
    }
    println!("{comparados} comandos iguales");
    assert!(comparados > 0);
}
