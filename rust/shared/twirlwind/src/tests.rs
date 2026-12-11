use super::*;

fn plain() -> Options {
    Options::default()
}

#[test]
fn spacing_and_arbitrary_widths() {
    assert_eq!(twirl("width: 16px", &plain()), "w-4");
    assert_eq!(twirl("width: 37px", &plain()), "w-[37px]");
    assert_eq!(twirl("width: 1px", &plain()), "w-px");
    assert_eq!(twirl("width: -16px", &plain()), "-w-4");
    assert_eq!(twirl("width: 12.5rem", &plain()), "w-50");
}

#[test]
fn compression_matches_the_four_sided_utilities() {
    assert_eq!(
        twirl(
            "padding-top: 12px; padding-right: 12px; padding-bottom: 12px; padding-left: 12px",
            &plain()
        ),
        "p-3"
    );
    assert_eq!(twirl("row-gap: 16px; column-gap: 16px", &plain()), "gap-4");
    assert_eq!(
        twirl(
            "border-top-left-radius: 8px; border-top-right-radius: 8px; border-bottom-right-radius: 8px; border-bottom-left-radius: 8px",
            &plain()
        ),
        "rounded-lg"
    );
}

#[test]
fn colors_normalize_to_the_v3_palette() {
    assert_eq!(twirl("background-color: #ff0000", &plain()), "bg-[#ff0000]");
    assert_eq!(twirl("color: rgb(0 0 0 / 50%)", &plain()), "text-black/50");
    assert_eq!(twirl("color: #ABCDEF", &plain()), "text-[#ABCDEF]");
    assert_eq!(
        twirl("background-color: #fafafa", &plain()),
        "bg-neutral-50"
    );
}

#[test]
fn shorthands_expand_before_conversion() {
    assert_eq!(twirl("margin: 4px 8px", &plain()), "my-1 mx-2");
    assert_eq!(
        twirl("border: 1px solid #000000", &plain()),
        "border border-black border-solid"
    );
    assert_eq!(
        twirl("transition: opacity 200ms ease", &plain()),
        "transition-opacity duration-200 ease-in-out"
    );
    assert_eq!(
        twirl("font: italic 600 16px/1.5 Geist, sans-serif", &plain()),
        "text-base font-semibold leading-normal italic font-[Geist,_sans-serif]"
    );
}

#[test]
fn theme_variables_become_utilities() {
    let options = Options {
        theme_variables: vec!["--color-mint-500".to_owned(), "--spacing-gutter".to_owned()],
        ..Options::default()
    };
    assert_eq!(
        twirl("background-color: var(--color-mint-500)", &options),
        "bg-mint-500"
    );
    assert_eq!(
        twirl("padding: var(--spacing-gutter)", &options),
        "p-gutter"
    );
    assert_eq!(
        twirl("color: var(--brand-outline)", &options),
        "text-(--brand-outline)"
    );
}

#[test]
fn important_and_arbitrary_properties() {
    assert_eq!(twirl("width: 16px !important", &plain()), "!w-4");
    assert_eq!(twirl("some-unknown: 3px", &plain()), "[some-unknown:3px]");
    let none = Options {
        allow_arbitrary_properties: Some(false),
        ..Options::default()
    };
    assert_eq!(twirl("some-unknown: 3px", &none), "");
}

#[test]
fn theme_colors_are_matched_by_normalized_value() {
    let options = Options {
        theme_colors: vec![("brand".to_owned(), "#ff0000".to_owned())],
        ..Options::default()
    };
    assert_eq!(twirl("background-color: #ff0000", &options), "bg-brand");
}
