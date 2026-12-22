//! Compares the logic with another version of the same thing, written with the standard library,
//! on GTFOBins data. With `GTFOBINS_API=/path/to/api.json` it uses the full data.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::collections::HashSet;

use gtfoesc_logic::{
    Context, Entry, Executable, command_for, fill, filter, find, resolve, sanitize,
};
use serde_json::{Map, Value};

fn executables() -> Map<String, Value> {
    let path = std::env::var("GTFOBINS_API").unwrap_or_else(|_| {
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/data/api-excerpt.json"
        )
        .into()
    });
    let json = std::fs::read_to_string(path).unwrap();
    let mut data: Value = serde_json::from_str(&json).unwrap();
    let Value::Object(executables) = data["executables"].take() else {
        panic!("executables is not an object")
    };
    executables
}

fn text(v: &Value) -> Option<String> {
    v.as_str().map(str::to_string)
}

#[test]
fn aliases() {
    let data = executables();
    let table: Vec<Executable> = data
        .iter()
        .map(|(name, e)| Executable {
            name: name.clone(),
            alias: text(&e["alias"]),
        })
        .collect();
    let mut followed = 0;
    for (i, e) in table.iter().enumerate() {
        assert_eq!(find(&table, &e.name), Some(i));
        let (mut current, mut seen) = (e.name.as_str(), HashSet::new());
        let expected = loop {
            match data.get(current).map(|e| e["alias"].as_str()) {
                None => break None,
                Some(None) => break Some(current),
                Some(Some(_)) if !seen.insert(current) => break None,
                Some(Some(next)) => current = next,
            }
        };
        assert_eq!(resolve(&table, i).map(|j| table[j].name.as_str()), expected);
        followed += usize::from(e.alias.is_some());
    }
    assert!(followed > 0, "the data has no aliases");
}

#[test]
fn commands() {
    let data = executables();
    let mut compared = 0;
    let lists = data
        .values()
        .filter_map(|e| e["functions"].as_object())
        .flat_map(|f| f.values());
    for list in lists {
        let list = list.as_array().unwrap();
        let entries: Vec<Entry> = list
            .iter()
            .map(|e| Entry {
                code: text(&e["code"]),
                contexts: e["contexts"]
                    .as_object()
                    .unwrap()
                    .iter()
                    .map(|(name, c)| Context {
                        name: name.clone(),
                        code: text(&c["code"]),
                    })
                    .collect(),
            })
            .collect();
        for context in ["sudo", "suid", "unprivileged", "capabilities", "missing"] {
            let context = context.to_string();
            let working: Vec<usize> = (0..list.len())
                .filter(|&i| list[i]["contexts"].get(&context).is_some())
                .collect();
            assert_eq!(filter(&entries, &context), working);
            for i in working {
                let own = &list[i]["contexts"][&context]["code"];
                let expected = own.as_str().or(list[i]["code"].as_str()).unwrap();
                let command = command_for(&entries[i], &context).unwrap();
                assert_eq!(command, expected);
                assert_eq!(sanitize(command), expected);
                for marker in ["/path/to/input-file", "/bin/sh", "aa", "ñ"] {
                    let value = "/tmp/año aaa";
                    assert_eq!(
                        fill(command, &marker.into(), &value.into()),
                        expected.replace(marker, value)
                    );
                }
                compared += 1;
            }
        }
    }
    println!("{compared} commands match");
    assert!(compared > 0);
}
