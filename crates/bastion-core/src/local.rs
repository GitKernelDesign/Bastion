//! Exécution locale directe (l'application tourne elle-même en root).

use crate::error::CoreError;
use crate::exec::{resolve_local, CommandSpec, Program};
use crate::transport::{ExecOutput, Transport};
use async_trait::async_trait;

/// Transport root direct : utilisé quand l'interface est lancée en root,
/// ou quand le helper a déjà été escaladé.
pub struct LocalRoot;

#[async_trait]
impl Transport for LocalRoot {
    async fn exec(&self, spec: &CommandSpec) -> Result<ExecOutput, CoreError> {
        // Programme symbolique : aucun binaire, seulement le dépôt du fichier
        // de politique figé (voir `jail`). Exécuté dans un fil bloquant.
        if spec.program == Program::JailPolicy {
            return tokio::task::spawn_blocking(crate::jail::write)
                .await
                .map_err(|e| CoreError::Other(format!("politique Fail2Ban : {e}")))
                .map(|r| match r {
                    Ok(()) => ExecOutput {
                        stdout: format!("{} installé", crate::jail::JAIL_PATH),
                        stderr: String::new(),
                        code: 0,
                    },
                    Err(msg) => ExecOutput {
                        stdout: String::new(),
                        stderr: msg,
                        code: 1,
                    },
                });
        }
        let path = resolve_local(spec.program).ok_or_else(|| CoreError::ProgramNotFound {
            program: spec.program.name().to_string(),
        })?;
        let out = tokio::time::timeout(
            crate::transport::command_timeout(&spec.program),
            tokio::process::Command::new(&path).args(&spec.args).output(),
        )
        .await
        .map_err(|_| CoreError::Other(format!("{} : délai dépassé", spec.program)))?
        .map_err(|e| CoreError::Other(format!("exécution de {} : {e}", spec.program)))?;

        Ok(ExecOutput {
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
            code: out.status.code().unwrap_or(-1),
        })
    }

    fn describe(&self) -> String {
        "Local (root)".to_string()
    }

    fn is_local(&self) -> bool {
        true
    }
}
