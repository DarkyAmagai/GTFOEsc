//! Odd cases that the GTFOBins data does not have today. Verus already covers all of them; this
//! checks that the code compiled by rustc does the same, and shows an example of each guarantee.

use gtfoesc_logic::{
    Context, Entry, Executable, command_for, fill, filter, find, fits, is_fresh, resolve, sanitize,
};

fn table(rows: &[(&str, Option<&str>)]) -> Vec<Executable> {
    let row = |(n, a): &(&str, Option<&str>)| Executable {
        name: n.to_string(),
        alias: a.map(str::to_string),
    };
    rows.iter().map(row).collect()
}

#[test]
fn chained_circular_and_broken_aliases() {
    let t = table(&[
        ("a", Some("b")),
        ("b", Some("c")),
        ("c", None),
        ("x", Some("y")),
        ("y", Some("x")),
        ("self", Some("self")),
        ("broken", Some("nothing")),
    ]);
    let targets: Vec<_> = (0..t.len()).map(|i| resolve(&t, i)).collect();
    assert_eq!(targets, [Some(2), Some(2), Some(2), None, None, None, None]);
}

#[test]
fn own_command_general_command_or_none() {
    let entry = |general: Option<&str>| Entry {
        code: general.map(str::to_string),
        contexts: vec![
            Context {
                name: "suid".into(),
                code: Some("sh -p".into()),
            },
            Context {
                name: "sudo".into(),
                code: None,
            },
        ],
    };
    let command = |e: &Entry, c: &str| command_for(e, &c.into()).cloned();
    let with_general = entry(Some("sh"));
    assert_eq!(command(&with_general, "suid").as_deref(), Some("sh -p"));
    assert_eq!(command(&with_general, "sudo").as_deref(), Some("sh"));
    assert_eq!(command(&with_general, "other"), None);
    let without_general = entry(None);
    assert_eq!(command(&without_general, "suid").as_deref(), Some("sh -p"));
    assert_eq!(command(&without_general, "sudo"), None);
    assert_eq!(filter(&vec![without_general], &"sudo".into()), [0]);
}

#[test]
fn empty_inputs() {
    assert_eq!(find(&vec![], &"a".into()), None);
    assert_eq!(filter(&vec![], &"a".into()), Vec::<usize>::new());
    let f = |c: &str, m: &str, v: &str| fill(&c.into(), &m.into(), &v.into());
    assert_eq!(f("abc", "", "z"), "abc");
    assert_eq!(f("", "a", "z"), "");
    assert_eq!(f("aaa", "aa", "b"), "ba");
}

#[test]
fn sanitize_removes_escapes_and_direction_marks() {
    let s = |s: &str| sanitize(&s.into());
    assert_eq!(s("naïve 🦀\n\tsh"), "naïve 🦀\n\tsh");
    assert_eq!(s("rm\x1b[8m -rf\r /"), "rm\u{fffd}[8m -rf\u{fffd} /");
    assert_eq!(
        s("a\u{202e}b\u{2066}c\u{9b}d"),
        "a\u{fffd}b\u{fffd}c\u{fffd}d"
    );
}

#[test]
fn limits_without_overflow() {
    assert!(fits(6, 4, 10));
    assert!(!fits(7, 4, 10));
    assert!(!fits(usize::MAX, usize::MAX, usize::MAX));
    assert!(is_fresh(100, 110, 10));
    assert!(!is_fresh(100, 111, 10));
    assert!(!is_fresh(u64::MAX, 0, u64::MAX));
}
