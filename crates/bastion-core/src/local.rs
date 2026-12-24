//! Exécution locale directe (l'application tourne elle-même en root).

use crate::error::CoreError;
use crate::exec::{resolve_local, CommandSpec, Program};
use crate::transport::{ExecOutput, LineSink, Transport};
use async_trait::async_trait;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};

/// Transport root direct : utilisé quand l'interface est lancée en root,
/// ou quand le helper a déjà été escaladé.
pub struct LocalRoot;

impl LocalRoot {
    /// Lance la commande avec stdout/stderr capturés.
    fn spawn(spec: &CommandSpec) -> Result<tokio::process::Child, CoreError> {
        let path = resolve_local(spec.program).ok_or_else(|| CoreError::ProgramNotFound {
            program: spec.program.name().to_string(),
        })?;
        tokio::process::Command::new(&path)
            .args(&spec.args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| CoreError::Other(format!("exécution de {} : {e}", spec.program)))
    }
}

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
        // `spawn` pose `kill_on_drop` : au délai dépassé, la commande est
        // tuée. Sans cela un `apt-get` laissé en arrière-plan continuerait en
        // root après l'échec affiché (et garderait le verrou de dpkg).
        let out = tokio::time::timeout(
            crate::transport::command_timeout(&spec.program),
            async {
                let child = LocalRoot::spawn(spec)?;
                child
                    .wait_with_output()
                    .await
                    .map_err(|e| CoreError::Other(format!("exécution de {} : {e}", spec.program)))
            },
        )
        .await
        .map_err(|_| CoreError::Other(format!("{} : délai dépassé", spec.program)))??;

        Ok(ExecOutput {
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
            code: out.status.code().unwrap_or(-1),
        })
    }

    /// Suit la sortie : chaque ligne est passée à `sink` dès qu'elle arrive,
    /// la sortie complète restant accumulée pour le verdict.
    async fn exec_stream(
        &self,
        spec: &CommandSpec,
        sink: LineSink<'_>,
    ) -> Result<ExecOutput, CoreError> {
        if spec.program == Program::JailPolicy {
            return self.exec(spec).await;
        }
        let mut child = LocalRoot::spawn(spec)?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| CoreError::Other("sortie standard indisponible".into()))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| CoreError::Other("sortie d'erreur indisponible".into()))?;

        // stderr lu en parallèle : un gros volume d'erreurs ne doit jamais
        // bloquer la lecture de stdout (tube plein).
        let mut stderr_pipe = stderr;
        let stderr_task = tokio::spawn(async move {
            let mut buf = Vec::new();
            let _ = stderr_pipe.read_to_end(&mut buf).await;
            buf
        });

        let mut lines = BufReader::new(stdout).lines();
        // Sortie bornée : l'avancement fichier par fichier n'entre pas dans
        // le verdict et ne doit pas remplir la mémoire (voir `ScanOutput`).
        let mut acc = crate::transport::ScanOutput::default();
        let read_all = async {
            loop {
                match lines.next_line().await {
                    Ok(Some(line)) => {
                        acc.push(&line);
                        sink(&line);
                    }
                    Ok(None) => break,
                    Err(e) => return Err(CoreError::Other(format!("lecture : {e}"))),
                }
            }
            child
                .wait()
                .await
                .map_err(|e| CoreError::Other(format!("exécution de {} : {e}", spec.program)))
        };

        let status = tokio::time::timeout(crate::transport::command_timeout(&spec.program), read_all)
            .await
            .map_err(|_| CoreError::Other(format!("{} : délai dépassé", spec.program)))??;

        let stderr = stderr_task.await.unwrap_or_default();
        Ok(ExecOutput {
            stdout: acc.into_string(),
            stderr: String::from_utf8_lossy(&stderr).into_owned(),
            code: status.code().unwrap_or(-1),
        })
    }

    fn describe(&self) -> String {
        "Local (root)".to_string()
    }

    fn is_local(&self) -> bool {
        true
    }
}
