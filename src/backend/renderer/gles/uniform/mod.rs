// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

use std::borrow::Cow;

use super::GlesError;

mod conversions;
mod types;
mod value;

pub use types::*;
pub use value::*;

/// Fails with `UnknownUniform` for the first of `given` that `is_known` does not know
///
/// Run before a draw sets any GL state: finding the unknown uniform in the middle of the draw
/// would leave the program, the texture and the blend state set.
pub(super) fn check_uniforms_known(
    is_known: impl Fn(&str) -> bool,
    given: &[Uniform<'_>],
) -> Result<(), GlesError> {
    match given.iter().find(|uniform| !is_known(&uniform.name)) {
        Some(unknown) => Err(GlesError::UnknownUniform(unknown.name.clone().into_owned())),
        None => Ok(()),
    }
}

#[cfg(test)]
mod check_tests {
    use super::{GlesError, Uniform, check_uniforms_known};

    fn uniform(name: &'static str) -> Uniform<'static> {
        Uniform::new(name, 1.0f32)
    }

    #[test]
    fn known_uniforms_pass() {
        let given = [uniform("a"), uniform("b")];
        assert!(check_uniforms_known(|name| name == "a" || name == "b", &given).is_ok());
        assert!(check_uniforms_known(|_| false, &[]).is_ok());
    }

    #[test]
    fn the_first_unknown_uniform_is_named_in_the_error() {
        let given = [uniform("a"), uniform("b"), uniform("c")];
        let result = check_uniforms_known(|name| name == "a", &given);
        assert!(matches!(result, Err(GlesError::UnknownUniform(name)) if name == "b"));
    }
}
