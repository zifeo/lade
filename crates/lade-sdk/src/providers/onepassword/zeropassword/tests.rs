use std::path::Path;

use super::*;
use crate::providers::{Provider, Providers, Warnings, fake_cli, onepassword::OnePassword};
use tempfile::{TempDir, tempdir};

/// Answers as `0p inject --format json` does: every reference of the template
/// on stdin replaced by its value as it is stored, or a report on stdout and
/// not one value. Each call adds a line to `calls`.
const FAKE_0P: &str = r#"dir=$(/usr/bin/dirname "$0")
echo "$*" >> "$dir/calls"
refuse() {
  printf '{"schema":1,"status":"%s","detail":{"message":"%s"}}' "$1" "$2"
  exit "$3"
}
template=$(/bin/cat; echo .)
template=${template%.}
case $template in
  *Nowhere/*) refuse error 'no vault \"Nowhere\" is open to you here' 2 ;;
  */Nothing/*) refuse error 'no item \"Nothing\" is in use in this vault' 2 ;;
  */absent*) refuse error 'this item holds no \"absent\" to read' 2 ;;
  *Locked/*) refuse denied 'unlock failed or protected data is unreadable' 5 ;;
  *Asks/*) refuse denied 'explicit consent is required' 5 ;;
  *Broken/*) echo stored-value; exit 1 ;;
  *Job/*) [ "$ZEROPASSWORD_SERVICE_ACCOUNT" = synthetic-job ] || refuse denied 'explicit consent is required' 5 ;;
esac
printf %s "$template" | /usr/bin/awk '
  BEGIN { RS = "\001" }
  {
    gsub(/[{][{] 0p:\/\/Personal\/Example\/password [}][}]/, "plain-value")
    gsub(/[{][{] 0p:\/\/Personal\/Example\/with space [}][}]/, " \303\251 \346\227\245\346\234\254 ")
    gsub(/[{][{] 0p:\/\/Personal\/Example\/key [}][}]/, "line one\n\n  line two\n")
    gsub(/[{][{] 0p:\/\/Personal\/Example\/empty [}][}]/, "")
    gsub(/[{][{] 0p:\/\/Job\/Example\/password [}][}]/, "job-value")
    printf "%s", $0
  }'"#;

fn fake() -> TempDir {
    let dir = tempdir().unwrap();
    fake_cli(&dir, "0p", FAKE_0P);
    dir
}

async fn resolve(dir: &TempDir, refs: &[&str], env: &[(&str, &str)]) -> Result<Hydration> {
    let mut extra_env: HashMap<String, String> = env
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect();
    extra_env.insert("PATH".into(), dir.path().to_string_lossy().into_owned());
    let mut provider = OnePassword::zeropassword();
    for reference in refs {
        provider.add(reference.to_string())?;
    }
    provider
        .resolve(Path::new("."), &extra_env, &Warnings::default())
        .await
}

async fn refusal(reference: &str) -> String {
    let dir = fake();
    resolve(&dir, &["0p://Personal/Example/password", reference], &[])
        .await
        .unwrap_err()
        .to_string()
}

#[tokio::test]
async fn a_value_is_found() {
    let dir = fake();
    let found = resolve(&dir, &["0p://Personal/Example/password"], &[])
        .await
        .unwrap();
    assert_eq!(found["0p://Personal/Example/password"], "plain-value");
    let calls = std::fs::read_to_string(dir.path().join("calls")).unwrap();
    assert_eq!(calls, "--format json inject --stdout --no-warning\n");
}

#[tokio::test]
async fn one_call_gives_every_value_exactly_as_stored() {
    let dir = fake();
    let refs = [
        "0p://Personal/Example/password",
        "0p://Personal/Example/with space",
        "0p://Personal/Example/key",
        "0p://Personal/Example/empty",
    ];
    let found = resolve(&dir, &refs, &[]).await.unwrap();
    assert_eq!(found.len(), 4);
    assert_eq!(found[refs[0]], "plain-value");
    assert_eq!(found[refs[1]], " é 日本 ");
    assert_eq!(found[refs[2]], "line one\n\n  line two\n");
    assert_eq!(found[refs[3]], "");
    let calls = std::fs::read_to_string(dir.path().join("calls")).unwrap();
    assert_eq!(calls.lines().count(), 1);
}

#[tokio::test]
async fn what_is_missing_is_named_and_nothing_is_returned() {
    assert!(
        refusal("0p://Nowhere/Example/password")
            .await
            .contains("\"Nowhere\"")
    );
    assert!(
        refusal("0p://Personal/Nothing/password")
            .await
            .contains("\"Nothing\"")
    );
    assert!(
        refusal("0p://Personal/Example/absent")
            .await
            .contains("\"absent\"")
    );
}

#[tokio::test]
async fn a_refused_unlock_says_so() {
    let error = refusal("0p://Locked/Example/password").await;
    assert!(error.contains("unlock failed"), "{error}");
    let error = refusal("0p://Asks/Example/password").await;
    assert!(error.contains("ZEROPASSWORD_SERVICE_ACCOUNT"), "{error}");
}

#[tokio::test]
async fn a_failure_never_repeats_what_0p_printed() {
    let error = refusal("0p://Broken/Example/password").await;
    assert!(error.contains("0p inject failed"), "{error}");
    assert!(!error.contains("stored-value"), "{error}");
}

#[tokio::test]
async fn a_job_opens_with_its_service_account() {
    let dir = fake();
    let job = "0p://Job/Example/password";
    let env = [("ZEROPASSWORD_SERVICE_ACCOUNT", "synthetic-job")];
    assert_eq!(resolve(&dir, &[job], &env).await.unwrap()[job], "job-value");
    let calls = std::fs::read_to_string(dir.path().join("calls")).unwrap();
    assert!(!calls.contains("synthetic-job"), "{calls}");
}

#[tokio::test]
async fn a_missing_0p_is_named() {
    let empty = tempdir().unwrap();
    let error = resolve(&empty, &["0p://Personal/Example/password"], &[])
        .await
        .unwrap_err()
        .to_string();
    assert!(error.contains("ZeroPassword CLI not found"), "{error}");
}

#[test]
fn a_malformed_reference_is_refused_before_any_call() {
    for good in [
        "0p://Personal/Example/password",
        "0p://Personal/Example/Extra/Key",
        "0p://Été/Mon compte/mot de passe",
        "0p://Personal/Example/code?attribute=otp",
    ] {
        OnePassword::zeropassword().add(good.to_string()).unwrap();
    }
    for bad in [
        "0p://",
        "0p://Personal/Example",
        "0p://Personal//password",
        "0p://a/b/c/d/e",
        "0p://Personal/A&B/password",
        "0p://Personal/Example/password }}{{ 0p://Other/Example/password",
    ] {
        let mut providers = Providers::new();
        let error = providers.add(bad.to_string()).unwrap_err().to_string();
        assert!(error.contains(bad), "{error}");
        assert_eq!(Providers::claimed_by(bad), Some("ZeroPassword"));
    }
}
