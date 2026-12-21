use std::{env, fs, path::PathBuf};
fn main() {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("../../..");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    for (name, dir) in [("MIGRATIONS", "migrations"), ("SKILLS", "skills/official")] {
        let path = root.join(dir);
        println!("cargo:rerun-if-changed={}", path.display());
        let mut files = fs::read_dir(&path)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect::<Vec<_>>();
        files.sort();
        let mut source = format!("const {name}: &[(&str,&str)] = &[\n");
        // Preserve the exact text covered by each built-in package's signature.
        let mut extras = String::from("const SKILL_EXTRAS: &[&[(&str,&str)]] = &[\n");
        for p in files {
            let (a, b) = if name == "MIGRATIONS" && p.extension().is_some_and(|s| s == "sql") {
                (
                    p.file_name().unwrap().to_str().unwrap().to_owned(),
                    fs::read_to_string(p).unwrap(),
                )
            } else if name == "SKILLS" && p.join("manifest.json").exists() {
                extras.push_str("&[");
                for entry in [
                    "rules.json",
                    "marketplace.json",
                    "learning.json",
                    "NOTICE",
                    "evals/cases.jsonl",
                    "evals/rubric.json",
                    "integrity.json",
                    "signature.json",
                ] {
                    let text = fs::read_to_string(p.join(entry)).unwrap();
                    extras.push_str(&format!("({entry:?},{text:?}),\n"));
                }
                extras.push_str("],\n");
                (
                    fs::read_to_string(p.join("manifest.json")).unwrap(),
                    fs::read_to_string(p.join("SKILL.md")).unwrap(),
                )
            } else {
                continue;
            };
            source.push_str(&format!("({a:?},{b:?}),\n"));
        }
        source.push_str("];\n");
        if name == "SKILLS" {
            source.push_str(&extras);
            source.push_str("];\n");
        }
        fs::write(out.join(name), source).unwrap();
    }
}
