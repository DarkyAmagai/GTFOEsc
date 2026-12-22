//! Casos raros que los datos de GTFOBins no traen hoy. Verus ya cubre todos; esto comprueba que
//! el código compilado por rustc hace lo mismo, y sirve de ejemplo de cada garantía.

use gtfoesc_nucleo::{
    Contexto, Ejecutable, Entrada, buscar, cabe, comando_para, filtrar, limpiar, rellenar,
    resolver, vigente,
};

fn tabla(filas: &[(&str, Option<&str>)]) -> Vec<Ejecutable> {
    let fila = |(n, a): &(&str, Option<&str>)| Ejecutable {
        nombre: n.to_string(),
        alias: a.map(str::to_string),
    };
    filas.iter().map(fila).collect()
}

#[test]
fn alias_en_cadena_en_circulo_y_rotos() {
    let t = tabla(&[
        ("a", Some("b")),
        ("b", Some("c")),
        ("c", None),
        ("x", Some("y")),
        ("y", Some("x")),
        ("solo", Some("solo")),
        ("roto", Some("nada")),
    ]);
    let destinos: Vec<_> = (0..t.len()).map(|i| resolver(&t, i)).collect();
    assert_eq!(
        destinos,
        [Some(2), Some(2), Some(2), None, None, None, None]
    );
}

#[test]
fn comando_propio_general_o_ninguno() {
    let entrada = |general: Option<&str>| Entrada {
        codigo: general.map(str::to_string),
        contextos: vec![
            Contexto {
                nombre: "suid".into(),
                codigo: Some("sh -p".into()),
            },
            Contexto {
                nombre: "sudo".into(),
                codigo: None,
            },
        ],
    };
    let comando = |e: &Entrada, c: &str| comando_para(e, &c.into()).cloned();
    let con_general = entrada(Some("sh"));
    assert_eq!(comando(&con_general, "suid").as_deref(), Some("sh -p"));
    assert_eq!(comando(&con_general, "sudo").as_deref(), Some("sh"));
    assert_eq!(comando(&con_general, "otro"), None);
    let sin_general = entrada(None);
    assert_eq!(comando(&sin_general, "suid").as_deref(), Some("sh -p"));
    assert_eq!(comando(&sin_general, "sudo"), None);
    assert_eq!(filtrar(&vec![sin_general], &"sudo".into()), [0]);
}

#[test]
fn vacios() {
    assert_eq!(buscar(&vec![], &"a".into()), None);
    assert_eq!(filtrar(&vec![], &"a".into()), Vec::<usize>::new());
    let r = |c: &str, m: &str, v: &str| rellenar(&c.into(), &m.into(), &v.into());
    assert_eq!(r("abc", "", "z"), "abc");
    assert_eq!(r("", "a", "z"), "");
    assert_eq!(r("aaa", "aa", "b"), "ba");
}

#[test]
fn limpiar_quita_escapes_y_marcas_de_direccion() {
    let l = |s: &str| limpiar(&s.into());
    assert_eq!(l("año 🦀\n\tsh"), "año 🦀\n\tsh");
    assert_eq!(l("rm\x1b[8m -rf\r /"), "rm\u{fffd}[8m -rf\u{fffd} /");
    assert_eq!(
        l("a\u{202e}b\u{2066}c\u{9b}d"),
        "a\u{fffd}b\u{fffd}c\u{fffd}d"
    );
}

#[test]
fn limites_sin_desbordarse() {
    assert!(cabe(6, 4, 10));
    assert!(!cabe(7, 4, 10));
    assert!(!cabe(usize::MAX, usize::MAX, usize::MAX));
    assert!(vigente(100, 110, 10));
    assert!(!vigente(100, 111, 10));
    assert!(!vigente(u64::MAX, 0, u64::MAX));
}
