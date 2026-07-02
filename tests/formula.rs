//! Expression parser/evaluator integration tests.

use cymatik::formula::{eval, parse};

/// Evaluates `input` with a small fixed variable set.
fn run(input: &str) -> Result<f32, String> {
    let expr = parse(input)?;
    eval(&expr, &|name| match name {
        "freq" => Some(440.0),
        "rms" => Some(-6.0),
        "peak" => Some(-3.0),
        "centroid" => Some(880.0),
        _ => None,
    })
}

#[test]
fn arithmetic_and_precedence() {
    assert_eq!(run("1 + 2 * 3").unwrap(), 7.0);
    assert_eq!(run("(1 + 2) * 3").unwrap(), 9.0);
    assert_eq!(run("10 / 2 - 3").unwrap(), 2.0);
    assert_eq!(run("-4 + 1").unwrap(), -3.0);
}

#[test]
fn variables_resolve() {
    assert_eq!(run("freq").unwrap(), 440.0);
    assert_eq!(run("centroid / freq").unwrap(), 2.0);
    assert_eq!(run("peak - rms").unwrap(), 3.0);
}

#[test]
fn functions() {
    assert_eq!(run("abs(-5)").unwrap(), 5.0);
    assert_eq!(run("sqrt(16)").unwrap(), 4.0);
    assert!((run("log2(centroid / freq)").unwrap() - 1.0).abs() < 1e-6);
}

#[test]
fn unknown_variable_and_function_error() {
    assert!(run("bogus").is_err());
    assert!(run("wat(1)").is_err());
}

#[test]
fn parse_errors() {
    assert!(parse("1 +").is_err());
    assert!(parse("(1 + 2").is_err());
    assert!(parse("1 2").is_err());
    assert!(parse("1 $ 2").is_err());
    assert!(parse("").is_err());
}

#[test]
fn whitespace_is_ignored() {
    assert_eq!(run("  freq   /  2 ").unwrap(), 220.0);
}
