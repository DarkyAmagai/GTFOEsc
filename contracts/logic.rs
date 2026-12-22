// The contract of GTFOEsc's core logic: what each function must guarantee.
// This is the file to read to know what is proved. The `//@cuerpo` holes are filled with what is in
// `logic.aceptadas/`, and the result is `crates/logic/src/logic.rs`.
//
// The data arrives already parsed (serde read the JSON). There is no network, async or serde here.
use vstd::prelude::*;

verus! {

/// One context of an entry: "sudo", "suid", "unprivileged"...
/// `code` is present when GTFOBins gives a different command for that context.
pub struct Context {
    pub name: String,
    pub code: Option<String>,
}

/// One example of how to use the executable.
/// GTFOBins allows `code` to be missing if every context brings its own.
pub struct Entry {
    pub code: Option<String>,
    pub contexts: Vec<Context>,
}

/// A GTFOBins executable. If it is an alias of another one, it has no techniques of its own.
pub struct Executable {
    pub name: String,
    pub alias: Option<String>,
}

/// `i` is the first context of `e` named `ctx`.
pub open spec fn first_context(e: Entry, ctx: Seq<char>, i: int) -> bool {
    &&& 0 <= i < e.contexts@.len()
    &&& e.contexts@[i].name@ == ctx
    &&& forall|j: int| 0 <= j < i ==> (#[trigger] e.contexts@[j]).name@ != ctx
}

/// The entry works in the context `ctx`.
pub open spec fn works_in(e: Entry, ctx: Seq<char>) -> bool {
    exists|i: int| 0 <= i < e.contexts@.len() && (#[trigger] e.contexts@[i]).name@ == ctx
}

/// The command for context `i` of `e`: its own if it has one, otherwise the general one.
pub open spec fn command_at(e: Entry, i: int) -> Option<String> {
    if e.contexts@[i].code is Some {
        e.contexts@[i].code
    } else {
        e.code
    }
}

/// `i` is the first executable in the table named `name`.
pub open spec fn is_first(t: Seq<Executable>, name: Seq<char>, i: int) -> bool {
    &&& 0 <= i < t.len()
    &&& t[i].name@ == name
    &&& forall|j: int| 0 <= j < i ==> (#[trigger] t[j]).name@ != name
}

/// Executable `j` is reached from `i` by following exactly `n` aliases.
pub open spec fn reaches_in(t: Seq<Executable>, i: int, j: int, n: nat) -> bool
    decreases n,
{
    if n == 0 {
        i == j && 0 <= i < t.len()
    } else {
        exists|k: int| #[trigger] follows(t, i, k) && reaches_in(t, k, j, (n - 1) as nat)
    }
}

/// The alias of executable `i` points to executable `k`.
pub open spec fn follows(t: Seq<Executable>, i: int, k: int) -> bool {
    &&& 0 <= i < t.len()
    &&& t[i].alias is Some
    &&& is_first(t, t[i].alias->0@, k)
}

/// `j` is the final target of `i`: it can be reached, and it is not an alias itself.
pub open spec fn target(t: Seq<Executable>, i: int, j: int) -> bool {
    &&& 0 <= j < t.len()
    &&& t[j].alias is None
    &&& exists|n: nat| reaches_in(t, i, j, n)
}

/// `s` with every `marker` replaced by `value`, from left to right.
pub open spec fn replaced(s: Seq<char>, marker: Seq<char>, value: Seq<char>) -> Seq<char>
    decreases s.len(),
{
    if marker.len() == 0 || s.len() < marker.len() {
        s
    } else if s.subrange(0, marker.len() as int) == marker {
        value + replaced(s.subrange(marker.len() as int, s.len() as int), marker, value)
    } else {
        seq![s[0]] + replaced(s.subrange(1, s.len() as int), marker, value)
    }
}

/// Safe to send to a terminal: neither an escape code nor a mark that changes reading direction,
/// which could make a command look different from what gets copied.
pub open spec fn visible(c: char) -> bool {
    let n = c as u32;
    c == '\n' || c == '\t' || !(n < 0x20 || (0x7f <= n && n <= 0x9f) || n == 0x061c || n == 0x200e
        || n == 0x200f || (0x202a <= n && n <= 0x202e) || (0x2066 <= n && n <= 0x2069))
}

//@pieza command_for
/// The command to use in `ctx`: that context's own if it exists, otherwise the general one.
/// `None` only if the entry does not work in that context or has no command for it.
pub fn command_for<'a>(e: &'a Entry, ctx: &String) -> (r: Option<&'a String>)
    ensures
        r is None ==> !works_in(*e, ctx@) || exists|i: int| #[trigger]
            first_context(*e, ctx@, i) && command_at(*e, i) is None,
        r is Some ==> exists|i: int| #[trigger]
            first_context(*e, ctx@, i) && command_at(*e, i) == Some(*r->0),
{
    //@cuerpo
}

//@pieza filter
/// The positions of the entries that work in `ctx`: all of them, only them, in order, no repeats.
pub fn filter(entries: &Vec<Entry>, ctx: &String) -> (r: Vec<usize>)
    ensures
        forall|k: int| 0 <= k < r@.len() ==> (#[trigger] r@[k]) < entries@.len() && works_in(
            entries@[r@[k] as int],
            ctx@,
        ),
        forall|a: int, b: int| 0 <= a < b < r@.len() ==> r@[a] < r@[b],
        forall|i: int|
            0 <= i < entries@.len() && works_in(#[trigger] entries@[i], ctx@) ==> r@.contains(
                i as usize,
            ),
{
    //@cuerpo
}

//@pieza find
/// The position of the first executable named `name`, or `None` if there is none.
pub fn find(table: &Vec<Executable>, name: &String) -> (r: Option<usize>)
    ensures
        r is Some ==> is_first(table@, name@, r->0 as int),
        r is None ==> forall|i: int| 0 <= i < table@.len() ==> (#[trigger] table@[i]).name@ != name@,
{
    //@cuerpo
}

//@pieza resolve
/// Follows aliases from `start` to the executable that holds the techniques.
/// It always terminates, even if the aliases go around in circles.
/// `None` only if there really is no target: an alias points nowhere, there is a cycle, or `start`
/// is not in the table.
pub fn resolve(table: &Vec<Executable>, start: usize) -> (r: Option<usize>)
    ensures
        r is Some ==> target(table@, start as int, r->0 as int),
        r is None ==> forall|j: int| !target(table@, start as int, j),
{
    //@cuerpo
}

//@pieza fill
/// Puts a real value in the command, for example your file instead of `/path/to/input-file`.
pub fn fill(code: &String, marker: &String, value: &String) -> (r: String)
    ensures
        r@ == replaced(code@, marker@, value@),
{
    //@cuerpo
}

//@pieza is_visible
/// `visible`, as code that can run.
pub fn is_visible(c: char) -> (r: bool)
    ensures
        r == visible(c),
{
    //@cuerpo
}

//@pieza sanitize
/// `text` with every character that is not `visible` replaced by `\u{fffd}`, and nothing else.
pub fn sanitize(text: &String) -> (r: String)
    ensures
        r@.len() == text@.len(),
        forall|i: int| 0 <= i < r@.len() ==> visible(#[trigger] r@[i]),
        forall|i: int|
            0 <= i < r@.len() ==> #[trigger] r@[i] == (if visible(text@[i]) {
                text@[i]
            } else {
                '\u{fffd}'
            }),
{
    //@cuerpo
}

//@pieza fits
/// Whether `chunk` more bytes fit after `received` without going over `max`.
/// The sum is the mathematical one: it cannot overflow.
pub fn fits(received: usize, chunk: usize, max: usize) -> (r: bool)
    ensures
        r == (received + chunk <= max),
{
    //@cuerpo
}

//@pieza is_fresh
/// Whether a copy saved at `saved` is still good at `now`, in seconds.
/// A copy dated in the future is not: the clock changed, so its age is unknown.
pub fn is_fresh(saved: u64, now: u64, max: u64) -> (r: bool)
    ensures
        r == (saved <= now && now - saved <= max),
{
    //@cuerpo
}

//@fin
} // verus!
