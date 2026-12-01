//! Compile the complete grammar through the ordinary validated source loader.
use oracle_ir_grammar::engine::Engine;
use std::io::Write;

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [output] = args.as_slice() else {
        return Err("usage: compile-grammar output.table".into());
    };
    let bytes = Engine::load()?.compile_full()?;
    std::fs::File::create_new(output)
        .and_then(|mut file| file.write_all(&bytes))
        .map_err(|error| error.to_string())
}
