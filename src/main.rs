//! The `strongs` command: `strongs H430`, `strongs G26 --json`, `strongs search agape`.

use std::io;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let data = std::env::var("STRONGS_DATA").ok();
    let status = strongs::cli::run(
        &args,
        data.as_deref(),
        &mut io::stdout().lock(),
        &mut io::stderr().lock(),
    );
    ExitCode::from(status)
}
