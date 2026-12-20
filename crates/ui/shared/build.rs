/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:10.025024
+ Revised: 	2026/12/20 02:48:10.025024
*/

//! Lists the flags of `assets/flags` as a table of code and PNG bytes, sorted by code, for `src/flags.rs`.

use std::{env, error::Error, fmt::Write as _, fs, path::Path};

fn main() -> Result<(), Box<dyn Error>> {
    let flags = Path::new(&env::var("CARGO_MANIFEST_DIR")?).join("assets/flags");
    println!("cargo::rerun-if-changed={}", flags.display());
    let mut codes = Vec::new();
    for entry in fs::read_dir(&flags)? {
        let path = entry?.path();
        if path.extension().is_some_and(|extension| extension == "png")
            && let Some(code) = path.file_stem().and_then(|stem| stem.to_str())
        {
            codes.push(code.to_owned());
        }
    }
    codes.sort();
    let mut table = String::from("&[\n");
    for code in codes {
        let file = flags.join(format!("{code}.png"));
        writeln!(
            table,
            "    ({code:?}, include_bytes!({:?})),",
            file.display().to_string()
        )?;
    }
    table.push_str("]\n");
    fs::write(Path::new(&env::var("OUT_DIR")?).join("flags.rs"), table)?;
    Ok(())
}
