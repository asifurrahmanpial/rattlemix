// rattlemix: Repomix's packer, ported to Rattle.
//
// It walks a folder, applies Repomix's default ignore list and the folder's `.gitignore`,
// `.ignore` and `.repomixignore` files, skips binary files, and writes one XML document with a
// summary, a tree of the files and their contents. Its output is meant to be byte-for-byte
// the same as `repomix --no-security-check --no-git-sort-by-changes --stdout <dir>`.

mod collate;
mod glob;
mod ignore;
mod pack;

fn usage() -> ! {
    eprintln!("usage: rattlemix [DIR] [-o FILE | --stdout]");
    std::process::exit(2);
}

fn main() {
    let mut dir = String::from(".");
    let mut output: Option<String> = Some(String::from("repomix-output.xml"));
    let mut seen_dir = false;
    let args: Vec<String> = std::env::args().collect();
    let mut i = 1usize;
    while i < args.len() {
        let a = args[i].as_str();
        if a == "--stdout" {
            output = None;
        } else if a == "-o" || a == "--output" {
            i += 1;
            if i >= args.len() {
                usage();
            }
            output = if args[i] == "-" { None } else { Some(args[i].clone()) };
        } else if a == "-h" || a == "--help" {
            usage();
        } else if a.starts_with('-') {
            eprintln!("rattlemix: unknown option {}", a);
            usage();
        } else {
            if seen_dir {
                usage();
            }
            dir = a.to_string();
            seen_dir = true;
        }
        i += 1;
    }

    let result = match output.as_deref() {
        None => {
            let stdout = std::io::stdout();
            let lock = stdout.lock();
            pack::pack(&dir, None, std::io::BufWriter::with_capacity(1 << 20, lock))
        }
        Some(path) => {
            // Repomix checks the folder before it writes anything, and so does this.
            let target = std::path::Path::new(&dir);
            if !target.exists() {
                Err(format!("Target path does not exist: {}", dir))
            } else if !target.is_dir() {
                Err(format!("Target path is not a directory: {}", dir))
            } else {
                match std::fs::File::create(path) {
                    Ok(file) => pack::pack(&dir, Some(path), std::io::BufWriter::with_capacity(1 << 20, file)),
                    Err(_) => Err(format!("cannot write {}", path)),
                }
            }
        }
    };
    match result {
        Ok(packed) => {
            if let Some(path) = output {
                eprintln!(
                    "Packed {} files ({} in the tree), {} bytes, into {}",
                    packed.files, packed.tree_entries, packed.bytes, path
                );
            }
        }
        Err(message) => {
            eprintln!("rattlemix: {}", message);
            std::process::exit(1);
        }
    }
}
