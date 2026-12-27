//! What the file dialogs of Linux leave to the app: they tell `.PNG` from `.png`, and give a typed name no ending.

use std::path::PathBuf;

use rfd::FileDialog;

pub(super) trait Files: Sized {
    /// `add_filter`, which also shows files whose ending is in capitals.
    fn files(self, label: impl Into<String>, extensions: &[&str]) -> Self;
    /// `save_file`, with one of `extensions` at the end of the name.
    fn save_as(self, extensions: &[&str]) -> Option<PathBuf>;
}

impl Files for FileDialog {
    fn files(self, label: impl Into<String>, extensions: &[&str]) -> Self {
        let mut shown: Vec<String> = extensions.iter().map(ToString::to_string).collect();
        if cfg!(target_os = "linux") {
            shown.extend(extensions.iter().map(|ending| ending.to_uppercase()));
        }
        self.add_filter(label, &shown)
    }

    fn save_as(self, extensions: &[&str]) -> Option<PathBuf> {
        let path = self.save_file()?;
        Some(if cfg!(target_os = "linux") {
            with_ending(path, extensions)
        } else {
            path
        })
    }
}

fn with_ending(path: PathBuf, extensions: &[&str]) -> PathBuf {
    let ends = path.extension().is_some_and(|ending| {
        extensions
            .iter()
            .any(|known| ending.eq_ignore_ascii_case(known))
    });
    let (false, Some(first), Some(name)) = (ends, extensions.first(), path.file_name()) else {
        return path;
    };
    let name = name.to_string_lossy();
    let mut named = path.with_file_name(format!("{name}.{first}"));
    // The dialog asked about replacing the name as it was typed, not about this one.
    let mut count = 2;
    while named.exists() {
        named = path.with_file_name(format!("{name} {count}.{first}"));
        count += 1;
    }
    named
}

#[cfg(test)]
mod tests {
    use super::with_ending;

    #[test]
    fn a_saved_name_gets_its_ending_and_replaces_nothing() {
        let folder = std::env::temp_dir().join(format!("pairdraw-ending-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let named = |name: &str| {
            let path = with_ending(folder.join(name), &["fig", "pen"]);
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default()
        };
        assert_eq!(named("a"), "a.fig");
        assert_eq!(named("a.PEN"), "a.PEN");
        assert_eq!(named("v1.2"), "v1.2.fig");
        std::fs::write(folder.join("a.fig"), b"kept").expect("a file");
        assert_eq!(named("a"), "a 2.fig");
        assert_eq!(named("a.fig"), "a.fig");
        std::fs::remove_dir_all(&folder).expect("cleaned up");
    }
}
