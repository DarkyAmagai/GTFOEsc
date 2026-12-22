// Generado por fidus. No lo edites: cambia el contrato o la propuesta.
// Contrato: 6f4811753901fd8c91aba1c4b37d8886af3f13d92744c40f000ebfceb33f84c4
// Verus: 0.2026.12.20.7c69201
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


/// El comando que hay que usar en `ctx`: el propio de ese contexto si existe, y si no el general.
/// `None` solo si la entrada no sirve en ese contexto o no trae ningún comando para él.
pub fn comando_para<'a>(e: &'a Entrada, ctx: &String) -> (r: Option<&'a String>)
    ensures
        r is None ==> !sirve(*e, ctx@) || exists|i: int| #[trigger]
            primer_contexto(*e, ctx@, i) && comando_en(*e, i) is None,
        r is Some ==> exists|i: int| #[trigger]
            primer_contexto(*e, ctx@, i) && comando_en(*e, i) == Some(*r->0),
{
    let mut i: usize = 0;
    while i < e.contextos.len()
        invariant
            i <= e.contextos@.len(),
            forall|j: int| 0 <= j < i ==> (#[trigger] e.contextos@[j]).nombre@ != ctx@,
        decreases e.contextos@.len() - i,
    {
        if e.contextos[i].nombre == *ctx {
            assert(primer_contexto(*e, ctx@, i as int));
            return match &e.contextos[i].codigo {
                Some(c) => Some(c),
                None => e.codigo.as_ref(),
            };
        }
        i += 1;
    }
    None
}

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
    let mut r: Vec<usize> = Vec::new();
    let mut i: usize = 0;
    while i < entradas.len()
        invariant
            i <= entradas@.len(),
            forall|k: int| 0 <= k < r@.len() ==> (#[trigger] r@[k]) < i && sirve(entradas@[r@[k] as int], ctx@),
            forall|a: int, b: int| 0 <= a < b < r@.len() ==> r@[a] < r@[b],
            forall|j: int| 0 <= j < i && sirve(#[trigger] entradas@[j], ctx@) ==> r@.contains(j as usize),
        decreases entradas@.len() - i,
    {
        if ia_filtrar::sirve_en(&entradas[i], ctx) {
            let ghost antes = r@;
            r.push(i);
            proof {
                assert(r@[antes.len() as int] == i);
                assert forall|j: int| 0 <= j < i + 1 && sirve(#[trigger] entradas@[j], ctx@) implies r@.contains(j as usize) by {
                    if j < i {
                        let k = choose|k: int| 0 <= k < antes.len() && antes[k] == j as usize;
                        assert(r@[k] == j as usize);
                    }
                }
            }
        }
        i += 1;
    }
    r
}

mod ia_filtrar {
#[allow(unused_imports)]
use super::*;
/// Si la entrada `e` sirve en el contexto `ctx`.
pub fn sirve_en(e: &Entrada, ctx: &String) -> (r: bool)
    ensures
        r == sirve(*e, ctx@),
{
    let mut i: usize = 0;
    while i < e.contextos.len()
        invariant
            i <= e.contextos@.len(),
            forall|j: int| 0 <= j < i ==> (#[trigger] e.contextos@[j]).nombre@ != ctx@,
        decreases e.contextos@.len() - i,
    {
        if e.contextos[i].nombre == *ctx {
            return true;
        }
        i += 1;
    }
    false
}
}

/// La posición del primer ejecutable que se llama `nombre`, o `None` si no hay ninguno.
pub fn buscar(tabla: &Vec<Ejecutable>, nombre: &String) -> (r: Option<usize>)
    ensures
        r is Some ==> es_primero(tabla@, nombre@, r->0 as int),
        r is None ==> forall|i: int| 0 <= i < tabla@.len() ==> (#[trigger] tabla@[i]).nombre@ != nombre@,
{
    let mut i: usize = 0;
    while i < tabla.len()
        invariant
            i <= tabla@.len(),
            forall|j: int| 0 <= j < i ==> (#[trigger] tabla@[j]).nombre@ != nombre@,
        decreases tabla@.len() - i,
    {
        if tabla[i].nombre == *nombre {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Sigue los alias desde `inicio` hasta el ejecutable que tiene las técnicas.
/// Siempre termina, también si los alias dan vueltas en círculo.
/// `None` solo si de verdad no hay destino: un alias apunta a la nada, hay un ciclo o `inicio`
/// no es de la tabla.
pub fn resolver(tabla: &Vec<Ejecutable>, inicio: usize) -> (r: Option<usize>)
    ensures
        r is Some ==> destino(tabla@, inicio as int, r->0 as int),
        r is None ==> forall|j: int| !destino(tabla@, inicio as int, j),
{
    if inicio >= tabla.len() {
        proof {
            assert forall|j: int, n: nat| !llega_en(tabla@, inicio as int, j, n) by {}
        }
        return None;
    }
    let mut visto: Vec<bool> = Vec::new();
    let mut k: usize = 0;
    while k < tabla.len()
        invariant
            k <= tabla@.len(),
            visto@.len() == k,
            forall|x: int| 0 <= x < k ==> !visto@[x],
        decreases tabla@.len() - k,
    {
        visto.push(false);
        k += 1;
    }
    let mut actual = inicio;
    let ghost mut pasos: nat = 0;
    let ghost mut s: Set<int> = Set::empty();
    proof {
        assert(llega_en(tabla@, inicio as int, inicio as int, 0));
    }
    loop
        invariant
            inicio < tabla@.len(),
            actual < tabla@.len(),
            visto@.len() == tabla@.len(),
            llega_en(tabla@, inicio as int, actual as int, pasos),
            s.contains(inicio as int) || actual == inicio,
            forall|x: int| #[trigger] s.contains(x) <==> 0 <= x < tabla@.len() && visto@[x],
            forall|x: int| #[trigger] s.contains(x) ==> tabla@[x].alias is Some,
            forall|x: int, y: int| s.contains(x) && #[trigger] sigue(tabla@, x, y) ==> s.contains(y) || y == actual,
            s.len() <= tabla@.len(),
        decreases tabla@.len() - s.len(),
    {
        if visto[actual] {
            proof {
                ia_resolver::sin_destino(tabla@, s, inicio as int);
            }
            return None;
        }
        match &tabla[actual].alias {
            None => {
                assert(destino(tabla@, inicio as int, actual as int));
                return Some(actual);
            },
            Some(nombre) => {
                visto.set(actual, true);
                let ghost previo = s;
                proof {
                    s = s.insert(actual as int);
                    let todos = vstd::set_lib::set_int_range(0, tabla@.len() as int);
                    vstd::set_lib::lemma_int_range(0, tabla@.len() as int);
                    vstd::set_lib::lemma_len_subset(s, todos);
                }
                match buscar(tabla, nombre) {
                    None => {
                        proof {
                            assert forall|y: int| !sigue(tabla@, actual as int, y) by {}
                            ia_resolver::sin_destino(tabla@, s, inicio as int);
                        }
                        return None;
                    },
                    Some(siguiente) => {
                        proof {
                            assert(sigue(tabla@, actual as int, siguiente as int));
                            ia_resolver::alargar(tabla@, inicio as int, actual as int, siguiente as int, pasos);
                            pasos = pasos + 1;
                            assert forall|x: int, y: int| s.contains(x) && #[trigger] sigue(tabla@, x, y) implies s.contains(y) || y == siguiente by {
                                if x == actual {
                                    ia_resolver::unico(tabla@, nombre@, y, siguiente as int);
                                }
                            }
                        }
                        actual = siguiente;
                    },
                }
            },
        }
    }
}

mod ia_resolver {
#[allow(unused_imports)]
use super::*;
/// Dos primeros con el mismo nombre son el mismo.
pub proof fn unico(t: Seq<Ejecutable>, nombre: Seq<char>, a: int, b: int)
    requires
        es_primero(t, nombre, a),
        es_primero(t, nombre, b),
    ensures
        a == b,
{
}

/// Un paso más al final del camino.
pub proof fn alargar(t: Seq<Ejecutable>, i: int, k: int, m: int, n: nat)
    requires
        llega_en(t, i, k, n),
        sigue(t, k, m),
    ensures
        llega_en(t, i, m, n + 1),
    decreases n,
{
    if n == 0 {
        assert(llega_en(t, m, m, 0));
        assert(sigue(t, i, m) && llega_en(t, m, m, 0));
    } else {
        let p = choose|p: int| #[trigger] sigue(t, i, p) && llega_en(t, p, k, (n - 1) as nat);
        alargar(t, p, k, m, (n - 1) as nat);
        assert(sigue(t, i, p) && llega_en(t, p, m, n));
    }
}

/// `s` es una trampa sin salida: todos son alias y ninguno lleva afuera.
pub open spec fn cerrado(t: Seq<Ejecutable>, s: Set<int>) -> bool {
    &&& forall|x: int| #[trigger] s.contains(x) ==> 0 <= x < t.len() && t[x].alias is Some
    &&& forall|x: int, y: int| s.contains(x) && #[trigger] sigue(t, x, y) ==> s.contains(y)
}

pub proof fn no_sale(t: Seq<Ejecutable>, s: Set<int>, i: int, j: int, n: nat)
    requires
        cerrado(t, s),
        s.contains(i),
        llega_en(t, i, j, n),
    ensures
        s.contains(j),
    decreases n,
{
    if n > 0 {
        let p = choose|p: int| #[trigger] sigue(t, i, p) && llega_en(t, p, j, (n - 1) as nat);
        no_sale(t, s, p, j, (n - 1) as nat);
    }
}

pub proof fn sin_destino(t: Seq<Ejecutable>, s: Set<int>, i: int)
    requires
        cerrado(t, s),
        s.contains(i),
    ensures
        forall|j: int| !destino(t, i, j),
{
    assert forall|j: int| !destino(t, i, j) by {
        if destino(t, i, j) {
            let n = choose|n: nat| llega_en(t, i, j, n);
            no_sale(t, s, i, j, n);
        }
    }
}
}

/// Pone un dato real en el comando, por ejemplo tu archivo en vez de `/path/to/input-file`.
pub fn rellenar(codigo: &String, marca: &String, valor: &String) -> (r: String)
    ensures
        r@ == reemplaza(codigo@, marca@, valor@),
{
    let s = ia_rellenar::letras(codigo);
    let m = ia_rellenar::letras(marca);
    if m.len() == 0 {
        return codigo.clone();
    }
    let mut r = String::new();
    let mut i: usize = 0;
    assert(s@.subrange(0, s@.len() as int) =~= s@);
    while i < s.len() && m.len() <= s.len() - i
        invariant
            i <= s@.len(),
            s@ == codigo@,
            m@ == marca@,
            m@.len() > 0,
            r@ + reemplaza(s@.subrange(i as int, s@.len() as int), marca@, valor@) == reemplaza(codigo@, marca@, valor@),
        decreases s@.len() - i,
    {
        let ghost resto = s@.subrange(i as int, s@.len() as int);
        if ia_rellenar::aparece(&s, i, &m) {
            assert(resto.subrange(0, m@.len() as int) =~= s@.subrange(i as int, i + m@.len()));
            assert(resto.subrange(m@.len() as int, resto.len() as int) =~= s@.subrange(i + m@.len(), s@.len() as int));
            r.push_str(valor.as_str());
            i += m.len();
        } else {
            assert(resto.subrange(0, m@.len() as int) =~= s@.subrange(i as int, i + m@.len()));
            assert(resto.subrange(1, resto.len() as int) =~= s@.subrange(i + 1, s@.len() as int));
            r.push(s[i]);
            i += 1;
        }
        assert(r@ + reemplaza(s@.subrange(i as int, s@.len() as int), marca@, valor@) =~= reemplaza(codigo@, marca@, valor@));
    }
    while i < s.len()
        invariant
            i <= s@.len(),
            s@ == codigo@,
            s@.len() - i < marca@.len(),
            r@ + s@.subrange(i as int, s@.len() as int) == reemplaza(codigo@, marca@, valor@),
        decreases s@.len() - i,
    {
        r.push(s[i]);
        assert(r@ + s@.subrange(i + 1, s@.len() as int) =~= reemplaza(codigo@, marca@, valor@));
        i += 1;
    }
    r
}

mod ia_rellenar {
#[allow(unused_imports)]
use super::*;
/// Las letras de `s`, en un arreglo que sí se puede recorrer por posición.
pub fn letras(s: &String) -> (r: Vec<char>)
    ensures
        r@ == s@,
{
    let mut r: Vec<char> = Vec::new();
    for c in letra: s.as_str().chars()
        invariant
            letra.seq() == s@,
            r@ == s@.subrange(0, letra.index()),
    {
        r.push(c);
        assert(r@ =~= s@.subrange(0, letra.index() + 1));
    }
    assert(s@.subrange(0, s@.len() as int) =~= s@);
    r
}

/// Si `marca` aparece en `s` justo en la posición `i`.
pub fn aparece(s: &Vec<char>, i: usize, marca: &Vec<char>) -> (b: bool)
    requires
        i + marca@.len() <= s@.len(),
    ensures
        b == (s@.subrange(i as int, i + marca@.len()) == marca@),
{
    let total = s.len();
    let mut k: usize = 0;
    while k < marca.len()
        invariant
            k <= marca@.len(),
            total == s@.len(),
            i + marca@.len() <= s@.len(),
            forall|j: int| 0 <= j < k ==> s@[i + j] == #[trigger] marca@[j],
        decreases marca@.len() - k,
    {
        if s[i + k] != marca[k] {
            assert(s@.subrange(i as int, i + marca@.len())[k as int] != marca@[k as int]);
            return false;
        }
        k += 1;
    }
    assert(s@.subrange(i as int, i + marca@.len()) =~= marca@);
    true
}
}

/// `visible`, como código que se puede correr.
pub fn es_visible(c: char) -> (r: bool)
    ensures
        r == visible(c),
{
    let n = c as u32;
    c == '\n' || c == '\t' || !(n < 0x20 || (0x7f <= n && n <= 0x9f) || n == 0x061c || n == 0x200e
        || n == 0x200f || (0x202a <= n && n <= 0x202e) || (0x2066 <= n && n <= 0x2069))
}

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
    let s = ia_rellenar::letras(texto);
    let mut r = String::new();
    let mut i: usize = 0;
    while i < s.len()
        invariant
            i <= s@.len(),
            s@ == texto@,
            r@.len() == i,
            forall|j: int| 0 <= j < i ==> visible(#[trigger] r@[j]),
            forall|j: int|
                0 <= j < i ==> #[trigger] r@[j] == (if visible(texto@[j]) {
                    texto@[j]
                } else {
                    '\u{fffd}'
                }),
        decreases s@.len() - i,
    {
        let c = if es_visible(s[i]) {
            s[i]
        } else {
            '\u{fffd}'
        };
        assert(visible('\u{fffd}'));
        r.push(c);
        i += 1;
    }
    r
}

/// Si después de `recibido` bytes todavía caben `trozo` más sin pasar de `maximo`.
/// La suma es la de verdad, sin desbordarse.
pub fn cabe(recibido: usize, trozo: usize, maximo: usize) -> (r: bool)
    ensures
        r == (recibido + trozo <= maximo),
{
    recibido <= maximo && trozo <= maximo - recibido
}

/// Si una copia guardada en `guardada` sigue sirviendo en `ahora`, en segundos.
/// Una copia con fecha del futuro no sirve: el reloj cambió y no se sabe su edad.
pub fn vigente(guardada: u64, ahora: u64, maximo: u64) -> (r: bool)
    ensures
        r == (guardada <= ahora && ahora - guardada <= maximo),
{
    guardada <= ahora && ahora - guardada <= maximo
}

} // verus!
