use super::*;
use crate::mise::project;

fn pin(uri: &str) -> (String, spec::Spec) {
    ("op".to_string(), spec::parse(uri).unwrap())
}

#[test]
fn intercepted_mise_gets_the_locked_version_of_a_range() {
    let dir = tempfile::tempdir().unwrap();
    let lock = dir.path().join("lade.lock");
    std::fs::write(
        &lock,
        "[[tools.\"aqua:1password/cli\"]]\nversion = \"2.39.0\"\nbackend = \"aqua:1password/cli\"\n",
    )
    .unwrap();
    let pins = locked_pins(&lock, &[pin("mise://aqua/1password/cli@>=2.18.0")]).unwrap();
    assert_eq!(pins[0].1.version, "2.39.0");
    let body = project::compose_toml(&[], &pins);
    assert!(!body.contains(">="), "{body}");
}

#[test]
fn intercepted_mise_keeps_an_exact_pin_the_lock_does_not_hold() {
    let dir = tempfile::tempdir().unwrap();
    let lock = dir.path().join("lade.lock");
    std::fs::write(&lock, "").unwrap();
    let pins = locked_pins(&lock, &[pin("mise://aqua/1password/cli@2.31.0")]).unwrap();
    assert_eq!(pins[0].1.version, "2.31.0");
}

#[test]
fn intercepted_mise_refuses_a_range_the_lock_does_not_hold() {
    let dir = tempfile::tempdir().unwrap();
    let lock = dir.path().join("lade.lock");
    std::fs::write(
        &lock,
        "[[tools.\"aqua:1password/cli\"]]\nversion = \"2.10.0\"\nbackend = \"aqua:1password/cli\"\n",
    )
    .unwrap();
    assert!(locked_pins(&lock, &[pin("mise://aqua/1password/cli@>=2.18.0")]).is_err());
    std::fs::write(&lock, "").unwrap();
    assert!(locked_pins(&lock, &[pin("mise://aqua/1password/cli@>=2.18.0")]).is_err());
}
