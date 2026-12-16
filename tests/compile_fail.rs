// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Facts the type system must keep rejecting: units cannot be mixed and a serial is not an integer.
//!
//! The expected compiler output is in `tests/compile_fail/*.stderr`. It depends on the rustc
//! version; regenerate it with `TRYBUILD=overwrite cargo test --test compile_fail` (with the
//! same `--no-default-features --features ...` as the other tests) and read the diff.

#[test]
fn the_type_system_rejects_mixing_up_units_and_serials() {
    let cases = trybuild::TestCases::new();
    cases.compile_fail("tests/compile_fail/*.rs");
}
