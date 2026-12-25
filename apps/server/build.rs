use std::fs;

fn main() {
    println!("cargo::rerun-if-changed=database/migrations");
    println!("cargo::rerun-if-changed=database/schema");
    println!("cargo::rustc-env=MIGRATIONS={}", migrations().join(","));
}

/// The files `laravel::db::migrations!` compiles, by name. The framework keeps its own list private.
fn migrations() -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir("database/migrations")
        .expect("database/migrations is readable")
        .map(|entry| entry.expect("a directory entry").file_name())
        .filter_map(|name| Some(name.to_str()?.strip_suffix(".rs")?.to_owned()))
        .filter(|name: &String| !name.starts_with('.'))
        .collect();
    names.sort();
    names
}
