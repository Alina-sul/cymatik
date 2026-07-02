//! timbre — binary entry point.
//!
//! A thin shell over the library: all logic lives in the `timbre` crate.

fn main() {
    if let Err(err) = timbre::run() {
        eprintln!("error: {err}");
        std::process::exit(1);
    }
}
