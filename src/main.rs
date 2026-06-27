//! sound-vis — binary entry point.
//!
//! A thin shell over the library: all logic lives in the `sound_vis` crate.

fn main() {
    if let Err(err) = sound_vis::run() {
        eprintln!("error: {err}");
        std::process::exit(1);
    }
}
