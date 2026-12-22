// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Primaries: which colors the red, green and blue of a color space are

type Matrix = [[f64; 3]; 3];

/// The CIE 1931 chromaticities of the primaries and of the white point of a color space
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Primaries {
    /// The red, green and blue, as `[x, y]`
    pub rgb: [[f64; 2]; 3],
    /// The white point, as `[x, y]`
    pub white: [f64; 2],
}

const D65: [f64; 2] = [0.3127, 0.3290];

impl Primaries {
    /// Those of sRGB and BT.709
    pub const SRGB: Primaries = Primaries {
        rgb: [[0.640, 0.330], [0.300, 0.600], [0.150, 0.060]],
        white: D65,
    };
    /// Those of BT.2020, which HDR10 uses
    pub const BT2020: Primaries = Primaries {
        rgb: [[0.708, 0.292], [0.170, 0.797], [0.131, 0.046]],
        white: D65,
    };
    /// Those of Display P3
    pub const DISPLAY_P3: Primaries = Primaries {
        rgb: [[0.680, 0.320], [0.265, 0.690], [0.150, 0.060]],
        white: D65,
    };

    /// The matrix that takes linear light in these primaries to CIE XYZ, `None` if they are degenerate
    pub fn to_xyz(self) -> Option<[[f32; 3]; 3]> {
        self.to_xyz_f64().map(|m| m.map(|row| row.map(|v| v as f32)))
    }

    /// The matrix that takes linear light in these primaries to linear light in `target`
    ///
    /// `None` if the white points differ (that would need a chromatic adaptation, which is not done) or
    /// if the primaries are degenerate.
    pub fn matrix_to(&self, target: &Primaries) -> Option<[[f32; 3]; 3]> {
        if self
            .white
            .iter()
            .zip(target.white)
            .any(|(a, b)| (a - b).abs() > 1e-6)
        {
            return None;
        }
        let product = multiply(&invert(&target.to_xyz_f64()?)?, &self.to_xyz_f64()?);
        Some(product.map(|row| row.map(|v| v as f32)))
    }

    fn to_xyz_f64(self) -> Option<Matrix> {
        let xyz = |[x, y]: [f64; 2]| (y > 0.0).then(|| [x / y, 1.0, (1.0 - x - y) / y]);
        let [r, g, b] = self.rgb.map(xyz);
        let (r, g, b, white) = (r?, g?, b?, xyz(self.white)?);
        let columns: Matrix = [[r[0], g[0], b[0]], [r[1], g[1], b[1]], [r[2], g[2], b[2]]];
        // how much of each primary makes the white
        let inverse = invert(&columns)?;
        let scale = [0, 1, 2].map(|i| (0..3).map(|j| inverse[i][j] * white[j]).sum::<f64>());
        Some([0, 1, 2].map(|i| [0, 1, 2].map(|j| columns[i][j] * scale[j])))
    }
}

fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
    [0, 1, 2].map(|i| [0, 1, 2].map(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum()))
}

fn invert(m: &Matrix) -> Option<Matrix> {
    let cofactor = |r: usize, c: usize| {
        let (r1, r2) = ((r + 1) % 3, (r + 2) % 3);
        let (c1, c2) = ((c + 1) % 3, (c + 2) % 3);
        m[r1][c1] * m[r2][c2] - m[r1][c2] * m[r2][c1]
    };
    let determinant: f64 = (0..3).map(|c| m[0][c] * cofactor(0, c)).sum();
    if determinant.abs() < 1e-12 || !determinant.is_finite() {
        return None;
    }
    Some([0, 1, 2].map(|i| [0, 1, 2].map(|j| cofactor(j, i) / determinant)))
}

#[cfg(test)]
mod tests;
