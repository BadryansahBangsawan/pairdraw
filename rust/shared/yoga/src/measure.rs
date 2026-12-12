//! `yoga/algorithm/Cache.cpp`: whether a cached measurement still answers the request. Pairdraw
//! sets the point scale factor to 0, but the port keeps the rounding path so a config with a scale
//! behaves as the fork does.

use crate::config::Config;
use crate::enums::SizingMode;
use crate::numeric::{inexact_equals, is_defined};
use crate::pixel_grid::round_value_to_pixel_grid;

/// `sizeIsExactAndMatchesOldMeasuredSize`.
fn size_is_exact_and_matches_old_measured_size(
    size_mode: SizingMode,
    size: f32,
    last_computed_size: f32,
) -> bool {
    size_mode == SizingMode::StretchFit && inexact_equals(size, last_computed_size)
}

/// `oldSizeIsMaxContentAndStillFits`.
fn old_size_is_max_content_and_still_fits(
    size_mode: SizingMode,
    size: f32,
    last_size_mode: SizingMode,
    last_computed_size: f32,
) -> bool {
    size_mode == SizingMode::FitContent
        && last_size_mode == SizingMode::MaxContent
        && (size >= last_computed_size || inexact_equals(size, last_computed_size))
}

/// `newSizeIsStricterAndStillValid`.
fn new_size_is_stricter_and_still_valid(
    size_mode: SizingMode,
    size: f32,
    last_size_mode: SizingMode,
    last_size: f32,
    last_computed_size: f32,
) -> bool {
    last_size_mode == SizingMode::FitContent
        && size_mode == SizingMode::FitContent
        && is_defined(last_size)
        && is_defined(size)
        && is_defined(last_computed_size)
        && last_size > size
        && (last_computed_size <= size || inexact_equals(size, last_computed_size))
}

/// `canUseCachedMeasurement`.
#[allow(clippy::too_many_arguments)]
pub fn can_use_cached_measurement(
    width_mode: SizingMode,
    available_width: f32,
    height_mode: SizingMode,
    available_height: f32,
    last_width_mode: SizingMode,
    last_available_width: f32,
    last_height_mode: SizingMode,
    last_available_height: f32,
    last_computed_width: f32,
    last_computed_height: f32,
    margin_row: f32,
    margin_column: f32,
    config: &Config,
) -> bool {
    // A cached measurement with a negative computed size cannot be reused.
    if (is_defined(last_computed_height) && last_computed_height < 0.0)
        || (is_defined(last_computed_width) && last_computed_width < 0.0)
    {
        return false;
    }

    let point_scale_factor = config.point_scale_factor() as f64;
    let use_rounded_comparison = config.point_scale_factor() != 0.0;

    let effective_width = if use_rounded_comparison {
        round_value_to_pixel_grid(available_width as f64, point_scale_factor, false, false)
    } else {
        available_width
    };
    let effective_height = if use_rounded_comparison {
        round_value_to_pixel_grid(available_height as f64, point_scale_factor, false, false)
    } else {
        available_height
    };
    let effective_last_width = if use_rounded_comparison {
        round_value_to_pixel_grid(
            last_available_width as f64,
            point_scale_factor,
            false,
            false,
        )
    } else {
        last_available_width
    };
    let effective_last_height = if use_rounded_comparison {
        round_value_to_pixel_grid(
            last_available_height as f64,
            point_scale_factor,
            false,
            false,
        )
    } else {
        last_available_height
    };

    let has_same_width_spec =
        last_width_mode == width_mode && inexact_equals(effective_last_width, effective_width);
    let has_same_height_spec =
        last_height_mode == height_mode && inexact_equals(effective_last_height, effective_height);

    let width_is_compatible = has_same_width_spec
        || size_is_exact_and_matches_old_measured_size(
            width_mode,
            available_width - margin_row,
            last_computed_width,
        )
        || old_size_is_max_content_and_still_fits(
            width_mode,
            available_width - margin_row,
            last_width_mode,
            last_computed_width,
        )
        || new_size_is_stricter_and_still_valid(
            width_mode,
            available_width - margin_row,
            last_width_mode,
            last_available_width,
            last_computed_width,
        );

    let height_is_compatible = has_same_height_spec
        || size_is_exact_and_matches_old_measured_size(
            height_mode,
            available_height - margin_column,
            last_computed_height,
        )
        || old_size_is_max_content_and_still_fits(
            height_mode,
            available_height - margin_column,
            last_height_mode,
            last_computed_height,
        )
        || new_size_is_stricter_and_still_valid(
            height_mode,
            available_height - margin_column,
            last_height_mode,
            last_available_height,
            last_computed_height,
        );

    width_is_compatible && height_is_compatible
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(width_mode: SizingMode, width: f32, last_mode: SizingMode, last: f32) -> bool {
        can_use_cached_measurement(
            width_mode,
            width,
            SizingMode::MaxContent,
            50.0,
            last_mode,
            last,
            SizingMode::MaxContent,
            50.0,
            10.0,
            10.0,
            0.0,
            0.0,
            &Config::default(),
        )
    }

    #[test]
    fn the_same_spec_reuses_the_measurement() {
        assert!(check(
            SizingMode::MaxContent,
            100.0,
            SizingMode::MaxContent,
            100.0
        ));
        assert!(check(
            SizingMode::FitContent,
            100.0,
            SizingMode::FitContent,
            100.0
        ));
        assert!(!check(
            SizingMode::MaxContent,
            100.0,
            SizingMode::MaxContent,
            90.0
        ));
    }

    #[test]
    fn an_exact_size_that_matches_the_computed_size_reuses_it() {
        // Width mode StretchFit with available 10 and computed 10: the exact match rule.
        assert!(check(
            SizingMode::StretchFit,
            10.0,
            SizingMode::MaxContent,
            100.0
        ));
    }

    #[test]
    fn max_content_still_fits_a_later_cap() {
        // The helper caches a computed width of 10.
        assert!(check(
            SizingMode::FitContent,
            140.0,
            SizingMode::MaxContent,
            100.0
        ));
        assert!(check(
            SizingMode::FitContent,
            40.0,
            SizingMode::MaxContent,
            100.0
        ));
        assert!(!check(
            SizingMode::FitContent,
            5.0,
            SizingMode::MaxContent,
            100.0
        ));
        assert!(!check(
            SizingMode::MaxContent,
            40.0,
            SizingMode::MaxContent,
            100.0
        ));
    }

    #[test]
    fn a_stricter_fit_size_is_valid() {
        assert!(can_use_cached_measurement(
            SizingMode::FitContent,
            80.0,
            SizingMode::MaxContent,
            50.0,
            SizingMode::FitContent,
            100.0,
            SizingMode::MaxContent,
            50.0,
            10.0,
            10.0,
            0.0,
            0.0,
            &Config::default(),
        ));
        assert!(!can_use_cached_measurement(
            SizingMode::FitContent,
            120.0,
            SizingMode::MaxContent,
            50.0,
            SizingMode::FitContent,
            100.0,
            SizingMode::MaxContent,
            50.0,
            10.0,
            10.0,
            0.0,
            0.0,
            &Config::default(),
        ));
    }

    #[test]
    fn a_negative_cached_size_is_never_reused() {
        assert!(!can_use_cached_measurement(
            SizingMode::MaxContent,
            100.0,
            SizingMode::MaxContent,
            50.0,
            SizingMode::MaxContent,
            100.0,
            SizingMode::MaxContent,
            50.0,
            -1.0,
            10.0,
            0.0,
            0.0,
            &Config::default(),
        ));
    }

    #[test]
    fn rounding_only_matters_with_a_point_scale() {
        let mut config = Config::default();
        config.set_point_scale_factor(0.0);
        assert!(!can_use_cached_measurement(
            SizingMode::MaxContent,
            10.1,
            SizingMode::MaxContent,
            50.0,
            SizingMode::MaxContent,
            10.2,
            SizingMode::MaxContent,
            50.0,
            5.0,
            5.0,
            0.0,
            0.0,
            &config,
        ));
        config.set_point_scale_factor(2.0);
        // 10.1 and 10.2 both round to 10.0 at a scale of 2.
        assert!(can_use_cached_measurement(
            SizingMode::MaxContent,
            10.1,
            SizingMode::MaxContent,
            50.0,
            SizingMode::MaxContent,
            10.2,
            SizingMode::MaxContent,
            50.0,
            5.0,
            5.0,
            0.0,
            0.0,
            &config,
        ));
    }
}
