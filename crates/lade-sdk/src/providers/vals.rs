use std::{
    collections::{BTreeSet, HashMap},
    path::Path,
};

use anyhow::{Result, anyhow, bail};
use async_trait::async_trait;
use log::debug;
use serde_json::{Map, Value};

use crate::Hydration;

use super::{Provider, Warnings, deserialize_output, require_cli_ok, run_cli_stdin};

#[derive(Default)]
pub struct Vals {
    values: BTreeSet<String>,
}

impl Vals {
    pub fn new() -> Self {
        Default::default()
    }
}

fn check_ref(value: &str) -> Result<()> {
    // § sc03j9yqw.b@8ymxt
    let backend = value
        .strip_prefix("ref+")
        .and_then(|reference| reference.split_once("://"))
        .map_or("", |(backend, _)| backend);
    if backend.is_empty()
        || !backend
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    {
        bail!(
            "a vals reference is ref+BACKEND://PATH with a lowercase backend, such as ref+awsssm://PATH#/KEY: {value}"
        );
    }
    // § end sc03j9yqw.b
    Ok(())
}

#[async_trait]
impl Provider for Vals {
    fn add(&mut self, value: String) -> Result<()> {
        check_ref(&value)?;
        self.values.insert(value);
        Ok(())
    }

    fn timeout(&self) -> std::time::Duration {
        // § j5kahfy4q.a@k6vff
        super::PROVIDER_TIMEOUT
    }

    fn name(&self) -> &'static str {
        "vals"
    }

    fn install_url(&self) -> &'static str {
        "https://github.com/helmfile/vals"
    }

    fn batch_unit(&self) -> &'static str {
        "hydrate"
    }

    fn has_work(&self) -> bool {
        !self.values.is_empty()
    }

    async fn resolve(
        &self,
        cwd: &Path,
        extra_env: &HashMap<String, String>,
        _: &Warnings,
    ) -> Result<Hydration> {
        let name = self.name();
        let values: Vec<&String> = self.values.iter().collect();
        // § sc03j9yqw.a@r300p
        let input = values
            .iter()
            .enumerate()
            .map(|(i, value)| (i.to_string(), Value::String(value.to_string())))
            .collect::<Map<String, Value>>();
        // § end sc03j9yqw.a
        // § sc03j9yqw.c@5thqm
        let cmd = [
            "vals",
            "eval",
            "-o",
            "json",
            "-s",
            "-fail-on-missing-key-in-map=true",
            "-f",
            "-",
        ];
        debug!("Lade run: {}", cmd.join(" "));
        let output = run_cli_stdin(
            &cmd,
            &Value::Object(input).to_string(),
            extra_env,
            name,
            self.install_url(),
            Some(cwd),
        )
        .await?;
        require_cli_ok(&output, name)?;
        // § end sc03j9yqw.c
        let mut loaded: Map<String, Value> = deserialize_output(&output, name)?;
        values
            .into_iter()
            .enumerate()
            .map(|(i, value)| {
                // § d5fjsqxna.b@e3bta
                let resolved = loaded
                    .remove(&i.to_string())
                    .ok_or_else(|| anyhow!("vals returned no value for {value}"))?;
                // § end d5fjsqxna.b
                // § sc03j9yqw.d@fy7mw
                let text = match resolved {
                    Value::String(text) => text,
                    // § one sc03j9yqw.e@z4x5n
                    Value::Null => bail!("vals resolved {value} to null"),
                    other => other.to_string(),
                };
                // § end sc03j9yqw.d
                Ok((value.clone(), text))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::fake_cli;
    use tempfile::tempdir;

    fn path_env(dir: &tempfile::TempDir) -> HashMap<String, String> {
        HashMap::from([(
            "PATH".to_string(),
            dir.path().to_string_lossy().into_owned(),
        )])
    }

    #[test]
    fn a_ref_without_a_lowercase_backend_is_refused() {
        let mut p = Vals::new();
        p.add("ref+awsssm://app/db?region=eu-west-1#/password".to_string())
            .unwrap();
        p.add("ref+file:///etc/app.yaml#/db".to_string()).unwrap();
        assert!(p.add("ref+://app/db".to_string()).is_err());
        assert!(p.add("ref+AWS://app/db".to_string()).is_err());
        assert!(p.add("ref+aws-ssm://app/db".to_string()).is_err());
        assert!(p.add("op://host/vault/item/field".to_string()).is_err());
    }

    #[tokio::test]
    #[cfg(unix)]
    async fn one_call_resolves_every_ref_and_keeps_json_for_non_strings() {
        let fake_bin = tempdir().unwrap();
        let seen = fake_bin.path().join("stdin");
        fake_cli(
            &fake_bin,
            "vals",
            &format!(
                r#"IFS= read -r input || true
printf '%s' "$input" > '{seen}'
echo "$@" >> '{seen}.args'
echo '{{"0":{{"a":1}},"1":5432,"2":"echo://text"}}'"#,
                seen = seen.display()
            ),
        );
        let mut p = Vals::new();
        for uri in ["ref+echo://port", "ref+echo://map", "ref+echo://text"] {
            p.add(uri.to_string()).unwrap();
        }
        let hydration = p
            .resolve(Path::new("."), &path_env(&fake_bin), &Warnings::default())
            .await
            .unwrap();
        assert_eq!(hydration["ref+echo://port"], "5432");
        assert_eq!(hydration["ref+echo://map"], r#"{"a":1}"#);
        assert_eq!(hydration["ref+echo://text"], "echo://text");
        let args = std::fs::read_to_string(format!("{}.args", seen.display())).unwrap();
        assert_eq!(args.lines().count(), 1);
        let stdin = std::fs::read_to_string(&seen).unwrap();
        assert_eq!(
            stdin,
            r#"{"0":"ref+echo://map","1":"ref+echo://port","2":"ref+echo://text"}"#
        );
        assert!(args.contains("-fail-on-missing-key-in-map=true"));
    }

    #[tokio::test]
    #[cfg(unix)]
    async fn a_ref_that_resolves_to_null_fails() {
        let fake_bin = tempdir().unwrap();
        fake_cli(&fake_bin, "vals", r#"read -r _ || true; echo '{"0":null}'"#);
        let mut p = Vals::new();
        p.add("ref+echo://x".to_string()).unwrap();
        let err = p
            .resolve(Path::new("."), &path_env(&fake_bin), &Warnings::default())
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains("null"), "{err}");
    }

    #[tokio::test]
    #[cfg(unix)]
    async fn a_failed_vals_call_fails_with_its_stderr() {
        let fake_bin = tempdir().unwrap();
        fake_cli(
            &fake_bin,
            "vals",
            "read -r _ || true; echo 'expand ref+echo://x#/missing: no value found' >&2; exit 1",
        );
        let mut p = Vals::new();
        p.add("ref+echo://x#/missing".to_string()).unwrap();
        let err = p
            .resolve(Path::new("."), &path_env(&fake_bin), &Warnings::default())
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains("no value found"), "{err}");
    }
}
