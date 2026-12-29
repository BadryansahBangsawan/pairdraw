use std::fs;
use std::path::PathBuf;

use desktop_services::settings_file::{SettingsFile, Values};

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let folder =
            std::env::temp_dir().join(format!("pairdraw-settings-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    fn file(&self) -> PathBuf {
        self.0.join("local-storage.json")
    }

    fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn values(pairs: &[(&str, &str)]) -> Values {
    pairs
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).into()))
        .collect()
}

#[test]
fn values_come_back_and_nothing_else_stays() {
    let scratch = Scratch::new("back");
    let path = scratch.0.join("new/local-storage.json");
    let (mut file, found) = SettingsFile::open(path.clone());
    assert!(found.is_empty());
    file.store(&mut values(&[("a", "1")])).unwrap();
    file.store(&mut values(&[("b", "2")])).unwrap();
    assert_eq!(SettingsFile::open(path).1, values(&[("b", "2")]));
    let folder = scratch.0.join("new");
    assert_eq!(fs::read_dir(folder).unwrap().count(), 1);
}

#[test]
fn a_damaged_file_is_kept_beside_the_new_one() {
    let scratch = Scratch::new("damaged");
    let halves = ["{\"pairdraw:theme\":\"li", "[1]"];
    for half in halves {
        fs::write(scratch.file(), half).unwrap();
        let (mut file, found) = SettingsFile::open(scratch.file());
        assert!(found.is_empty() && file.unread().is_none());
        // Reading alone changes nothing.
        assert_eq!(fs::read_to_string(scratch.file()).unwrap(), half);
        file.store(&mut values(&[("a", "1")])).unwrap();
        file.store(&mut values(&[("a", "2")])).unwrap();
    }
    let [one, two, now] = [".damaged", ".damaged-2", ""].map(|ending| {
        fs::read_to_string(scratch.0.join(format!("local-storage.json{ending}"))).unwrap()
    });
    assert_eq!([one, two], halves);
    assert_eq!(
        serde_json::from_str::<Values>(&now).unwrap(),
        values(&[("a", "2")])
    );
    assert_eq!(scratch.names().len(), 3);
}

#[test]
fn a_file_that_cannot_be_read_is_not_written_over() {
    let scratch = Scratch::new("unread");
    // A folder in its place cannot be read as a file, on any system and by any user.
    fs::create_dir(scratch.file()).unwrap();
    let (mut file, found) = SettingsFile::open(scratch.file());
    assert!(found.is_empty() && file.unread().is_some());
    let mut new = values(&[("a", "new")]);
    assert!(file.store(&mut new).is_err());
    assert_eq!(scratch.names(), ["local-storage.json"]);

    // Once it can be read, what it holds stays.
    fs::remove_dir(scratch.file()).unwrap();
    fs::write(scratch.file(), r#"{"a":"old","b":"2"}"#).unwrap();
    file.store(&mut new).unwrap();
    let both = values(&[("a", "new"), ("b", "2")]);
    assert_eq!(
        (&new, SettingsFile::open(scratch.file()).1),
        (&both, both.clone())
    );
}
