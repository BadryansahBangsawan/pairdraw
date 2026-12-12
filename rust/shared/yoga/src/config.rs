//! `yoga/config/Config.h` of the OpenPencil fork (grid branch `d96884e`): the settings that change
//! layout results. Pairdraw uses the defaults except `pointScaleFactor`, which the TS sets to 0
//! (`setPointScaleFactor(0)`), so no pixel rounding happens.

/// `YGErrata` flags.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Errata(u32);

impl Errata {
    pub const NONE: Errata = Errata(0);
    pub const STRETCH_FLEX_BASIS: Errata = Errata(1);
    pub const ABSOLUTE_POSITION_WITHOUT_INSETS_EXCLUDES_PADDING: Errata = Errata(2);
    pub const ABSOLUTE_PERCENT_AGAINST_INNER_SIZE: Errata = Errata(4);
    pub const ALL: Errata = Errata(2_147_483_647);
    pub const CLASSIC: Errata = Errata(2_147_483_646);
}

impl Errata {
    pub fn bits(self) -> u32 {
        self.0
    }

    /// `Config::hasErrata`: any of the flags set.
    pub fn has(self, errata: Errata) -> bool {
        self.0 & errata.0 != 0
    }
}

impl std::ops::BitOr for Errata {
    type Output = Errata;

    fn bitor(self, rhs: Errata) -> Errata {
        Errata(self.0 | rhs.0)
    }
}

/// `Config`: a point scale factor, the web defaults switch, and the errata flags.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    point_scale_factor: f32,
    use_web_defaults: bool,
    errata: Errata,
    version: u32,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            point_scale_factor: 1.0,
            use_web_defaults: false,
            errata: Errata::NONE,
            version: 0,
        }
    }
}

impl Config {
    pub fn point_scale_factor(&self) -> f32 {
        self.point_scale_factor
    }

    pub fn set_point_scale_factor(&mut self, value: f32) {
        self.point_scale_factor = value;
        self.version = self.version.wrapping_add(1);
    }

    pub fn use_web_defaults(&self) -> bool {
        self.use_web_defaults
    }

    pub fn set_use_web_defaults(&mut self, value: bool) {
        self.use_web_defaults = value;
        self.version = self.version.wrapping_add(1);
    }

    pub fn errata(&self) -> Errata {
        self.errata
    }

    pub fn set_errata(&mut self, errata: Errata) {
        self.errata = errata;
        self.version = self.version.wrapping_add(1);
    }

    /// `Config::getVersion`: changes whenever a setting that invalidates layout changes.
    pub fn version(&self) -> u32 {
        self.version
    }

    /// Pairdraw never enables Yoga's experimental features; `WebFlexBasis` stays off.
    pub fn experimental_features(&self) -> bool {
        false
    }

    pub fn has_errata(&self, errata: Errata) -> bool {
        self.errata.has(errata)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_cpp_config() {
        let config = Config::default();
        assert_eq!(config.point_scale_factor(), 1.0);
        assert!(!config.use_web_defaults());
        assert_eq!(config.errata(), Errata::NONE);
        assert!(!config.has_errata(Errata::STRETCH_FLEX_BASIS));
    }

    #[test]
    fn errata_is_a_bit_flag_set() {
        assert!(Errata::ALL.has(Errata::STRETCH_FLEX_BASIS));
        assert!(Errata::ALL.has(Errata::ABSOLUTE_PERCENT_AGAINST_INNER_SIZE));
        assert!(!Errata::CLASSIC.has(Errata::STRETCH_FLEX_BASIS));
        assert_eq!(
            (Errata::STRETCH_FLEX_BASIS | Errata::ABSOLUTE_PERCENT_AGAINST_INNER_SIZE).bits(),
            5
        );
    }
}
