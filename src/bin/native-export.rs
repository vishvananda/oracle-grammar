//! Original Scryfall bulk JSON -> one explicit native outcome per face.
use oracle_ir_grammar::{corpus, engine::Engine, export, vocabulary::CustomVocabulary};
use std::ffi::OsString;
use std::io::{BufWriter, Write};

fn load(options: &[OsString]) -> Result<Engine, String> {
    match options {
        [] => Engine::load(),
        #[cfg(feature = "compiled-grammar")]
        [flag, path] if flag == "--compiled-table" => {
            let file = std::fs::File::open(path).map_err(|error| error.to_string())?;
            Engine::from_compiled_reader(file)
        }
        _ => Err(usage().into()),
    }
}

fn usage() -> &'static str {
    if cfg!(feature = "compiled-grammar") {
        "usage: native-export <scryfall-oracle.json> <outcomes.jsonl> [--compiled-table <file> | --custom-vocabulary <file>]"
    } else {
        "usage: native-export <scryfall-oracle.json> <outcomes.jsonl> [--custom-vocabulary <file>]"
    }
}

fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [input, output, options @ ..] = args.as_slice() else {
        return Err(usage().into());
    };
    let bytes = std::fs::read(input).map_err(|e| e.to_string())?;
    let records: Vec<oracle_ir_grammar::model::value::Value> =
        serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let (engine, faces) = match options {
        [flag, path] if flag == "--custom-vocabulary" => {
            let file = std::fs::File::open(path).map_err(|error| error.to_string())?;
            let vocabulary = CustomVocabulary::from_json(file)?;
            let engine = Engine::load_custom(&vocabulary)?;
            (
                engine,
                export::scryfall_with_vocabulary(&records, &vocabulary)?,
            )
        }
        _ => (load(options)?, export::scryfall(&records)?),
    };
    let outcomes = corpus::parallel(&faces, |face| export::outcome(&engine, face))?;
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)
        .map_err(|e| e.to_string())?;
    let mut stream = BufWriter::new(file);
    for row in outcomes {
        serde_json::to_writer(&mut stream, &row).map_err(|e| e.to_string())?;
        stream.write_all(b"\n").map_err(|e| e.to_string())?;
    }
    stream.flush().map_err(|e| e.to_string())
}
fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
