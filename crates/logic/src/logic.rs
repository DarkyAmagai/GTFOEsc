// Generado por fidus. No lo edites: cambia el contrato o la propuesta.
// Contrato: 937131155e155d3e30ce5831d1735b378f627b9a8b2e3f6e933b65133dba8ba0
// Verus: 0.2026.12.20.7c69201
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


/// The command to use in `ctx`: that context's own if it exists, otherwise the general one.
/// `None` only if the entry does not work in that context or has no command for it.
pub fn command_for<'a>(e: &'a Entry, ctx: &String) -> (r: Option<&'a String>)
    ensures
        r is None ==> !works_in(*e, ctx@) || exists|i: int| #[trigger]
            first_context(*e, ctx@, i) && command_at(*e, i) is None,
        r is Some ==> exists|i: int| #[trigger]
            first_context(*e, ctx@, i) && command_at(*e, i) == Some(*r->0),
{
    let mut i: usize = 0;
    while i < e.contexts.len()
        invariant
            i <= e.contexts@.len(),
            forall|j: int| 0 <= j < i ==> (#[trigger] e.contexts@[j]).name@ != ctx@,
        decreases e.contexts@.len() - i,
    {
        if e.contexts[i].name == *ctx {
            assert(first_context(*e, ctx@, i as int));
            return match &e.contexts[i].code {
                Some(c) => Some(c),
                None => e.code.as_ref(),
            };
        }
        i += 1;
    }
    None
}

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
    let mut r: Vec<usize> = Vec::new();
    let mut i: usize = 0;
    while i < entries.len()
        invariant
            i <= entries@.len(),
            forall|k: int| 0 <= k < r@.len() ==> (#[trigger] r@[k]) < i && works_in(entries@[r@[k] as int], ctx@),
            forall|a: int, b: int| 0 <= a < b < r@.len() ==> r@[a] < r@[b],
            forall|j: int| 0 <= j < i && works_in(#[trigger] entries@[j], ctx@) ==> r@.contains(j as usize),
        decreases entries@.len() - i,
    {
        if ia_filter::entry_works_in(&entries[i], ctx) {
            let ghost before = r@;
            r.push(i);
            proof {
                assert(r@[before.len() as int] == i);
                assert forall|j: int| 0 <= j < i + 1 && works_in(#[trigger] entries@[j], ctx@) implies r@.contains(j as usize) by {
                    if j < i {
                        let k = choose|k: int| 0 <= k < before.len() && before[k] == j as usize;
                        assert(r@[k] == j as usize);
                    }
                }
            }
        }
        i += 1;
    }
    r
}

mod ia_filter {
#[allow(unused_imports)]
use super::*;
/// Whether the entry `e` works in the context `ctx`.
pub fn entry_works_in(e: &Entry, ctx: &String) -> (r: bool)
    ensures
        r == works_in(*e, ctx@),
{
    let mut i: usize = 0;
    while i < e.contexts.len()
        invariant
            i <= e.contexts@.len(),
            forall|j: int| 0 <= j < i ==> (#[trigger] e.contexts@[j]).name@ != ctx@,
        decreases e.contexts@.len() - i,
    {
        if e.contexts[i].name == *ctx {
            return true;
        }
        i += 1;
    }
    false
}
}

/// The position of the first executable named `name`, or `None` if there is none.
pub fn find(table: &Vec<Executable>, name: &String) -> (r: Option<usize>)
    ensures
        r is Some ==> is_first(table@, name@, r->0 as int),
        r is None ==> forall|i: int| 0 <= i < table@.len() ==> (#[trigger] table@[i]).name@ != name@,
{
    let mut i: usize = 0;
    while i < table.len()
        invariant
            i <= table@.len(),
            forall|j: int| 0 <= j < i ==> (#[trigger] table@[j]).name@ != name@,
        decreases table@.len() - i,
    {
        if table[i].name == *name {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Follows aliases from `start` to the executable that holds the techniques.
/// It always terminates, even if the aliases go around in circles.
/// `None` only if there really is no target: an alias points nowhere, there is a cycle, or `start`
/// is not in the table.
pub fn resolve(table: &Vec<Executable>, start: usize) -> (r: Option<usize>)
    ensures
        r is Some ==> target(table@, start as int, r->0 as int),
        r is None ==> forall|j: int| !target(table@, start as int, j),
{
    if start >= table.len() {
        proof {
            assert forall|j: int, n: nat| !reaches_in(table@, start as int, j, n) by {}
        }
        return None;
    }
    let mut seen: Vec<bool> = Vec::new();
    let mut k: usize = 0;
    while k < table.len()
        invariant
            k <= table@.len(),
            seen@.len() == k,
            forall|x: int| 0 <= x < k ==> !seen@[x],
        decreases table@.len() - k,
    {
        seen.push(false);
        k += 1;
    }
    let mut current = start;
    let ghost mut steps: nat = 0;
    let ghost mut s: Set<int> = Set::empty();
    proof {
        assert(reaches_in(table@, start as int, start as int, 0));
    }
    loop
        invariant
            start < table@.len(),
            current < table@.len(),
            seen@.len() == table@.len(),
            reaches_in(table@, start as int, current as int, steps),
            s.contains(start as int) || current == start,
            forall|x: int| #[trigger] s.contains(x) <==> 0 <= x < table@.len() && seen@[x],
            forall|x: int| #[trigger] s.contains(x) ==> table@[x].alias is Some,
            forall|x: int, y: int| s.contains(x) && #[trigger] follows(table@, x, y) ==> s.contains(y) || y == current,
            s.len() <= table@.len(),
        decreases table@.len() - s.len(),
    {
        if seen[current] {
            proof {
                ia_resolve::no_target(table@, s, start as int);
            }
            return None;
        }
        match &table[current].alias {
            None => {
                assert(target(table@, start as int, current as int));
                return Some(current);
            },
            Some(name) => {
                seen.set(current, true);
                let ghost previous = s;
                proof {
                    s = s.insert(current as int);
                    let all = vstd::set_lib::set_int_range(0, table@.len() as int);
                    vstd::set_lib::lemma_int_range(0, table@.len() as int);
                    vstd::set_lib::lemma_len_subset(s, all);
                }
                match find(table, name) {
                    None => {
                        proof {
                            assert forall|y: int| !follows(table@, current as int, y) by {}
                            ia_resolve::no_target(table@, s, start as int);
                        }
                        return None;
                    },
                    Some(next) => {
                        proof {
                            assert(follows(table@, current as int, next as int));
                            ia_resolve::extend(table@, start as int, current as int, next as int, steps);
                            steps = steps + 1;
                            assert forall|x: int, y: int| s.contains(x) && #[trigger] follows(table@, x, y) implies s.contains(y) || y == next by {
                                if x == current {
                                    ia_resolve::unique(table@, name@, y, next as int);
                                }
                            }
                        }
                        current = next;
                    },
                }
            },
        }
    }
}

mod ia_resolve {
#[allow(unused_imports)]
use super::*;
/// Two firsts with the same name are the same one.
pub proof fn unique(t: Seq<Executable>, name: Seq<char>, a: int, b: int)
    requires
        is_first(t, name, a),
        is_first(t, name, b),
    ensures
        a == b,
{
}

/// One more step at the end of the path.
pub proof fn extend(t: Seq<Executable>, i: int, k: int, m: int, n: nat)
    requires
        reaches_in(t, i, k, n),
        follows(t, k, m),
    ensures
        reaches_in(t, i, m, n + 1),
    decreases n,
{
    if n == 0 {
        assert(reaches_in(t, m, m, 0));
        assert(follows(t, i, m) && reaches_in(t, m, m, 0));
    } else {
        let p = choose|p: int| #[trigger] follows(t, i, p) && reaches_in(t, p, k, (n - 1) as nat);
        extend(t, p, k, m, (n - 1) as nat);
        assert(follows(t, i, p) && reaches_in(t, p, m, n));
    }
}

/// `s` is a dead end: everything in it is an alias, and none leads outside.
pub open spec fn closed(t: Seq<Executable>, s: Set<int>) -> bool {
    &&& forall|x: int| #[trigger] s.contains(x) ==> 0 <= x < t.len() && t[x].alias is Some
    &&& forall|x: int, y: int| s.contains(x) && #[trigger] follows(t, x, y) ==> s.contains(y)
}

pub proof fn stays_inside(t: Seq<Executable>, s: Set<int>, i: int, j: int, n: nat)
    requires
        closed(t, s),
        s.contains(i),
        reaches_in(t, i, j, n),
    ensures
        s.contains(j),
    decreases n,
{
    if n > 0 {
        let p = choose|p: int| #[trigger] follows(t, i, p) && reaches_in(t, p, j, (n - 1) as nat);
        stays_inside(t, s, p, j, (n - 1) as nat);
    }
}

pub proof fn no_target(t: Seq<Executable>, s: Set<int>, i: int)
    requires
        closed(t, s),
        s.contains(i),
    ensures
        forall|j: int| !target(t, i, j),
{
    assert forall|j: int| !target(t, i, j) by {
        if target(t, i, j) {
            let n = choose|n: nat| reaches_in(t, i, j, n);
            stays_inside(t, s, i, j, n);
        }
    }
}
}

/// Puts a real value in the command, for example your file instead of `/path/to/input-file`.
pub fn fill(code: &String, marker: &String, value: &String) -> (r: String)
    ensures
        r@ == replaced(code@, marker@, value@),
{
    let s = ia_fill::chars_of(code);
    let m = ia_fill::chars_of(marker);
    if m.len() == 0 {
        return code.clone();
    }
    let mut r = String::new();
    let mut i: usize = 0;
    assert(s@.subrange(0, s@.len() as int) =~= s@);
    while i < s.len() && m.len() <= s.len() - i
        invariant
            i <= s@.len(),
            s@ == code@,
            m@ == marker@,
            m@.len() > 0,
            r@ + replaced(s@.subrange(i as int, s@.len() as int), marker@, value@) == replaced(code@, marker@, value@),
        decreases s@.len() - i,
    {
        let ghost rest = s@.subrange(i as int, s@.len() as int);
        if ia_fill::occurs_at(&s, i, &m) {
            assert(rest.subrange(0, m@.len() as int) =~= s@.subrange(i as int, i + m@.len()));
            assert(rest.subrange(m@.len() as int, rest.len() as int) =~= s@.subrange(i + m@.len(), s@.len() as int));
            r.push_str(value.as_str());
            i += m.len();
        } else {
            assert(rest.subrange(0, m@.len() as int) =~= s@.subrange(i as int, i + m@.len()));
            assert(rest.subrange(1, rest.len() as int) =~= s@.subrange(i + 1, s@.len() as int));
            r.push(s[i]);
            i += 1;
        }
        assert(r@ + replaced(s@.subrange(i as int, s@.len() as int), marker@, value@) =~= replaced(code@, marker@, value@));
    }
    while i < s.len()
        invariant
            i <= s@.len(),
            s@ == code@,
            s@.len() - i < marker@.len(),
            r@ + s@.subrange(i as int, s@.len() as int) == replaced(code@, marker@, value@),
        decreases s@.len() - i,
    {
        r.push(s[i]);
        assert(r@ + s@.subrange(i + 1, s@.len() as int) =~= replaced(code@, marker@, value@));
        i += 1;
    }
    r
}

mod ia_fill {
#[allow(unused_imports)]
use super::*;
/// The characters of `s`, in a vector that can be indexed.
pub fn chars_of(s: &String) -> (r: Vec<char>)
    ensures
        r@ == s@,
{
    let mut r: Vec<char> = Vec::new();
    for c in it: s.as_str().chars()
        invariant
            it.seq() == s@,
            r@ == s@.subrange(0, it.index()),
    {
        r.push(c);
        assert(r@ =~= s@.subrange(0, it.index() + 1));
    }
    assert(s@.subrange(0, s@.len() as int) =~= s@);
    r
}

/// Whether `marker` occurs in `s` exactly at position `i`.
pub fn occurs_at(s: &Vec<char>, i: usize, marker: &Vec<char>) -> (b: bool)
    requires
        i + marker@.len() <= s@.len(),
    ensures
        b == (s@.subrange(i as int, i + marker@.len()) == marker@),
{
    let total = s.len();
    let mut k: usize = 0;
    while k < marker.len()
        invariant
            k <= marker@.len(),
            total == s@.len(),
            i + marker@.len() <= s@.len(),
            forall|j: int| 0 <= j < k ==> s@[i + j] == #[trigger] marker@[j],
        decreases marker@.len() - k,
    {
        if s[i + k] != marker[k] {
            assert(s@.subrange(i as int, i + marker@.len())[k as int] != marker@[k as int]);
            return false;
        }
        k += 1;
    }
    assert(s@.subrange(i as int, i + marker@.len()) =~= marker@);
    true
}
}

/// `visible`, as code that can run.
pub fn is_visible(c: char) -> (r: bool)
    ensures
        r == visible(c),
{
    let n = c as u32;
    c == '\n' || c == '\t' || !(n < 0x20 || (0x7f <= n && n <= 0x9f) || n == 0x061c || n == 0x200e
        || n == 0x200f || (0x202a <= n && n <= 0x202e) || (0x2066 <= n && n <= 0x2069))
}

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
    let s = ia_fill::chars_of(text);
    let mut r = String::new();
    let mut i: usize = 0;
    while i < s.len()
        invariant
            i <= s@.len(),
            s@ == text@,
            r@.len() == i,
            forall|j: int| 0 <= j < i ==> visible(#[trigger] r@[j]),
            forall|j: int|
                0 <= j < i ==> #[trigger] r@[j] == (if visible(text@[j]) {
                    text@[j]
                } else {
                    '\u{fffd}'
                }),
        decreases s@.len() - i,
    {
        let c = if is_visible(s[i]) {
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

/// Whether `chunk` more bytes fit after `received` without going over `max`.
/// The sum is the mathematical one: it cannot overflow.
pub fn fits(received: usize, chunk: usize, max: usize) -> (r: bool)
    ensures
        r == (received + chunk <= max),
{
    received <= max && chunk <= max - received
}

/// Whether a copy saved at `saved` is still good at `now`, in seconds.
/// A copy dated in the future is not: the clock changed, so its age is unknown.
pub fn is_fresh(saved: u64, now: u64, max: u64) -> (r: bool)
    ensures
        r == (saved <= now && now - saved <= max),
{
    saved <= now && now - saved <= max
}

} // verus!
