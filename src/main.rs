use std::path::PathBuf;
use std::process::ExitCode;

use platonic_types::grammar::GRAMMAR_REF;
use platonic_types::{check_dir, emit_to_dir};

fn print_usage() {
    eprintln!(
        "platonic — agent-native polyglot contract compiler\n\n\
USAGE:\n  \
  platonic emit <schema.pt> --out <dir>   Generate rust/, ts/, sql/, and vectors/\n  \
  platonic check <schema.pt> --out <dir>  Verify generated files have not drifted\n  \
  platonic grammar                        Print compact .pt syntax reference\n  \
  platonic --help                         Show this help"
    );
}

fn parse_schema_and_out(args: &[String]) -> Result<(PathBuf, PathBuf), String> {
    let mut schema: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out" | "-o" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| "missing directory after `--out`".to_string())?;
                out = Some(PathBuf::from(val));
            }
            flag if flag.starts_with('-') => {
                return Err(format!("unknown flag `{flag}`"));
            }
            positional => {
                if schema.is_some() {
                    return Err(format!("unexpected extra argument `{positional}`"));
                }
                schema = Some(PathBuf::from(positional));
            }
        }
        i += 1;
    }

    let schema = schema.ok_or_else(|| "missing <schema.pt> path".to_string())?;
    let out = out.ok_or_else(|| "missing `--out <dir>`".to_string())?;
    Ok((schema, out))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || matches!(args[0].as_str(), "--help" | "-h" | "help") {
        print_usage();
        return ExitCode::SUCCESS;
    }

    match args[0].as_str() {
        "grammar" => {
            print!("{GRAMMAR_REF}");
            ExitCode::SUCCESS
        }
        "emit" => match parse_schema_and_out(&args[1..]) {
            Ok((schema, out)) => match emit_to_dir(&schema, &out) {
                Ok(bundle) => {
                    for (rel, _) in bundle.files() {
                        println!("wrote {}/{}", out.display(), rel);
                    }
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("{err}");
                    ExitCode::FAILURE
                }
            },
            Err(msg) => {
                eprintln!("error: {msg}");
                print_usage();
                ExitCode::from(2)
            }
        },
        "check" => match parse_schema_and_out(&args[1..]) {
            Ok((schema, out)) => match check_dir(&schema, &out) {
                Ok(report) if report.drifted_files.is_empty() => {
                    println!("ok: all generated files in {} match {}", out.display(), schema.display());
                    ExitCode::SUCCESS
                }
                Ok(report) => {
                    for p in &report.drifted_files {
                        eprintln!("drift: {}", p.display());
                    }
                    eprintln!(
                        "Direct edit or drift detected. Edit {} and run: platonic emit {} --out {}",
                        schema.display(),
                        schema.display(),
                        out.display()
                    );
                    ExitCode::FAILURE
                }
                Err(err) => {
                    eprintln!("{err}");
                    ExitCode::FAILURE
                }
            },
            Err(msg) => {
                eprintln!("error: {msg}");
                print_usage();
                ExitCode::from(2)
            }
        },
        other => {
            eprintln!("error: unknown subcommand `{other}`");
            print_usage();
            ExitCode::from(2)
        }
    }
}
