//! Command line front end for the hex dump renderer.

use std::env;
use std::fs::File;
use std::io::{self, Write};
use std::process::ExitCode;

use hexd::{dump, validate, DumpOptions, DumpStats};

const USAGE: &str = "\
usage: hexd <file> [options]

  <file>          path to read, or - for standard input
  --width N       bytes per line, 1-64 (default 16)
  --group N       bytes per hex group (default 1)
  --start N       offset of the first byte, decimal or 0x hex
  -h, --help      show this message
";

struct Config {
    path: String,
    options: DumpOptions,
}

fn parse_number(raw: &str) -> Option<u64> {
    match raw.strip_prefix("0x").or_else(|| raw.strip_prefix("0X")) {
        Some(hex) => u64::from_str_radix(hex, 16).ok(),
        None => raw.parse::<u64>().ok(),
    }
}

fn parse_args(args: Vec<String>) -> Result<Option<Config>, String> {
    let mut path: Option<String> = None;
    let mut options = DumpOptions::default();
    let mut rest = args.into_iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "-h" | "--help" => return Ok(None),
            "--width" | "--group" | "--start" => {
                let raw = rest.next().ok_or_else(|| format!("{arg} needs a value"))?;
                let value = parse_number(&raw)
                    .ok_or_else(|| format!("{arg} expects a number, got {raw}"))?;
                match arg.as_str() {
                    "--width" => {
                        options.width = usize::try_from(value)
                            .map_err(|_| "--width is too large".to_string())?
                    }
                    "--group" => {
                        options.group = usize::try_from(value)
                            .map_err(|_| "--group is too large".to_string())?
                    }
                    _ => options.start_offset = value,
                }
            }
            other if other.starts_with("--") => return Err(format!("unknown option {other}")),
            other => {
                if path.replace(other.to_string()).is_some() {
                    return Err("only one input path is accepted".to_string());
                }
            }
        }
    }
    let path = path.ok_or_else(|| "missing input path".to_string())?;
    validate(&options).map_err(|err| err.to_string())?;
    Ok(Some(Config { path, options }))
}

fn render(config: &Config, out: &mut impl Write) -> io::Result<DumpStats> {
    match config.path.as_str() {
        "-" => dump(io::stdin().lock(), out, &config.options),
        path => dump(File::open(path)?, out, &config.options),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let config = match parse_args(args) {
        Ok(Some(config)) => config,
        Ok(None) => {
            print!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Err(message) => {
            eprintln!("hexd: {message}");
            eprint!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    let result = match render(&config, &mut out) {
        Ok(stats) => out.flush().map(|()| stats),
        Err(err) => Err(err),
    };
    match result {
        Ok(_) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("hexd: {err}");
            ExitCode::from(1)
        }
    }
}
