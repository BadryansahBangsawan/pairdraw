//! Puts a package in the place of an installed Pairdraw, for real. It changes the computer it runs
//! on, so only the workflow runs it: `INSTALLED` is the older version's program, `PACKAGE` the
//! newer version's package and `KIND` the end of the feed's name for it.

use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};

use app_update::{Place, platform};

#[test]
#[ignore = "replaces the installed app"]
fn an_installed_version_is_replaced() {
    let given = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name} is missing"));
    let program = PathBuf::from(given("INSTALLED"));
    let package = fs::read(given("PACKAGE")).expect("the package");
    let old = fs::read(&program).expect("the installed program");

    let place = Place::of(&program).expect("an installed app");
    assert_eq!(
        place.platform(),
        format!("{}-{}", platform(), given("KIND"))
    );
    let rest = place.install(&package).expect("installed");
    rest.finish(false).expect("the app ends");

    // On Windows the installer runs on by itself.
    let start = Instant::now();
    loop {
        // The file is away or locked for a moment.
        if fs::read(&program).is_ok_and(|now| now.starts_with(&old[..2]) && now != old) {
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(180),
            "the old version is still there"
        );
        std::thread::sleep(Duration::from_millis(500));
    }
    assert_eq!(Place::of(&program), Some(place));
}
