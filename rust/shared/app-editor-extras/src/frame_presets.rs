//! `src/app/editor/frame-presets.ts`: the device frame presets and the resize presets they
//! offer, with duplicate sizes dropped in category order.

/// `FramePresetCategoryId`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FramePresetCategoryId {
    Archive,
    Desktop,
    FigmaCommunity,
    Paper,
    Phone,
    Presentation,
    SocialMedia,
    Tablet,
    Watch,
}

impl FramePresetCategoryId {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Archive => "archive",
            Self::Desktop => "desktop",
            Self::FigmaCommunity => "figma-community",
            Self::Paper => "paper",
            Self::Phone => "phone",
            Self::Presentation => "presentation",
            Self::SocialMedia => "social-media",
            Self::Tablet => "tablet",
            Self::Watch => "watch",
        }
    }
}

/// `FramePresetCategoryLabelKey`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FramePresetCategoryLabelKey {
    FramePresetCategoryArchive,
    FramePresetCategoryDesktop,
    FramePresetCategoryFigmaCommunity,
    FramePresetCategoryPaper,
    FramePresetCategoryPhone,
    FramePresetCategoryPresentation,
    FramePresetCategorySocialMedia,
    FramePresetCategoryTablet,
    FramePresetCategoryWatch,
}

impl FramePresetCategoryLabelKey {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FramePresetCategoryArchive => "framePresetCategoryArchive",
            Self::FramePresetCategoryDesktop => "framePresetCategoryDesktop",
            Self::FramePresetCategoryFigmaCommunity => "framePresetCategoryFigmaCommunity",
            Self::FramePresetCategoryPaper => "framePresetCategoryPaper",
            Self::FramePresetCategoryPhone => "framePresetCategoryPhone",
            Self::FramePresetCategoryPresentation => "framePresetCategoryPresentation",
            Self::FramePresetCategorySocialMedia => "framePresetCategorySocialMedia",
            Self::FramePresetCategoryTablet => "framePresetCategoryTablet",
            Self::FramePresetCategoryWatch => "framePresetCategoryWatch",
        }
    }
}

/// A device frame preset (`FramePreset`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FramePreset {
    pub id: &'static str,
    /// Canonical Figma preset label, kept verbatim across locales.
    pub name: &'static str,
    pub width: f64,
    pub height: f64,
}

/// `FramePresetCategory`.
#[derive(Clone, Debug, PartialEq)]
pub struct FramePresetCategory {
    pub id: FramePresetCategoryId,
    pub label_key: FramePresetCategoryLabelKey,
    pub presets: Vec<FramePreset>,
}

fn base_categories() -> Vec<FramePresetCategory> {
    vec![
        FramePresetCategory {
            id: FramePresetCategoryId::Phone,
            label_key: FramePresetCategoryLabelKey::FramePresetCategoryPhone,
            presets: vec![
                FramePreset {
                    id: "iphone-17",
                    name: "iPhone 17",
                    width: 402.0,
                    height: 874.0,
                },
                FramePreset {
                    id: "iphone-16-17-pro",
                    name: "iPhone 16 & 17 Pro",
                    width: 402.0,
                    height: 874.0,
                },
                FramePreset {
                    id: "iphone-16",
                    name: "iPhone 16",
                    width: 393.0,
                    height: 852.0,
                },
                FramePreset {
                    id: "iphone-16-17-pro-max",
                    name: "iPhone 16 & 17 Pro Max",
                    width: 440.0,
                    height: 956.0,
                },
                FramePreset {
                    id: "iphone-16-plus",
                    name: "iPhone 16 Plus",
                    width: 430.0,
                    height: 932.0,
                },
                FramePreset {
                    id: "iphone-air",
                    name: "iPhone Air",
                    width: 420.0,
                    height: 912.0,
                },
                FramePreset {
                    id: "iphone-14-15-pro-max",
                    name: "iPhone 14 & 15 Pro Max",
                    width: 430.0,
                    height: 932.0,
                },
                FramePreset {
                    id: "iphone-14-15-pro",
                    name: "iPhone 14 & 15 Pro",
                    width: 393.0,
                    height: 852.0,
                },
                FramePreset {
                    id: "iphone-13-14",
                    name: "iPhone 13 & 14",
                    width: 390.0,
                    height: 844.0,
                },
                FramePreset {
                    id: "iphone-14-plus",
                    name: "iPhone 14 Plus",
                    width: 428.0,
                    height: 926.0,
                },
                FramePreset {
                    id: "android-compact",
                    name: "Android Compact",
                    width: 412.0,
                    height: 917.0,
                },
                FramePreset {
                    id: "android-medium",
                    name: "Android Medium",
                    width: 700.0,
                    height: 840.0,
                },
            ],
        },
        FramePresetCategory {
            id: FramePresetCategoryId::Tablet,
            label_key: FramePresetCategoryLabelKey::FramePresetCategoryTablet,
            presets: vec![
                FramePreset {
                    id: "ipad-mini-8-3",
                    name: "iPad mini 8.3",
                    width: 744.0,
                    height: 1133.0,
                },
                FramePreset {
                    id: "surface-pro-8",
                    name: "Surface Pro 8",
                    width: 1440.0,
                    height: 960.0,
                },
                FramePreset {
                    id: "ipad-pro-11",
                    name: "iPad Pro 11\"",
                    width: 834.0,
                    height: 1194.0,
                },
                FramePreset {
                    id: "ipad-pro-12-9",
                    name: "iPad Pro 12.9\"",
                    width: 1024.0,
                    height: 1366.0,
                },
                FramePreset {
                    id: "android-expanded",
                    name: "Android Expanded",
                    width: 1280.0,
                    height: 800.0,
                },
            ],
        },
        FramePresetCategory {
            id: FramePresetCategoryId::Desktop,
            label_key: FramePresetCategoryLabelKey::FramePresetCategoryDesktop,
            presets: vec![
                FramePreset {
                    id: "macbook-air",
                    name: "MacBook Air",
                    width: 1280.0,
                    height: 832.0,
                },
                FramePreset {
                    id: "macbook-pro-14",
                    name: "MacBook Pro 14\"",
                    width: 1512.0,
                    height: 982.0,
                },
                FramePreset {
                    id: "macbook-pro-16",
                    name: "MacBook Pro 16\"",
                    width: 1728.0,
                    height: 1117.0,
                },
                FramePreset {
                    id: "desktop",
                    name: "Desktop",
                    width: 1440.0,
                    height: 1024.0,
                },
                FramePreset {
                    id: "wireframe",
                    name: "Wireframe",
                    width: 1440.0,
                    height: 1024.0,
                },
                FramePreset {
                    id: "tv",
                    name: "TV",
                    width: 1280.0,
                    height: 720.0,
                },
            ],
        },
        FramePresetCategory {
            id: FramePresetCategoryId::Presentation,
            label_key: FramePresetCategoryLabelKey::FramePresetCategoryPresentation,
            presets: vec![
                FramePreset {
                    id: "slide-16-9",
                    name: "Slide 16:9",
                    width: 1920.0,
                    height: 1080.0,
                },
                FramePreset {
                    id: "slide-4-3",
                    name: "Slide 4:3",
                    width: 1024.0,
                    height: 768.0,
                },
            ],
        },
        FramePresetCategory {
            id: FramePresetCategoryId::Watch,
            label_key: FramePresetCategoryLabelKey::FramePresetCategoryWatch,
            presets: vec![
                FramePreset {
                    id: "apple-watch-series-10-42",
                    name: "Apple Watch Series 10 42mm",
                    width: 187.0,
                    height: 223.0,
                },
                FramePreset {
                    id: "apple-watch-series-10-46",
                    name: "Apple Watch Series 10 46mm",
                    width: 208.0,
                    height: 248.0,
                },
                FramePreset {
                    id: "apple-watch-41",
                    name: "Apple Watch 41mm",
                    width: 176.0,
                    height: 215.0,
                },
                FramePreset {
                    id: "apple-watch-45",
                    name: "Apple Watch 45mm",
                    width: 198.0,
                    height: 242.0,
                },
                FramePreset {
                    id: "apple-watch-44",
                    name: "Apple Watch 44mm",
                    width: 184.0,
                    height: 224.0,
                },
                FramePreset {
                    id: "apple-watch-40",
                    name: "Apple Watch 40mm",
                    width: 162.0,
                    height: 197.0,
                },
            ],
        },
        FramePresetCategory {
            id: FramePresetCategoryId::Paper,
            label_key: FramePresetCategoryLabelKey::FramePresetCategoryPaper,
            presets: vec![
                FramePreset {
                    id: "a4",
                    name: "A4",
                    width: 595.0,
                    height: 842.0,
                },
                FramePreset {
                    id: "a5",
                    name: "A5",
                    width: 420.0,
                    height: 595.0,
                },
                FramePreset {
                    id: "a6",
                    name: "A6",
                    width: 297.0,
                    height: 420.0,
                },
                FramePreset {
                    id: "letter",
                    name: "Letter",
                    width: 612.0,
                    height: 792.0,
                },
                FramePreset {
                    id: "tabloid",
                    name: "Tabloid",
                    width: 792.0,
                    height: 1224.0,
                },
            ],
        },
        FramePresetCategory {
            id: FramePresetCategoryId::SocialMedia,
            label_key: FramePresetCategoryLabelKey::FramePresetCategorySocialMedia,
            presets: vec![
                FramePreset {
                    id: "twitter-post",
                    name: "Twitter post",
                    width: 1200.0,
                    height: 675.0,
                },
                FramePreset {
                    id: "twitter-header",
                    name: "Twitter header",
                    width: 1500.0,
                    height: 500.0,
                },
                FramePreset {
                    id: "facebook-post",
                    name: "Facebook post",
                    width: 1200.0,
                    height: 630.0,
                },
                FramePreset {
                    id: "facebook-cover",
                    name: "Facebook cover",
                    width: 820.0,
                    height: 312.0,
                },
                FramePreset {
                    id: "instagram-post",
                    name: "Instagram post",
                    width: 1080.0,
                    height: 1350.0,
                },
                FramePreset {
                    id: "instagram-story",
                    name: "Instagram story",
                    width: 1080.0,
                    height: 1920.0,
                },
                FramePreset {
                    id: "dribbble-shot",
                    name: "Dribbble shot",
                    width: 400.0,
                    height: 300.0,
                },
                FramePreset {
                    id: "dribbble-shot-hd",
                    name: "Dribbble shot HD",
                    width: 800.0,
                    height: 600.0,
                },
                FramePreset {
                    id: "linkedin-cover",
                    name: "LinkedIn cover",
                    width: 1584.0,
                    height: 396.0,
                },
            ],
        },
        FramePresetCategory {
            id: FramePresetCategoryId::FigmaCommunity,
            label_key: FramePresetCategoryLabelKey::FramePresetCategoryFigmaCommunity,
            presets: vec![
                FramePreset {
                    id: "plugin-icon",
                    name: "Plugin icon",
                    width: 128.0,
                    height: 128.0,
                },
                FramePreset {
                    id: "profile-banner",
                    name: "Profile banner",
                    width: 1680.0,
                    height: 240.0,
                },
                FramePreset {
                    id: "plugin-file-cover",
                    name: "Plugin / file cover",
                    width: 1920.0,
                    height: 1080.0,
                },
            ],
        },
        FramePresetCategory {
            id: FramePresetCategoryId::Archive,
            label_key: FramePresetCategoryLabelKey::FramePresetCategoryArchive,
            presets: vec![
                FramePreset {
                    id: "iphone-13-mini",
                    name: "iPhone 13 mini",
                    width: 375.0,
                    height: 812.0,
                },
                FramePreset {
                    id: "iphone-se",
                    name: "iPhone SE",
                    width: 320.0,
                    height: 568.0,
                },
                FramePreset {
                    id: "iphone-13-pro-max",
                    name: "iPhone 13 Pro Max",
                    width: 428.0,
                    height: 926.0,
                },
                FramePreset {
                    id: "iphone-13-pro",
                    name: "iPhone 13 / 13 Pro",
                    width: 390.0,
                    height: 844.0,
                },
                FramePreset {
                    id: "iphone-11-pro-max",
                    name: "iPhone 11 Pro Max",
                    width: 414.0,
                    height: 896.0,
                },
                FramePreset {
                    id: "iphone-11-pro-x",
                    name: "iPhone 11 Pro / X",
                    width: 375.0,
                    height: 812.0,
                },
                FramePreset {
                    id: "iphone-8-plus",
                    name: "iPhone 8 Plus",
                    width: 414.0,
                    height: 736.0,
                },
                FramePreset {
                    id: "iphone-8",
                    name: "iPhone 8",
                    width: 375.0,
                    height: 667.0,
                },
                FramePreset {
                    id: "android-small",
                    name: "Android Small",
                    width: 360.0,
                    height: 640.0,
                },
                FramePreset {
                    id: "android-large",
                    name: "Android Large",
                    width: 360.0,
                    height: 800.0,
                },
                FramePreset {
                    id: "google-pixel-2",
                    name: "Google Pixel 2",
                    width: 411.0,
                    height: 731.0,
                },
                FramePreset {
                    id: "google-pixel-2-xl",
                    name: "Google Pixel 2 XL",
                    width: 411.0,
                    height: 823.0,
                },
                FramePreset {
                    id: "ipad-mini-5",
                    name: "iPad mini 5",
                    width: 768.0,
                    height: 1024.0,
                },
                FramePreset {
                    id: "surface-pro-4",
                    name: "Surface Pro 4",
                    width: 1368.0,
                    height: 912.0,
                },
                FramePreset {
                    id: "macbook",
                    name: "MacBook",
                    width: 1152.0,
                    height: 700.0,
                },
                FramePreset {
                    id: "macbook-pro",
                    name: "MacBook Pro",
                    width: 1440.0,
                    height: 900.0,
                },
                FramePreset {
                    id: "surface-book",
                    name: "Surface Book",
                    width: 1500.0,
                    height: 1000.0,
                },
                FramePreset {
                    id: "apple-watch-42",
                    name: "Apple Watch 42mm",
                    width: 156.0,
                    height: 195.0,
                },
                FramePreset {
                    id: "apple-watch-38",
                    name: "Apple Watch 38mm",
                    width: 136.0,
                    height: 170.0,
                },
                FramePreset {
                    id: "imac",
                    name: "iMac",
                    width: 1280.0,
                    height: 720.0,
                },
                FramePreset {
                    id: "macintosh-128k",
                    name: "Macintosh 128k",
                    width: 512.0,
                    height: 342.0,
                },
            ],
        },
    ]
}

/// `FRAME_PRESET_CATEGORIES`.
pub fn frame_preset_categories() -> &'static [FramePresetCategory] {
    static CATEGORIES: std::sync::OnceLock<Vec<FramePresetCategory>> = std::sync::OnceLock::new();
    CATEGORIES.get_or_init(base_categories)
}

fn unique_preset_categories_by_size(
    categories: &[FramePresetCategory],
) -> Vec<FramePresetCategory> {
    let mut seen_sizes: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for category in categories {
        let mut presets = Vec::new();
        for preset in &category.presets {
            let size = format!("{}x{}", js_number(preset.width), js_number(preset.height));
            if seen_sizes.contains(&size) {
                continue;
            }
            seen_sizes.push(size);
            presets.push(*preset);
        }
        if !presets.is_empty() {
            out.push(FramePresetCategory {
                id: category.id,
                label_key: category.label_key,
                presets,
            });
        }
    }
    out
}

/// `String(number)`, as the size key joins it.
fn js_number(value: f64) -> String {
    core_web_font::js_number(value)
}

/// `FRAME_RESIZE_PRESET_CATEGORIES`.
pub fn frame_resize_preset_categories() -> &'static [FramePresetCategory] {
    static CATEGORIES: std::sync::OnceLock<Vec<FramePresetCategory>> = std::sync::OnceLock::new();
    CATEGORIES.get_or_init(|| unique_preset_categories_by_size(frame_preset_categories()))
}

/// `FRAME_RESIZE_PRESETS`.
pub fn frame_resize_presets() -> Vec<FramePreset> {
    frame_resize_preset_categories()
        .iter()
        .flat_map(|category| category.presets.iter().copied())
        .collect()
}

fn find_preset(
    presets: &[FramePreset],
    width: f64,
    height: f64,
    preferred_name: Option<&str>,
) -> Option<FramePreset> {
    let matches: Vec<FramePreset> = presets
        .iter()
        .copied()
        .filter(|preset| preset.width == width && preset.height == height)
        .collect();
    if let Some(name) = preferred_name
        && let Some(preset) = matches.iter().find(|preset| preset.name == name)
    {
        return Some(*preset);
    }
    matches.first().copied()
}

/// `findFrameResizePreset(width, height, preferredName?)`.
pub fn find_frame_resize_preset(
    width: f64,
    height: f64,
    preferred_name: Option<&str>,
) -> Option<FramePreset> {
    find_preset(&frame_resize_presets(), width, height, preferred_name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resize_presets_drop_duplicate_sizes_in_category_order() {
        let all = frame_resize_presets();
        let mut sizes: Vec<String> = all
            .iter()
            .map(|preset| format!("{}x{}", preset.width, preset.height))
            .collect();
        let count = sizes.len();
        sizes.sort();
        sizes.dedup();
        assert_eq!(sizes.len(), count);
        assert_eq!(
            frame_resize_preset_categories()[0].presets[0].id,
            "iphone-17"
        );
    }

    #[test]
    fn finds_a_preset_by_size_and_preferred_name() {
        assert_eq!(
            find_frame_resize_preset(402.0, 874.0, None).map(|p| p.id),
            Some("iphone-17")
        );
        assert_eq!(
            find_frame_resize_preset(393.0, 852.0, Some("nope")).map(|p| p.id),
            Some("iphone-16")
        );
        assert_eq!(find_frame_resize_preset(123.0, 456.0, None), None);
    }
}
