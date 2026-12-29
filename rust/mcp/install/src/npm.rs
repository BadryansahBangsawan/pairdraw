//! Recognises an entry that starts the npm package `@pairdraw/mcp`, which the app now ships
//! itself, or a copy of its stdio program somewhere else.

const PACKAGE: &str = "@pairdraw/mcp";
/// The stdio program's names: the npm package's and the beside build's.
const PROGRAMS: [&str; 2] = ["pairdraw-mcp", "pairdraw-native-mcp"];
/// The package's other programs, which are not the stdio server.
const OTHERS: [&str; 2] = ["pairdraw-mcp-http", "pairdraw-connect"];
/// The programs that start a package or a script for a client.
const RUNNERS: [&str; 8] = ["npx", "bunx", "npm", "pnpm", "yarn", "bun", "node", "cmd"];

/// The file name of `path` without a Windows extension, in lower case.
fn program_name(path: &str) -> String {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let name = name.to_ascii_lowercase();
    [".cmd", ".exe", ".bat", ".ps1"]
        .iter()
        .find_map(|extension| name.strip_suffix(extension))
        .unwrap_or(&name)
        .to_owned()
}

fn is_package(arg: &str) -> bool {
    arg.strip_prefix(PACKAGE)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('@'))
}

/// Whether `command` with `args` starts the package's stdio server.
pub fn starts_npm_package(command: &str, args: &[String]) -> bool {
    let names = |name: &str, list: &[&str]| list.contains(&name);
    let program = program_name(command);
    if names(&program, &PROGRAMS) {
        return true;
    }
    if !names(&program, &RUNNERS) || args.iter().any(|arg| names(&program_name(arg), &OTHERS)) {
        return false;
    }
    args.iter().any(|arg| {
        is_package(arg)
            || names(&program_name(arg), &PROGRAMS)
            || arg
                .replace('\\', "/")
                .ends_with("@pairdraw/mcp/dist/stdio.mjs")
    })
}
