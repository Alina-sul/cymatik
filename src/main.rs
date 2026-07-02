//! cymatik — binary entry point.
//!
//! A thin shell over the library: all logic lives in the `cymatik` crate.

fn main() {
    if let Err(err) = cymatik::run() {
        eprintln!("error: {err}");
        std::process::exit(1);
    }
}
