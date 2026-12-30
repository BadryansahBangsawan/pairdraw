//! The program carries FreeType, WebP and SQLite of its own, and on Linux the window system and the browser bring
//! theirs. A function the program exports takes the place of the system's in every library of the process, but only that
//! function: the browser would open a database with our SQLite and close it with the system's.
#![cfg(target_os = "linux")]

/// The names an ELF file of 64 bits offers to the libraries beside it.
fn exported(file: &[u8]) -> Vec<String> {
    let number = |at: usize, size: usize| {
        let mut bytes = [0; 8];
        bytes[..size].copy_from_slice(&file[at..at + size]);
        usize::try_from(u64::from_le_bytes(bytes)).expect("a place in the file")
    };
    assert_eq!(&file[..6], b"\x7fELF\x02\x01", "an ELF file of 64 bits");
    let (table, size, count) = (number(0x28, 8), number(0x3a, 2), number(0x3c, 2));
    let section = |index: usize| {
        assert!(index < count);
        table + index * size
    };
    const DYNAMIC_SYMBOLS: usize = 11;
    let symbols = (0..count)
        .map(section)
        .find(|at| number(at + 4, 4) == DYNAMIC_SYMBOLS)
        .expect("a program with libraries");
    let names = number(section(number(symbols + 0x28, 4)) + 0x18, 8);
    let (from, length) = (number(symbols + 0x18, 8), number(symbols + 0x20, 8));
    (from..from + length)
        .step_by(24)
        // One without a section is asked for, not offered.
        .filter(|at| number(at + 6, 2) != 0)
        .map(|at| {
            let name = &file[names + number(at, 4)..];
            let end = name.iter().position(|byte| *byte == 0).expect("an end");
            String::from_utf8_lossy(&name[..end]).into_owned()
        })
        .collect()
}

#[test]
fn the_program_replaces_no_function_of_the_systems_libraries() {
    let program = std::fs::read(env!("CARGO_BIN_EXE_pairdraw-desktop")).expect("the program");
    let exported = exported(&program);
    let own: Vec<_> = exported
        .iter()
        .filter(|name| {
            ["FT_", "TT_", "WebP", "sqlite3_", "hb_", "png_", "XML_"]
                .iter()
                .any(|library| name.starts_with(library))
        })
        .collect();
    assert!(own.is_empty(), "{} functions: {own:?}", own.len());
}
