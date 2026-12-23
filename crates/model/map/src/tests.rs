/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 19:35:30.688980
+ Revised: 	2026/12/23 17:52:36.676056
*/

//! The map layout's tests: `tests/ui/test_map_clusters.py` (`clusters`, `labels`, `crowds`), the pin sizes of
//! `tests/ui/test_map_dots.py` (`dots`), the pure cases of `tests/ui/test_map_fixes.py` (`fixes`), and the differential
//! goldens of `scripts/goldens/b3.py` at tag `v1.0.0` (`goldens`); and what the Map tab decides without drawing: its
//! camera (`camera`), its venues and their words (`venues`), the pins of a zoom (`pins`) and its choices (`choices`),
//! on the made-up tournaments and store events of `made_up`.

mod camera;
mod choices;
mod clusters;
mod crowds;
mod dots;
mod fixes;
mod goldens;
mod invariants;
mod labels;
mod made_up;
mod pins;
mod steps;
mod venues;

/// Whether `actual` is `expected` as `pytest.approx` compares them: within a millionth of it, or 1e-12.
pub(crate) fn approx(actual: f64, expected: f64) -> bool {
    (actual - expected).abs() <= (expected.abs() * 1e-6).max(1e-12)
}

/// [`approx`] for each half of a pair.
pub(crate) fn approx_pair(actual: (f64, f64), expected: (f64, f64)) -> bool {
    approx(actual.0, expected.0) && approx(actual.1, expected.1)
}

#[track_caller]
pub(crate) fn assert_approx(actual: f64, expected: f64) {
    assert!(approx(actual, expected), "{actual} is not ≈ {expected}");
}

#[track_caller]
pub(crate) fn assert_approx_pair(actual: (f64, f64), expected: (f64, f64)) {
    assert!(
        approx_pair(actual, expected),
        "{actual:?} is not ≈ {expected:?}"
    );
}
