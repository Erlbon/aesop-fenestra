fn main() {
    let result = aesopfenestra::run_cli();
    aesopfenestra::report_missing_primitives();

    if let Err(error) = result {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}
