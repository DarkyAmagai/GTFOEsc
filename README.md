# GTFOEsc

Consulta [GTFOBins](https://gtfobins.org) desde la terminal: qué permite hacer un ejecutable de Unix, en qué
contexto (`sudo`, SUID, capabilities) y con qué comando. Está escrito en Rust, y la lógica que decide qué comando
te muestra está demostrada con [fidus](https://github.com/DarkyAmagai/fidus) y
[Verus](https://github.com/verus-lang/verus).

> Úsalo solo en laboratorios, CTF y sistemas donde tengas permiso. GTFOEsc muestra información pública y no
> ejecuta nada de lo que muestra.

```console
$ gtfoesc ver rview -c suid -f inherit
rview es alias de vim

Inherit (inherit)
  This allows to run Python code (`...`).
  Da acceso a lo de `python`: gtfoesc ver python
  [suid]
    vim -c ':py ...'
…

$ gtfoesc ver base64 -f file-read --archivo /etc/hosts
base64

File read (file-read)
  [unprivileged, sudo, suid]
    base64 /etc/hosts | base64 --decode

Más detalles: https://gtfobins.org/gtfobins/base64/
```

## Instalación

Con Rust 1.97 o más nuevo y un compilador de C:

```sh
cargo install --locked --git https://github.com/DarkyAmagai/GTFOEsc gtfoesc
```

En NixOS, o con Nix y flakes:

```sh
nix run github:DarkyAmagai/GTFOEsc -- ver vim
```

Se probó en Linux x86_64, también con el flake, y sus pruebas pasan en macOS.

## Uso

| Comando | Qué hace |
|---|---|
| `gtfoesc ver vim` | Todo lo que GTFOBins sabe de `vim`. Si es alias de otro, lo sigue. |
| `gtfoesc ver find -c sudo -f shell` | Solo un contexto y una función. |
| `gtfoesc ver base64 --archivo RUTA` | Pone tu archivo en lugar de `/path/to/input-file`, tal cual y sin comillas. |
| `gtfoesc lista -c capabilities` | Los ejecutables que sirven en un contexto, uno por línea. |
| `gtfoesc catalogo` | Qué significa cada contexto y cada función, con su técnica de MITRE ATT&CK. |
| `gtfoesc actualizar` | Descarga los datos otra vez. |

`ver` y `lista` aceptan `--json` para usarlos desde otros programas. El comando sale con 0 si encontró algo, 1 si no
hay resultados y 2 si algo falló.

La primera consulta descarga los datos (unos 200 kB) y guarda una copia en `~/.cache/gtfoesc`, que dura siete días.
Si después falla la red, usa la copia vieja y te avisa. Con `--sin-red` nunca se conecta, y con `--datos api.json`
lee un archivo tuyo.

## Qué está demostrado

El núcleo son nueve funciones sin red ni archivos. Cada una tiene un contrato en
[`contratos/nucleo.rs`](contratos/nucleo.rs), y Verus comprueba que el código lo cumple para cualquier entrada, no
solo para las que se probaron.

| Función | Qué garantiza |
|---|---|
| `comando_para` | Da el comando propio del contexto si existe, y si no el general. Nunca el de otro contexto. |
| `filtrar` | Todas las entradas que sirven en un contexto, solo esas, en orden y sin repetir. |
| `buscar` | El primer ejecutable con ese nombre. `None` solo si no hay ninguno. |
| `resolver` | Sigue los alias hasta el final. `None` solo si de verdad no hay a dónde llegar, por ejemplo si dan vueltas en círculo. |
| `rellenar` | Cambia cada marca por tu dato, y nada más. |
| `es_visible` | Reconoce los códigos de escape y las marcas que invierten el texto. |
| `limpiar` | Cambia justo esos por `�` y deja igual lo demás. |
| `cabe` | Dice si un trozo más de la descarga pasa del tope, sin que la suma se desborde. |
| `vigente` | Una copia vieja, o con fecha del futuro, no se toma como reciente. |

`limpiar` está ahí porque los datos llegan de internet: un código de escape metido en un comando podría esconder
parte de lo que vas a copiar.

Las nueve terminan siempre, no se salen de un arreglo y no desbordan un entero.

La idea viene de [Rattle](https://github.com/anthropics/rattle), un lenguaje que demuestra los programas hasta el
ejecutable, y llega aquí por medio de fidus, que lleva parte de ella a Rust: contratos en las partes delicadas,
terminación obligatoria, ninguna suposición sin demostrar y una compuerta que falla si alguien toca el resultado.

`cargo fidus examinar` mete errores a propósito en el código para ver si los contratos los notan. De 103, rechazó 102.
El que pasó no cambia lo que hace `rellenar`: con él, el ciclo se detiene en el mismo lugar por otra condición.

### Qué no está demostrado

- **La red, el JSON y lo asíncrono:** `reqwest`, `serde` y `tokio` se usan tal cual. Esta parte tiene pruebas, no
  demostraciones.
- **La unión con el núcleo:** pasar los datos a los tipos del núcleo, la copia local y lo que se imprime. Ahí, Clippy
  prohíbe lo que más suele causar un pánico (`unwrap`, índices directos, aritmética sin revisar) y no hay `unsafe`.
- **El ejecutable final:** hay que confiar en `rustc`, en fidus, en Verus y su solucionador Z3, y en lo que Verus supone sobre
  `String` y `Vec`. Rattle sí llega hasta el ejecutable; esto no.
- **La memoria y la velocidad:** ningún contrato habla de ellas.
- **Que el contrato pida lo correcto:** Verus no puede saberlo. Por eso conviene leerlo.
- **Que los datos sean ciertos:** GTFOEsc muestra lo que dice GTFOBins.

Las demostraciones y buena parte del código se escribieron con ayuda de una IA. Esa es la razón de tenerlas: no hace
falta creerle, porque Verus las revisa.

## Desarrollo

```sh
cargo test --workspace     # no usa internet, ni necesita fidus
cargo fidus comprobar      # demuestra el núcleo otra vez, desde cero
```

`crates/nucleo/src/nucleo.rs` es generado y no se edita a mano. Sale del contrato y de los cuerpos en
`contratos/nucleo.aceptadas/`. Para cambiarlo hacen falta [fidus](https://github.com/DarkyAmagai/fidus) 0.1.0 y Verus
0.2026.12.20.7c69201; para instalar y usar GTFOEsc, no.

Las pruebas usan un recorte de los datos de GTFOBins. Para comparar el núcleo con los datos completos:

```sh
GTFOBINS_API=/ruta/api.json cargo test -p gtfoesc-nucleo --test contra_std
```

## Licencia y crédito

Los datos son de [GTFOBins](https://github.com/GTFOBins/GTFOBins.github.io) y de quienes colaboran ahí. GTFOEsc es un
proyecto aparte, sin relación oficial con ellos.

GTFOEsc usa la [GPL 3](LICENSE) (`GPL-3.0-only`), la misma licencia que GTFOBins, porque el repositorio incluye un
recorte de sus datos en [`tests/datos`](tests/datos/LEEME.md).
