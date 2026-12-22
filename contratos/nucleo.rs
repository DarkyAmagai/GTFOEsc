// Contrato del núcleo de GTFOEsc: qué debe cumplir cada función.
// Es el archivo que hay que leer para saber qué se demuestra. Los huecos `//@cuerpo` se llenan
// con lo que hay en `nucleo.aceptadas/`, y el resultado es `crates/nucleo/src/nucleo.rs`.
//
// Los datos ya vienen leídos (serde los sacó del JSON). Aquí no hay red, async ni serde.
use vstd::prelude::*;

verus! {

/// Un contexto de una entrada: "sudo", "suid", "unprivileged"...
/// `codigo` está cuando GTFOBins da un comando distinto para ese contexto.
pub struct Contexto {
    pub nombre: String,
    pub codigo: Option<String>,
}

/// Un ejemplo de uso del ejecutable.
/// GTFOBins permite omitir `codigo` si todos sus contextos traen el suyo.
pub struct Entrada {
    pub codigo: Option<String>,
    pub contextos: Vec<Contexto>,
}

/// Un ejecutable de GTFOBins. Si es alias de otro, no trae técnicas propias.
pub struct Ejecutable {
    pub nombre: String,
    pub alias: Option<String>,
}

/// `i` es el primer contexto de `e` que se llama `ctx`.
pub open spec fn primer_contexto(e: Entrada, ctx: Seq<char>, i: int) -> bool {
    &&& 0 <= i < e.contextos@.len()
    &&& e.contextos@[i].nombre@ == ctx
    &&& forall|j: int| 0 <= j < i ==> (#[trigger] e.contextos@[j]).nombre@ != ctx
}

/// La entrada sirve en el contexto `ctx`.
pub open spec fn sirve(e: Entrada, ctx: Seq<char>) -> bool {
    exists|i: int| 0 <= i < e.contextos@.len() && (#[trigger] e.contextos@[i]).nombre@ == ctx
}

/// El comando que toca en el contexto `i` de `e`: el propio si lo trae, y si no el general.
pub open spec fn comando_en(e: Entrada, i: int) -> Option<String> {
    if e.contextos@[i].codigo is Some {
        e.contextos@[i].codigo
    } else {
        e.codigo
    }
}

/// `i` es el primer ejecutable de la tabla que se llama `nombre`.
pub open spec fn es_primero(t: Seq<Ejecutable>, nombre: Seq<char>, i: int) -> bool {
    &&& 0 <= i < t.len()
    &&& t[i].nombre@ == nombre
    &&& forall|j: int| 0 <= j < i ==> (#[trigger] t[j]).nombre@ != nombre
}

/// Desde el ejecutable `i` se llega a `j` siguiendo exactamente `n` alias.
pub open spec fn llega_en(t: Seq<Ejecutable>, i: int, j: int, n: nat) -> bool
    decreases n,
{
    if n == 0 {
        i == j && 0 <= i < t.len()
    } else {
        exists|k: int| #[trigger] sigue(t, i, k) && llega_en(t, k, j, (n - 1) as nat)
    }
}

/// El alias del ejecutable `i` apunta al ejecutable `k`.
pub open spec fn sigue(t: Seq<Ejecutable>, i: int, k: int) -> bool {
    &&& 0 <= i < t.len()
    &&& t[i].alias is Some
    &&& es_primero(t, t[i].alias->0@, k)
}

/// `j` es el destino final de `i`: se llega a él y ya no es alias de otro.
pub open spec fn destino(t: Seq<Ejecutable>, i: int, j: int) -> bool {
    &&& 0 <= j < t.len()
    &&& t[j].alias is None
    &&& exists|n: nat| llega_en(t, i, j, n)
}

/// `s` con cada `marca` cambiada por `valor`, de izquierda a derecha.
pub open spec fn reemplaza(s: Seq<char>, marca: Seq<char>, valor: Seq<char>) -> Seq<char>
    decreases s.len(),
{
    if marca.len() == 0 || s.len() < marca.len() {
        s
    } else if s.subrange(0, marca.len() as int) == marca {
        valor + reemplaza(s.subrange(marca.len() as int, s.len() as int), marca, valor)
    } else {
        seq![s[0]] + reemplaza(s.subrange(1, s.len() as int), marca, valor)
    }
}

/// Se puede mandar a la terminal sin que la controle: ni códigos de escape ni marcas que
/// cambien el sentido de la lectura, que harían ver un comando distinto del que se copia.
pub open spec fn visible(c: char) -> bool {
    let n = c as u32;
    c == '\n' || c == '\t' || !(n < 0x20 || (0x7f <= n && n <= 0x9f) || n == 0x061c || n == 0x200e
        || n == 0x200f || (0x202a <= n && n <= 0x202e) || (0x2066 <= n && n <= 0x2069))
}

//@pieza comando_para
/// El comando que hay que usar en `ctx`: el propio de ese contexto si existe, y si no el general.
/// `None` solo si la entrada no sirve en ese contexto o no trae ningún comando para él.
pub fn comando_para<'a>(e: &'a Entrada, ctx: &String) -> (r: Option<&'a String>)
    ensures
        r is None ==> !sirve(*e, ctx@) || exists|i: int| #[trigger]
            primer_contexto(*e, ctx@, i) && comando_en(*e, i) is None,
        r is Some ==> exists|i: int| #[trigger]
            primer_contexto(*e, ctx@, i) && comando_en(*e, i) == Some(*r->0),
{
    //@cuerpo
}

//@pieza filtrar
/// Las posiciones de las entradas que sirven en `ctx`: todas, solo esas, en orden y sin repetir.
pub fn filtrar(entradas: &Vec<Entrada>, ctx: &String) -> (r: Vec<usize>)
    ensures
        forall|k: int| 0 <= k < r@.len() ==> (#[trigger] r@[k]) < entradas@.len() && sirve(
            entradas@[r@[k] as int],
            ctx@,
        ),
        forall|a: int, b: int| 0 <= a < b < r@.len() ==> r@[a] < r@[b],
        forall|i: int|
            0 <= i < entradas@.len() && sirve(#[trigger] entradas@[i], ctx@) ==> r@.contains(
                i as usize,
            ),
{
    //@cuerpo
}

//@pieza buscar
/// La posición del primer ejecutable que se llama `nombre`, o `None` si no hay ninguno.
pub fn buscar(tabla: &Vec<Ejecutable>, nombre: &String) -> (r: Option<usize>)
    ensures
        r is Some ==> es_primero(tabla@, nombre@, r->0 as int),
        r is None ==> forall|i: int| 0 <= i < tabla@.len() ==> (#[trigger] tabla@[i]).nombre@ != nombre@,
{
    //@cuerpo
}

//@pieza resolver
/// Sigue los alias desde `inicio` hasta el ejecutable que tiene las técnicas.
/// Siempre termina, también si los alias dan vueltas en círculo.
/// `None` solo si de verdad no hay destino: un alias apunta a la nada, hay un ciclo o `inicio`
/// no es de la tabla.
pub fn resolver(tabla: &Vec<Ejecutable>, inicio: usize) -> (r: Option<usize>)
    ensures
        r is Some ==> destino(tabla@, inicio as int, r->0 as int),
        r is None ==> forall|j: int| !destino(tabla@, inicio as int, j),
{
    //@cuerpo
}

//@pieza rellenar
/// Pone un dato real en el comando, por ejemplo tu archivo en vez de `/path/to/input-file`.
pub fn rellenar(codigo: &String, marca: &String, valor: &String) -> (r: String)
    ensures
        r@ == reemplaza(codigo@, marca@, valor@),
{
    //@cuerpo
}

//@pieza es_visible
/// `visible`, como código que se puede correr.
pub fn es_visible(c: char) -> (r: bool)
    ensures
        r == visible(c),
{
    //@cuerpo
}

//@pieza limpiar
/// `texto` con cada letra que no es `visible` cambiada por `\u{fffd}`, y nada más.
pub fn limpiar(texto: &String) -> (r: String)
    ensures
        r@.len() == texto@.len(),
        forall|i: int| 0 <= i < r@.len() ==> visible(#[trigger] r@[i]),
        forall|i: int|
            0 <= i < r@.len() ==> #[trigger] r@[i] == (if visible(texto@[i]) {
                texto@[i]
            } else {
                '\u{fffd}'
            }),
{
    //@cuerpo
}

//@pieza cabe
/// Si después de `recibido` bytes todavía caben `trozo` más sin pasar de `maximo`.
/// La suma es la de verdad, sin desbordarse.
pub fn cabe(recibido: usize, trozo: usize, maximo: usize) -> (r: bool)
    ensures
        r == (recibido + trozo <= maximo),
{
    //@cuerpo
}

//@pieza vigente
/// Si una copia guardada en `guardada` sigue sirviendo en `ahora`, en segundos.
/// Una copia con fecha del futuro no sirve: el reloj cambió y no se sabe su edad.
pub fn vigente(guardada: u64, ahora: u64, maximo: u64) -> (r: bool)
    ensures
        r == (guardada <= ahora && ahora - guardada <= maximo),
{
    //@cuerpo
}

//@fin
} // verus!
