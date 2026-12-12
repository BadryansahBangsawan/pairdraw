//! `dist/common/doctype.js`.

use super::html::DocumentMode;

const VALID_DOCTYPE_NAME: &str = "html";

const QUIRKS_MODE_SYSTEM_ID: &str = "http://www.ibm.com/data/dtd/v11/ibmxhtml1-transitional.dtd";

/// `QUIRKS_MODE_PUBLIC_ID_PREFIXES` (`doctype.js:7-62`).
const QUIRKS_MODE_PUBLIC_ID_PREFIXES: &[&str] = &[
    "+//silmaril//dtd html pro v0r11 19970101//",
    "-//as//dtd html 3.0 aswedit + extensions//",
    "-//advasoft ltd//dtd html 3.0 aswedit + extensions//",
    "-//ietf//dtd html 2.0 level 1//",
    "-//ietf//dtd html 2.0 level 2//",
    "-//ietf//dtd html 2.0 strict level 1//",
    "-//ietf//dtd html 2.0 strict level 2//",
    "-//ietf//dtd html 2.0 strict//",
    "-//ietf//dtd html 2.0//",
    "-//ietf//dtd html 2.1e//",
    "-//ietf//dtd html 3.0//",
    "-//ietf//dtd html 3.2 final//",
    "-//ietf//dtd html 3.2//",
    "-//ietf//dtd html 3//",
    "-//ietf//dtd html level 0//",
    "-//ietf//dtd html level 1//",
    "-//ietf//dtd html level 2//",
    "-//ietf//dtd html level 3//",
    "-//ietf//dtd html strict level 0//",
    "-//ietf//dtd html strict level 1//",
    "-//ietf//dtd html strict level 2//",
    "-//ietf//dtd html strict level 3//",
    "-//ietf//dtd html strict//",
    "-//ietf//dtd html//",
    "-//metrius//dtd metrius presentational//",
    "-//microsoft//dtd internet explorer 2.0 html strict//",
    "-//microsoft//dtd internet explorer 2.0 html//",
    "-//microsoft//dtd internet explorer 2.0 tables//",
    "-//microsoft//dtd internet explorer 3.0 html strict//",
    "-//microsoft//dtd internet explorer 3.0 html//",
    "-//microsoft//dtd internet explorer 3.0 tables//",
    "-//netscape comm. corp.//dtd html//",
    "-//netscape comm. corp.//dtd strict html//",
    "-//o'reilly and associates//dtd html 2.0//",
    "-//o'reilly and associates//dtd html extended 1.0//",
    "-//o'reilly and associates//dtd html extended relaxed 1.0//",
    "-//sq//dtd html 2.0 hotmetal + extensions//",
    "-//softquad software//dtd hotmetal pro 6.0::19990601::extensions to html 4.0//",
    "-//softquad//dtd hotmetal pro 4.0::19971010::extensions to html 4.0//",
    "-//spyglass//dtd html 2.0 extended//",
    "-//sun microsystems corp.//dtd hotjava html//",
    "-//sun microsystems corp.//dtd hotjava strict html//",
    "-//w3c//dtd html 3 1995-03-24//",
    "-//w3c//dtd html 3.2 draft//",
    "-//w3c//dtd html 3.2 final//",
    "-//w3c//dtd html 3.2//",
    "-//w3c//dtd html 3.2s draft//",
    "-//w3c//dtd html 4.0 frameset//",
    "-//w3c//dtd html 4.0 transitional//",
    "-//w3c//dtd html experimental 19960712//",
    "-//w3c//dtd html experimental 970421//",
    "-//w3c//dtd w3 html//",
    "-//w3o//dtd w3 html 3.0//",
    "-//webtechs//dtd mozilla html 2.0//",
    "-//webtechs//dtd mozilla html//",
];

/// `QUIRKS_MODE_NO_SYSTEM_ID_PUBLIC_ID_PREFIXES` (`doctype.js:63-67`): the quirks prefixes plus
/// the two 4.01 ones.
const QUIRKS_MODE_NO_SYSTEM_ID_PUBLIC_ID_PREFIXES_EXTRA: &[&str] = &[
    "-//w3c//dtd html 4.01 frameset//",
    "-//w3c//dtd html 4.01 transitional//",
];

/// `QUIRKS_MODE_PUBLIC_IDS` (`doctype.js:68-72`).
const QUIRKS_MODE_PUBLIC_IDS: &[&str] = &[
    "-//w3o//dtd w3 html strict 3.0//en//",
    "-/w3c/dtd html 4.0 transitional/en",
    "html",
];

/// `LIMITED_QUIRKS_PUBLIC_ID_PREFIXES` (`doctype.js:73`).
const LIMITED_QUIRKS_PUBLIC_ID_PREFIXES: &[&str] = &[
    "-//w3c//dtd xhtml 1.0 frameset//",
    "-//w3c//dtd xhtml 1.0 transitional//",
];

/// `LIMITED_QUIRKS_WITH_SYSTEM_ID_PUBLIC_ID_PREFIXES` (`doctype.js:74-77`): the limited ones plus
/// the two 4.01 ones.
const LIMITED_QUIRKS_WITH_SYSTEM_ID_PUBLIC_ID_PREFIXES_EXTRA: &[&str] = &[
    "-//w3c//dtd html 4.01 frameset//",
    "-//w3c//dtd html 4.01 transitional//",
];

fn has_prefix(public_id: &str, prefixes: &[&str]) -> bool {
    prefixes.iter().any(|prefix| public_id.starts_with(prefix))
}

/// `getDocumentMode(token)` (`doctype.js:112-144`), taking the token's fields.
pub fn get_document_mode(
    name: &str,
    public_id: Option<&str>,
    system_id: Option<&str>,
) -> DocumentMode {
    if name != VALID_DOCTYPE_NAME {
        return DocumentMode::Quirks;
    }
    if let Some(system_id) = system_id
        && system_id.to_lowercase() == QUIRKS_MODE_SYSTEM_ID
    {
        return DocumentMode::Quirks;
    }
    let Some(public_id) = public_id else {
        return DocumentMode::NoQuirks;
    };
    let public_id = public_id.to_lowercase();
    if QUIRKS_MODE_PUBLIC_IDS.contains(&public_id.as_str()) {
        return DocumentMode::Quirks;
    }
    if system_id.is_none() {
        if has_prefix(&public_id, QUIRKS_MODE_PUBLIC_ID_PREFIXES)
            || has_prefix(
                &public_id,
                QUIRKS_MODE_NO_SYSTEM_ID_PUBLIC_ID_PREFIXES_EXTRA,
            )
        {
            return DocumentMode::Quirks;
        }
        if has_prefix(&public_id, LIMITED_QUIRKS_PUBLIC_ID_PREFIXES) {
            return DocumentMode::LimitedQuirks;
        }
    } else {
        if has_prefix(&public_id, QUIRKS_MODE_PUBLIC_ID_PREFIXES) {
            return DocumentMode::Quirks;
        }
        if has_prefix(&public_id, LIMITED_QUIRKS_PUBLIC_ID_PREFIXES)
            || has_prefix(
                &public_id,
                LIMITED_QUIRKS_WITH_SYSTEM_ID_PUBLIC_ID_PREFIXES_EXTRA,
            )
        {
            return DocumentMode::LimitedQuirks;
        }
    }
    DocumentMode::NoQuirks
}
