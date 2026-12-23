# Contributing to serde-explain

A small failing example is a great place to start. If a pointer looks wrong,
show the JSON, the Rust type and the path you expected. Replace customer data
with invented values, including names that appear as object keys.

## Set up a checkout

Use stable Rust with Cargo, rustfmt and Clippy. If you use rustup, run
`rustup component add rustfmt clippy` to install the two development tools.

```sh
git clone https://github.com/michael5757/serde-explain.git
cd serde-explain
cargo test --locked
cargo run --example batch
```

## Where things live

- [src/lib.rs](src/lib.rs) splits a batch into raw elements and calls the typed decoder.
- [src/conversion.rs](src/conversion.rs) handles quoted scalars. Test both native
  and quoted inputs, including overflow and ambiguous spellings, in
  [tests/conversion.rs](tests/conversion.rs).
- [src/diagnostic.rs](src/diagnostic.rs) translates paths into JSON Pointers and controls what gets printed.
- [src/report.rs](src/report.rs) keeps accepted and rejected records in input order.
- [src/schema.rs](src/schema.rs) profiles incoming shapes. Test spelling
  suggestions with ambiguous input and unusual JSON Pointer keys.
- [src/retry.rs](src/retry.rs) preserves original indices across passes.
- [src/formats.rs](src/formats.rs) and [src/web.rs](src/web.rs) contain
  optional adapters. Exercise each feature on its own and in combination.
- [src/insights.rs](src/insights.rs) defines [diagnostic codes](docs/api.md).
  Keep their serialized names stable.
- [src/untagged.rs](src/untagged.rs) tries enum payloads in declaration order.
- [src/stream.rs](src/stream.rs) handles array and line framing. Include late
  input failures in tests when changing callback behavior.
- [src/statistics.rs](src/statistics.rs) tracks record counts separately from
  individual errors. Compare the batch and stream totals on the same input.
- [src/validation.rs](src/validation.rs) collects rule failures and adapts Garde paths.
- [tests/batches.rs](tests/batches.rs) covers the boundary between a document error and a rejected element.
- [tests/diagnostics.rs](tests/diagnostics.rs) checks positions, escaping and message visibility.

The README doubles as the crate documentation. Cargo runs its Rust examples
as doctests, so keep them runnable.

## Before opening a pull request

For a bug fix, start with a regression test that fails on the current code.
For a change to the public API, include a short example of how someone would
use it. If the change affects a batch, check what happens to the records on
both sides of a rejected element.

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --locked
cargo test --locked --all-features
cargo doc --no-deps --locked --all-features
cargo bench --locked --bench import
```

CI runs manually. Include the checks you ran in your pull request. If you
propose a change to how errors are displayed, explain what a caller might
see in their logs.

Contributions are offered under the project's MIT or Apache-2.0 dual license
unless you explicitly state otherwise.
