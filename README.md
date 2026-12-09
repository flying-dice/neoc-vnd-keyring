# neoc-vnd-keyring

[![Live CI status](https://github.com/flying-dice/neoc-vnd-keyring/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/flying-dice/neoc-vnd-keyring/actions/workflows/ci.yml)

<a href="https://github.com/flying-dice/neoc-vnd-keyring/actions/workflows/ci.yml">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/flying-dice/neoc-vnd-keyring/metrics/dashboard.dark.svg">
    <img alt="Module health dashboard for keyring: feature coverage, unit coverage and performance. Click for the CI runs." src="https://raw.githubusercontent.com/flying-dice/neoc-vnd-keyring/metrics/dashboard.light.svg" width="420">
  </picture>
</a>

The dashboard is read from this repository's dedicated `metrics` branch. It is written by the pinned metrics
reporter, which publishes genuine CI artifacts to that branch while upstream NeoC PR #127 is pending;
until that PR lands and CI has run on `main`, the image may be missing. Nothing is recorded here by hand. The CI badge
above is live.

`keyring` is the operating system's credential store as a native [NeoC](https://github.com/flying-dice/neoc) module:
Keychain Services on macOS, the Credential Manager on Windows and the Secret Service on Linux, over the
[`keyring`](https://crates.io/crates/keyring) and [`keyring-core`](https://crates.io/crates/keyring-core) crates. It is
the linked `vnd:keyring` module ported to NeoC's native ABI (NeoC v0.3.0): the same functions, objects and typed errors,
built as a shared library (`neoc-keyring.so`, `.dylib` on macOS) that `neoc` loads with `require("@keyring")`.

```luau
local keyring = require("@keyring")

local store = assert(keyring.store())
local entry = assert(store:entry("example.com", "ada"))
assert(entry:set_password("correct horse battery staple"))
print(entry:get_password())              --> correct horse battery staple
assert(entry:delete_credential())
print(entry:get_password())              --> nil nil   (no credential is an answer, not an error)
```

## API

The declarations are [`types/keyring.d.luau`](types/keyring.d.luau), generated from the Rust signatures.

| | |
|---|---|
| `keyring.store()` | the platform's store when `NEOC_KEYRING` is unset or empty; with `NEOC_KEYRING=mock`, one mock store shared by the whole process; any other nonempty value is `invalid_input` (the one mode it takes is `mock`); a machine with no store is `no_store` |
| `keyring.mock()` | a new in-memory store of its own, gone with the process, for tests: it takes any service and user |
| `Store:entry(service, user)` | the entry for a service and a user; nothing is read or written |
| `Store:search(spec?)` | the entries that match `spec`, whose keys are the store's own (macOS `service` and `user`; the Secret Service any attribute; a mock store `service` and `user` as substrings); a store with no search (the Windows Credential Manager) is `unsupported` |
| `Entry:get_password()` / `Entry:set_password(text)` | the secret as UTF-8 text; reading a credential that is not there is `nil, nil` |
| `Entry:get_secret()` / `Entry:set_secret(bytes)` | the secret as the bytes the store holds (a string or a buffer goes in, a string comes out) |
| `Entry:delete_credential()` | `true`, or `false` when there was nothing to delete |
| `Entry:get_specifiers()` | the service and user the entry was made from, or `nil, nil` for a search result whose store does not say |

A failure is `nil, err` with a typed `err.kind`: `invalid_input`, `no_store`, `no_access`, `not_found`, `ambiguous`
(with `matches`), `bad_encoding`, `bad_data`, `unsupported`, `platform` or `other`; `err.message` is the store's own wording
(for a log; it differs between platforms). No error holds a secret. A service, a user or a password that is not UTF-8
text is refused as an argument.

## Moving from `vnd:keyring`

The old module is `require("vnd:keyring")` in NeoC's linked build, kept in this repository's git history (and in its
older releases, which stay where they are). Callers change in three ways:

1. **Require and grant.** `require("@keyring")` through a `.luaurc` alias, and a grant by the library's name:
   `neoc run --allow keyring main.luau`, or `{ "allow": ["keyring"] }` in `neoc.json` (never `--allow @keyring`). See
   [Get the library](#get-the-library).
2. **Calls block.** A native module cannot yield, so every call that reaches the store **blocks the script until the store
   answers**: where the platform asks the person (macOS asks before it hands over a credential another program made), the
   call takes as long as they do, and other coroutines of the script do not run meanwhile. The old module ran each call on
   a blocking pool and let them run. Results and errors are the same; the module starts no runtime, thread or task of its
   own, and a store, an entry and a call hold nothing but what the `keyring` crate keeps for the platform.
3. **Type names.** Declared types are `keyring_Error`, `keyring_Store` and `keyring_Entry` rather than `vnd_keyring_*`, and
   an error's `op` reads `keyring.Entry:get_password` rather than `vnd:keyring.Entry:get_password`.

Nothing else changed: the `NEOC_KEYRING=mock` switch, `mock()`, `search`, the byte secrets and the typed errors are as they
were.

**What the grant means.** A native library has the process's full power, and a script that holds `keyring` reads and replaces
any credential the platform lets this process have, which on most machines is every credential of the user it runs as.
Nothing narrows that. Give it only to the apps that need it, and trust where the library came from (the `.sha256` checks the
archive against its download, not its publisher). To run a program without it touching the real store, set
`NEOC_KEYRING=mock`.

## Get the library

Each release has one archive per machine, with a `.sha256` next to it. Download it once per machine, into a `native/`
folder in your project:

| machine | `t` | `e` |
|---|---|---|
| Linux x86-64 | `x86_64-unknown-linux-gnu` | `so` |
| Linux arm64 | `aarch64-unknown-linux-gnu` | `so` |
| macOS arm64 | `aarch64-apple-darwin` | `dylib` |
| macOS x86-64 | `x86_64-apple-darwin` | `dylib` |

```sh
v=0.1.0 t=x86_64-unknown-linux-gnu e=so   # your machine's row
a=neoc-keyring-$v-$t.tar.gz
u=https://github.com/flying-dice/neoc-vnd-keyring/releases/download/v$v
curl -fsSLO "$u/$a" && curl -fsSLO "$u/$a.sha256" && shasum -a 256 -c "$a.sha256" &&
  mkdir -p native && tar xzf "$a" -C native "neoc-keyring.$e" "types/keyring.d.luau" &&
  mv "native/neoc-keyring.$e" "native/keyring.$e" && rm "$a" "$a.sha256"
```

Nothing is unpacked unless both downloads succeed and `shasum` prints `OK`. Alias the library in your project's
`.luaurc` (`{ "aliases": { "keyring": "./native/keyring" } }`), require it as `require("@keyring")`, and grant it by its
library name, in the project's `neoc.json` (`{ "allow": ["keyring"] }`) or on the command line:
`neoc run --allow keyring main.luau`. The older bare-name lookup (`require("keyring")` with `LUA_CPATH`) still works in
v0.3.0 but is deprecated and retired after it. Don't commit `native/`. Native modules aren't supported on Windows, and no archive is built for it, so
the Credential Manager is not reachable through this module. See
[NeoC's native-modules guide for v0.3.0](https://github.com/flying-dice/neoc/blob/v0.3.0/_docs/native-modules/neoc.md).

The archive's declarations, now at `native/types/keyring.d.luau`, declare `require("keyring")` only, so luau-lsp rejects
`require("@keyring")` with them as they are. Leave that file as it is and give luau-lsp a copy that also accepts the alias,
in place of it:

```sh
awk '{ print } $0 == "declare require: ((path: \"keyring\") -> keyring)" { printf "\t& ((path: \"@keyring\") -> keyring)\n" }' \
  native/types/keyring.d.luau > keyring.alias.d.luau
```

## Release

This crate's `version` in `Cargo.toml` is `0.1.0`: the first release of the native module, so tag `v0.1.0` (the release
workflow attaches `neoc-keyring-<version>-<target>.tar.gz` and its `.sha256` for Linux x86-64 and arm64 and macOS arm64 and
x86-64). Releases made before the port are not touched. If one already holds `v0.1.0`, set `version` to the next unused one
before tagging. Running `release.yml` by hand against `main` is a packaging rehearsal that publishes nothing.

## Develop

Every check runs in the neoc module kit, the image of the NeoC version this module builds against, from the repository
root. It builds what it tests and writes reports to `bench/out/`:

```sh
kit() { docker run --rm -v "$PWD:/work" -v neoc-kit-cache:/cache ghcr.io/flying-dice/neoc-module-kit:0.3.0 "$@"; }
kit doctor --strict             # the pins and the DRY rules, as CI checks them; builds nothing
kit spec                        # bench, then every feature against the built library
kit spec --coverage --no-bench  # feature coverage of src/ lines, through the features alone
kit coverage-units              # unit coverage of src/ lines, through the unit tests alone
kit lint                        # rustfmt's default style and clippy -D warnings
kit units -- --save-baseline=before                      # instructions per call; then -- --baseline=before
```

`NEOC_REGENERATE=1 cargo test --no-default-features --lib` rewrites the declarations after an API change, and `cargo fmt`
formats in the style `lint` checks. The Bench and the `bench.lute.luau` reference need Lute's pinned release binary
(`LUTE=/path/to/lute`, v1.0.0).

**No test touches a real credential store.** The unit tests and features use `keyring-core`'s in-memory mock store
(`keyring.mock()`, or `store()` with `NEOC_KEYRING=mock`). A feature script never inherits `NEOC_KEYRING`, and runs with
no session bus for the Secret Service to find; the one unit test that opens the platform's store runs only on a Linux
machine with no session bus, and reads and writes no credential. The doc example of `store()` checks that the function
is there and does not call it. The old `#[ignore]`d test against a real store is not carried over.

### What is measured

The bench runs `keyring` on `mock()` stores. Neither Lute nor OpenResty has a credential store, so there is no library to
compare with: `bench/bench.lute.luau` is a keyed in-memory store written in Luau for this bench, **not** a platform keyring
and not a published library. `bench/kit.toml` gates one workload, `search_service_user`, at 1.5x (fail) and 1.1x (warn)
against it; every other operation is timed and reported, not gated. Read the ratios as "a call into a Rust store behind a
Luau binding against a Luau table", not as a claim about a credential store. The unit benches (`benches/units.rs`) count
instructions per call against `keyring-core`'s mock store alone as their floor. Coverage is gated by CI as the template
defines it; this README records no figure.

Two agent skills come with the repository (`git clone --recurse-submodules`, or `git submodule update --init` in a clone),
linked for Claude Code from `.claude/skills/`: [neoc-module-dev](.agents/skills/neoc-module-dev/SKILL.md) and
[fd-build](.agents/skills/fd-build/SKILL.md).

## NeoC version

This module builds against NeoC v0.3.0, pinned in four places that the kit refuses to see differ: `neoc-module` and
`neoc-module-spec` in `Cargo.toml` (`tag = "v0.3.0"`, locked in `Cargo.lock`), `ci.yml` (`native-module-ci.yml@v0.3.0` with
`neoc: 0.3.0`), `release.yml` (`native-module-release.yml@v0.3.0` with `neoc: 0.3.0`) and the kit image (`:0.3.0`, above).
To move to a newer NeoC, change all of them together and run `cargo update -p neoc-module -p neoc-module-spec`, then
regenerate the declarations and run every check.

## Licence

MIT or Apache-2.0, at your option, as NeoC: [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE).
