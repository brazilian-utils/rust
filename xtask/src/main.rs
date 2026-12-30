//! Generates the tables in `src/data` from their official sources.
//!
//! ```text
//! cargo run --manifest-path xtask/Cargo.toml -- all
//! cargo run --manifest-path xtask/Cargo.toml -- municipality_area_codes
//! cargo run --manifest-path xtask/Cargo.toml -- --from ~/Downloads municipality_area_codes
//! ```
//!
//! `--from` reads the files from a folder instead of downloading them, for when a source refuses
//! automated requests. Each generator names the file it looks for.

mod banks;
mod cbo;
mod cest;
mod cfop;
mod cid10;
mod dataset;
mod ibs_cbs;
mod isbn_ranges;
mod legal_natures;
mod markup;
mod municipalities;
mod municipality_area_codes;
mod nbs;
mod ncm;
mod service_items;
mod sheet;
mod source;

use dataset::Dataset;
use source::Source;
use std::path::PathBuf;
use std::process::ExitCode;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

type Generator = fn(&Source) -> Result<Vec<Dataset>>;

const GENERATORS: &[(&str, Generator)] = &[
    ("banks", banks::generate),
    ("cbo", cbo::generate),
    ("cest", cest::generate),
    ("cfop", cfop::generate),
    ("cid10", cid10::generate),
    ("ibs_cbs", ibs_cbs::generate),
    ("isbn_ranges", isbn_ranges::generate),
    ("legal_natures", legal_natures::generate),
    ("municipalities", municipalities::generate),
    ("municipality_area_codes", municipality_area_codes::generate),
    ("nbs", nbs::generate),
    ("ncm", ncm::generate),
    ("service_items", service_items::generate),
];

fn run(mut args: Vec<String>) -> Result<()> {
    let mut source = Source::Official;

    if args.first().is_some_and(|arg| arg == "--from") {
        let folder = args.get(1).ok_or("--from needs a folder")?;
        source = Source::Folder(PathBuf::from(folder));
        args.drain(..2);
    }

    let names: Vec<&str> = GENERATORS.iter().map(|(name, _)| *name).collect();

    if args.is_empty() {
        return Err(format!("say which table to generate: all, {}", names.join(", ")).into());
    }

    if let Some(unknown) = args
        .iter()
        .find(|arg| *arg != "all" && !names.contains(&arg.as_str()))
    {
        return Err(format!("no table is named {unknown}: all, {}", names.join(", ")).into());
    }

    let mut failed = Vec::new();

    for (name, generate) in GENERATORS {
        if !args.iter().any(|arg| arg == "all" || arg == name) {
            continue;
        }

        if let Err(error) = generate(&source).and_then(|datasets| dataset::write_all(&datasets)) {
            eprintln!("{name}: {error}");
            failed.push(*name);
        }
    }

    if failed.is_empty() {
        Ok(())
    } else {
        Err(format!("not generated: {}", failed.join(", ")).into())
    }
}

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_run_rejects_bad_arguments() {
        assert!(run(vec![]).is_err());
        assert!(run(vec!["--from".to_string()]).is_err());
        assert!(run(vec!["unknown".to_string()]).is_err());
    }
}
