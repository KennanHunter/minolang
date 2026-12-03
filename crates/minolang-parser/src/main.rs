use std::time::Instant;
use std::{env, fs};

fn main() {
    // TODO: probably use clap here

    let args: Vec<String> = env::args().collect();

    let file_path = match &args.as_slice() {
        [_, name, ..] => name,
        [_] => todo!("Specify a file name"),
        [] => unreachable!(),
    };

    let source = if let Ok(file_contents) = read_file(file_path) {
        println!("Compiling file {}", file_path);
        file_contents
    } else {
        eprintln!("Failed to open file");
        return;
    };
}

fn read_file(path: &str) -> Result<String, std::io::Error> {
    fs::read_to_string(path)
}
