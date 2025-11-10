use std::io;
use std::env;
mod algorithm;
use algorithm::{Crc13, print_usage, process_file};

fn main() -> io::Result<()> {
    let args: Vec<String> = env::args().collect();
    if args.len() != 2 {
        print_usage(&args[0]);
        std::process::exit(1);
    }
    let path = std::path::Path::new(&args[1]);
    if !path.exists(){
        eprintln!("File not found: {}", path.display());
        std::process::exit(2);
    }
    process_file(path)
}
