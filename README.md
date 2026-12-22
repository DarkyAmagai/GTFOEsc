# GTFOEsc

Look up [GTFOBins](https://gtfobins.org) from the terminal: what a Unix executable can do, in which context (`sudo`,
SUID, capabilities) and with which command. It is written in Rust, and the logic that decides which command you see
is proved with [fidus](https://github.com/DarkyAmagai/fidus) and [Verus](https://github.com/verus-lang/verus).

> Use it only in labs, CTFs and on systems you have permission to test. GTFOEsc shows public information and never
> runs any of the commands it shows.

```console
$ gtfoesc show rview -c suid -f inherit
rview is an alias of vim

Inherit (inherit)
  This allows to run Python code (`...`).
  Gives access to what `python` can do: gtfoesc show python
  [suid]
    vim -c ':py ...'
…

$ gtfoesc show base64 -f file-read --input /etc/hosts
base64

File read (file-read)
  [unprivileged, sudo, suid]
    base64 /etc/hosts | base64 --decode

More details: https://gtfobins.org/gtfobins/base64/
```

## Installation

With Rust 1.97 or newer and a C compiler:

```sh
cargo install --locked --git https://github.com/DarkyAmagai/GTFOEsc gtfoesc
```

On NixOS, or with Nix and flakes:

```sh
nix run github:DarkyAmagai/GTFOEsc -- show vim
```

It has been tested on Linux x86_64, including the flake, and its tests pass on macOS.

## Usage

| Command | What it does |
|---|---|
| `gtfoesc show vim` | Everything GTFOBins knows about `vim`. If it is an alias, it is followed. |
| `gtfoesc show find -c sudo -f shell` | Only one context and one function. |
| `gtfoesc show base64 --input PATH` | Puts your file in place of `/path/to/input-file`, as is and without quoting. |
| `gtfoesc list -c capabilities` | The executables that work in a context, one per line. |
| `gtfoesc catalog` | What each context and function means, with its MITRE ATT&CK technique. |
| `gtfoesc update` | Downloads the data again. |

`show` and `list` accept `--json` for use from other programs. The exit code is 0 if it found something, 1 if there
are no results and 2 if something failed.

The first query downloads the data (about 200 kB) and keeps a copy in `~/.cache/gtfoesc` for seven days. If the
network fails after that, it uses the old copy and warns you. With `--offline` it never connects, and with
`--data api.json` it reads a file of yours.

## What is proved

The core is nine functions with no network or files. Each one has a contract in
[`contracts/logic.rs`](contracts/logic.rs), and Verus checks that the code meets it for every possible input, not
just the ones that were tested.

| Function | What it guarantees |
|---|---|
| `command_for` | Gives the context's own command if it exists, otherwise the general one. Never another context's. |
| `filter` | Every entry that works in a context, only those, in order and without repeats. |
| `find` | The first executable with that name. `None` only if there is none. |
| `resolve` | Follows aliases to the end. `None` only if there really is nowhere to arrive, for example if they go around in circles. |
| `fill` | Replaces every placeholder with your value, and nothing else. |
| `is_visible` | Recognises escape codes and the marks that reverse text. |
| `sanitize` | Replaces exactly those with `�` and leaves the rest alone. |
| `fits` | Tells whether one more chunk of the download goes over the limit, with no overflow in the sum. |
| `is_fresh` | An old copy, or one dated in the future, is never taken as recent. |

`sanitize` is there because the data comes from the internet: an escape code inside a command could hide part of what
you are about to copy.

All nine always terminate, never read outside an array and never overflow an integer.

The idea comes from [Rattle](https://github.com/anthropics/rattle), a language that proves programs all the way down to
the executable. It gets here through fidus, which brings part of it to Rust: contracts on the critical parts,
mandatory termination, no unproved assumptions, and a gate that fails if anyone touches the result.

`cargo fidus examine` puts bugs in the code on purpose to see whether the contracts notice. Out of 103, it rejected
102. The one that passed does not change what `fill` does: the loop stops at the same place through another condition.

### What is not proved

- **The network, JSON and async code:** `reqwest`, `serde` and `tokio` are used as they are. This part has tests, not
  proofs.
- **The glue around the core:** converting the data to the core's types, the local copy and what gets printed. There,
  Clippy forbids what most often causes a panic (`unwrap`, direct indexing, unchecked arithmetic) and there is no
  `unsafe`.
- **The final executable:** you have to trust `rustc`, fidus, Verus and its solver Z3, and what Verus assumes about
  `String` and `Vec`. Rattle does reach the executable; this does not.
- **Memory and speed:** no contract mentions them.
- **That the contract asks for the right thing:** Verus cannot know that, so it is worth reading.
- **That the data is true:** GTFOEsc shows what GTFOBins says.

The proofs and much of the code were written with the help of an AI. That is the reason to have them: you do not have
to take its word for it, because Verus checks them.

## Development

```sh
cargo test --workspace     # does not go online, and does not need fidus
cargo fidus gate           # proves the core again, from scratch
```

`crates/logic/src/logic.rs` is generated and never edited by hand. It comes from the contract and the bodies in
`contracts/logic.accepted/`. Changing it takes [fidus](https://github.com/DarkyAmagai/fidus#install) 0.2.0, whose installer
brings the right Verus; installing and using GTFOEsc does not.

The tests use an excerpt of the GTFOBins data. To compare the core on the full data:

```sh
GTFOBINS_API=/path/to/api.json cargo test -p gtfoesc-logic --test against_std
```

## Licence and credit

The data belongs to [GTFOBins](https://github.com/GTFOBins/GTFOBins.github.io) and its contributors. GTFOEsc is a
separate project, not affiliated with them.

GTFOEsc is licensed under the [GPL 3](LICENSE) (`GPL-3.0-only`), the same licence as GTFOBins, because the repository
includes an excerpt of its data in [`tests/data`](tests/data/README.md).
