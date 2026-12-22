//! Prueba el programa completo, sin salir a internet: los datos vienen de un archivo o de un
//! servidor que vive dentro de la prueba.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::io::{BufRead as _, BufReader, Write as _};
use std::net::TcpListener;
use std::path::Path;
use std::process::Output;
use std::thread;
use std::time::{Duration, SystemTime};

use assert_cmd::Command;
use tempfile::TempDir;

const RECORTE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/datos/api-recorte.json");

fn gtfoesc(cache: &Path) -> Command {
    let mut c = Command::cargo_bin("gtfoesc").unwrap();
    c.env("XDG_CACHE_HOME", cache)
        .env("HOME", cache)
        .env("NO_COLOR", "1")
        .env_remove("CLICOLOR_FORCE");
    c
}

/// Corre una consulta sobre `datos` y devuelve su código de salida, stdout y stderr.
fn con(datos: &str, argumentos: &[&str]) -> (i32, String, String) {
    let cache = TempDir::new().unwrap();
    partes(
        gtfoesc(cache.path())
            .args(["--datos", datos])
            .args(argumentos)
            .output()
            .unwrap(),
    )
}

fn recorte(argumentos: &[&str]) -> (i32, String, String) {
    con(RECORTE, argumentos)
}

fn partes(o: Output) -> (i32, String, String) {
    (
        o.status.code().unwrap(),
        String::from_utf8(o.stdout).unwrap(),
        String::from_utf8(o.stderr).unwrap(),
    )
}

fn json(argumentos: &[&str]) -> serde_json::Value {
    let (codigo, stdout, stderr) = recorte(argumentos);
    assert_eq!(codigo, 0, "{stderr}");
    serde_json::from_str(&stdout).unwrap()
}

/// Un servidor que manda estas respuestas, una por conexión, y luego deja de contestar.
fn servidor(respuestas: Vec<(&'static str, Vec<u8>)>) -> String {
    let escucha = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", escucha.local_addr().unwrap());
    thread::spawn(move || {
        for (estado, cuerpo) in respuestas {
            let (mut conexion, _) = escucha.accept().unwrap();
            let mut lineas = BufReader::new(&conexion).lines();
            let pedido = lineas.next().unwrap().unwrap();
            assert!(pedido.ends_with("/api.json HTTP/1.1"), "{pedido}");
            while lineas.next().unwrap().unwrap() != "" {}
            let largo = cuerpo.len();
            // Si el cliente corta antes de tiempo, la prueba lo revisa del otro lado.
            let _ = write!(
                conexion,
                "HTTP/1.1 {estado}\r\ncontent-length: {largo}\r\nconnection: close\r\n\r\n"
            )
            .and_then(|()| conexion.write_all(&cuerpo));
        }
    });
    url
}

fn datos_buenos() -> Vec<u8> {
    std::fs::read(RECORTE).unwrap()
}

#[test]
fn sigue_la_cadena_de_alias() {
    let ficha = json(&["ver", "rview", "--json"]);
    assert_eq!(ficha["alias_de"], "vim");
    assert_eq!(
        ficha["funciones"],
        json(&["ver", "vim", "--json"])["funciones"]
    );
}

#[test]
fn da_el_comando_propio_de_cada_contexto() {
    let comando = |contexto| {
        let ficha = json(&["ver", "env", "-c", contexto, "--json"]);
        let usos = &ficha["funciones"][0]["ejemplos"][0]["usos"];
        assert_eq!(usos.as_array().unwrap().len(), 1);
        usos[0]["comando"].as_str().unwrap().to_string()
    };
    assert_eq!(comando("suid"), "env /bin/sh -p");
    assert_eq!(comando("sudo"), "env /bin/sh");
}

#[test]
fn escribe_una_vez_el_comando_que_se_repite() {
    let (_, stdout, _) = recorte(&["ver", "base64", "-f", "file-read", "-a", "/etc/hosts"]);
    assert_eq!(
        stdout,
        "base64\n\
         \n\
         File read (file-read)\n  \
           [unprivileged, sudo, suid]\n    \
             base64 /etc/hosts | base64 --decode\n\
         \n\
         Más detalles: https://gtfobins.org/gtfobins/base64/\n"
    );
}

#[test]
fn muestra_capacidades_y_notas() {
    let (_, stdout, _) = recorte(&["ver", "python", "-f", "shell"]);
    assert!(stdout.contains("[capabilities] con CAP_SETUID"), "{stdout}");
    assert!(stdout.contains("omit the `-p` argument"), "{stdout}");
}

#[test]
fn lista_con_filtros() {
    let lista = |f: &[&str]| recorte(&[&["lista"], f].concat()).1;
    assert_eq!(lista(&["-c", "capabilities"]), "python\n");
    assert_eq!(
        lista(&["-f", "inherit"]),
        "apt\napt-get\nless\nrview\nview\nvim\n"
    );
    assert_eq!(lista(&[]).lines().count(), 12);
}

#[test]
fn distingue_sin_resultados_de_un_filtro_mal_escrito() {
    let (codigo, stdout, stderr) = recorte(&["ver", "pyton"]);
    assert_eq!((codigo, stdout.as_str()), (1, ""));
    assert!(stderr.contains("se parecen: python"), "{stderr}");

    let (codigo, _, stderr) = recorte(&["ver", "7z", "-f", "shell"]);
    assert_eq!(codigo, 1);
    assert!(stderr.contains("nada con ese filtro"), "{stderr}");

    let (codigo, _, stderr) = recorte(&["ver", "7z", "-c", "root"]);
    assert_eq!(codigo, 2);
    assert!(
        stderr.contains("capabilities, sudo, suid, unprivileged"),
        "{stderr}"
    );
}

#[test]
fn datos_raros() {
    let carpeta = TempDir::new().unwrap();
    let ruta = carpeta.path().join("api.json");
    let ruta = ruta.to_str().unwrap();
    let escribir = |ejecutables: &str| {
        let json = format!(
            r#"{{"functions":{{}},"contexts":{{"sudo":{{"label":"Sudo"}}}},"executables":{ejecutables}}}"#
        );
        std::fs::write(ruta, json).unwrap();
    };

    escribir(r#"{"a":{"alias":"b"},"b":{"alias":"a"}}"#);
    let (codigo, _, stderr) = con(ruta, &["ver", "a"]);
    assert_eq!(codigo, 2);
    assert!(stderr.contains("no lleva a ningún ejecutable"), "{stderr}");

    escribir(
        r#"{"a":{"functions":{"nueva":[{"code":"x\u001b[2J\u202e","contexts":{"sudo":null}}]}}}"#,
    );
    let (codigo, stdout, _) = con(ruta, &["ver", "a"]);
    assert_eq!(codigo, 0);
    assert!(stdout.contains("    x\u{fffd}[2J\u{fffd}\n"), "{stdout:?}");

    let (_, stdout, _) = con(ruta, &["ver", "a", "--json"]);
    assert!(stdout.contains(r#""x\u001b[2J\u202e""#), "{stdout:?}");

    escribir(r#"{"a\nb":{"functions":{"nueva":[{"code":"x","contexts":{}}],"vacia":[]}}}"#);
    assert_eq!(con(ruta, &["lista"]).1, "a b\n");

    escribir(r#"{"a":{"functions":{"nueva":[{"contexts":{"sudo":null}}]}}}"#);
    assert!(con(ruta, &["ver", "a"]).1.contains("no trae comando"));

    escribir("{}");
    assert_eq!(con(ruta, &["lista"]).0, 2);
}

#[test]
fn descarga_una_vez_y_luego_usa_la_copia() {
    let cache = TempDir::new().unwrap();
    let url = servidor(vec![("200 OK", datos_buenos())]) + "/a-b";
    for _ in 0..2 {
        gtfoesc(cache.path())
            .args(["--url", &url, "ver", "vim"])
            .assert()
            .success()
            .stderr("");
    }
    gtfoesc(cache.path())
        .args(["--url", &url, "--sin-red", "ver", "vim"])
        .assert()
        .success();
    // La copia de un sitio no se usa para otro, aunque la dirección se parezca.
    for otro in ["https://gtfobins.org", &url.replace("a-b", "a.b")] {
        gtfoesc(cache.path())
            .args(["--url", otro, "--sin-red", "ver", "vim"])
            .assert()
            .code(2);
    }
}

#[test]
fn si_la_red_falla_usa_la_copia_vieja_y_avisa() {
    let cache = TempDir::new().unwrap();
    let url = servidor(vec![
        ("200 OK", datos_buenos()),
        ("500 Internal Server Error", vec![]),
        ("200 OK", b"<html>mantenimiento</html>".to_vec()),
    ]);
    let ver = || {
        partes(
            gtfoesc(cache.path())
                .args(["--url", &url, "ver", "vim"])
                .output()
                .unwrap(),
        )
    };
    let (_, primera, _) = ver();

    let copia = std::fs::read_dir(cache.path().join("gtfoesc"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let hace_diez_dias = SystemTime::now() - Duration::from_secs(10 * 24 * 60 * 60);
    std::fs::File::options()
        .write(true)
        .open(&copia)
        .unwrap()
        .set_modified(hace_diez_dias)
        .unwrap();

    for motivo in ["500", "no tienen la forma"] {
        let (codigo, stdout, stderr) = ver();
        assert_eq!((codigo, &stdout), (0, &primera));
        assert!(stderr.contains(motivo), "{stderr}");
        assert!(stderr.contains("de hace 10 días"), "{stderr}");
    }
    assert_eq!(std::fs::read(copia).unwrap(), datos_buenos());
}

#[test]
fn errores_de_red_sin_copia() {
    let cache = TempDir::new().unwrap();
    let falla = |url: &str| {
        let (codigo, stdout, stderr) = partes(
            gtfoesc(cache.path())
                .args(["--url", url, "actualizar"])
                .output()
                .unwrap(),
        );
        assert_eq!((codigo, stdout.as_str()), (2, ""), "{stderr}");
        stderr
    };
    let enorme = vec![b' '; 16 * 1024 * 1024 + 1];
    assert!(falla(&servidor(vec![("200 OK", enorme)])).contains("más de 16777216 bytes"));
    assert!(falla(&servidor(vec![("404 Not Found", vec![])])).contains("404"));
    assert!(falla("http://example.com").contains("no usa https"));
    assert!(falla("https://yo:clave@example.com").contains("usuario ni contraseña"));
    // Una redirección no saca de esta máquina lo que empezó sin TLS.
    assert!(
        falla(&servidor(vec![(
            "302 Found\r\nlocation: http://127.0.0.2/",
            vec![]
        )]))
        .contains("302")
    );
    assert!(!cache.path().join("gtfoesc").exists());
}
