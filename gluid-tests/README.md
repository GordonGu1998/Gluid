# Gluid tests

The tests of Gluid are a package of their own. It is never published and the library does not
depend on it. From the root of the repository `cargo test` runs them together with the doctests of
the README.

| Folder | Content |
|---|---|
| `tests/` | Tests of the public interface |
| `unit/` | Tests of private items, read by the source files of the library through `#[path]` |
| `sanitize/` | Stress of `src/state.cpp` under the address and thread sanitizers |

A test of a private item has to be compiled inside the library, so `src/lib.rs` and
`src/mixture.rs` each end with a `#[cfg(test)]` pointer to a file in `unit/`.

```text
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo +1.85.0 test
python3 gluid-tests/sanitize/run.py
cargo semver-checks --baseline-rev <last release tag>
```

`cargo +1.85.0 test` checks the oldest Rust version Gluid supports. The sanitizer script runs on
macOS and Linux and takes a few minutes, because it compiles CoolProp twice. It also races on
purpose once, so that a silent thread sanitizer is not mistaken for a clean run.
