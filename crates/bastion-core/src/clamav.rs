//! Contrôleur ClamAV : services systemd, bases de signatures, analyses.
//! Toutes les commandes passent par la liste blanche de [`crate::exec`].

use crate::error::CoreError;
use crate::exec::{CommandSpec, Program};
use crate::model::{ClamDb, ClamLogSource, ClamScanResult};
use crate::op::ServiceAction;
use crate::transport::{exec_lax, ExecOutput, Transport};

/// État systemd de clamav-daemon et clamav-freshclam.
/// Retourne (démon, freshclam) : « active », « inactive », « not-found »…
pub async fn services_state(t: &dyn Transport) -> Result<(String, String), CoreError> {
    let daemon = exec_lax(
        t,
        &CommandSpec::new(Program::Systemctl, &["is-active", "clamav-daemon"]),
    )
    .await?;
    let freshclam = exec_lax(
        t,
        &CommandSpec::new(Program::Systemctl, &["is-active", "clamav-freshclam"]),
    )
    .await?;
    Ok((
        daemon.stdout.trim().to_string(),
        freshclam.stdout.trim().to_string(),
    ))
}

/// Action systemd sur une unité ClamAV (start/stop/restart…).
pub async fn service_action(t: &dyn Transport, unit: &str, action: &str) -> Result<(), CoreError> {
    let out = exec_lax(
        t,
        &CommandSpec::new(Program::Systemctl, &[action, unit]),
    )
    .await?;
    if out.success() {
        Ok(())
    } else {
        Err(CoreError::CommandFailed {
            program: "systemctl".into(),
            code: out.code,
            stderr: out.stderr.trim().to_string(),
        })
    }
}

/// Parse « ClamAV 1.4.6/28169/Fri Oct 30 07:26:48 2026 ».
pub fn parse_version(raw: &str) -> Option<ClamDb> {
    let raw = raw.trim();
    let rest = raw.strip_prefix("ClamAV ")?;
    let (engine, rest) = rest.split_once('/')?;
    let (sigs, db_date) = rest.split_once('/')?;
    Some(ClamDb {
        engine: engine.to_string(),
        sigs: sigs.trim().parse().ok()?,
        db_date: db_date.trim().to_string(),
    })
}

/// Bases de signatures via `clamscan --version`.
pub async fn db_info(t: &dyn Transport) -> Result<ClamDb, CoreError> {
    let out = exec_lax(t, &CommandSpec::new(Program::Clamscan, &["--version"])).await?;
    parse_version(&out.stdout).ok_or(CoreError::ParseFailed {
        program: "clamscan".into(),
        detail: format!("version illisible : « {} »", out.stdout.trim()),
    })
}

/// Parse les lignes « chemin: Signature VIRUS FOUND » d'une analyse.
pub fn parse_scan(raw: &str) -> ClamScanResult {
    let mut infected = Vec::new();
    for line in raw.lines() {
        if let Some(hit) = line.strip_suffix(" FOUND") {
            if let Some((path, virus)) = hit.split_once(": ") {
                infected.push((path.trim().to_string(), virus.trim().to_string()));
            }
        }
    }
    ClamScanResult {
        infected,
        via_daemon: false,
    }
}

/// Analyse un chemin : via le démon (clamdscan, rapide) ou en autonome
/// (clamscan, plus lent mais sans démon). Lecture seule, jamais de
/// suppression ni de quarantaine automatique.
///
/// Quand l'analyse via le démon est demandée mais que son client manque sur
/// la cible (paquet `clamdscan` absent : il n'est que *recommandé* par
/// `clamav-daemon`), l'analyse se poursuit en autonome plutôt que d'échouer.
/// `ClamScanResult::via_daemon` dit ce qui a réellement été fait.
pub async fn scan(
    t: &dyn Transport,
    path: &str,
    use_daemon: bool,
) -> Result<ClamScanResult, CoreError> {
    if use_daemon {
        let daemon = exec_lax(
            t,
            &CommandSpec::new(
                Program::Clamdscan,
                &["--no-summary", "--multiscan", "--fdpass", path],
            ),
        )
        .await;
        match daemon {
            Ok(out) if !program_missing(&out) => return verdict("clamdscan", &out, true),
            // Client du démon absent : on continue en autonome.
            Ok(_) => {}
            Err(e) if error_program_missing(&e) => {}
            Err(e) => return Err(e),
        }
    }
    let out = exec_lax(
        t,
        &CommandSpec::new(Program::Clamscan, &["-i", "-r", "--no-summary", path]),
    )
    .await?;
    verdict("clamscan", &out, false)
}

/// Verdict d'une analyse : clamscan/clamdscan rendent 0 (rien trouvé),
/// 1 (infecté) ou 2 et plus (erreur).
fn verdict(program: &str, out: &ExecOutput, via_daemon: bool) -> Result<ClamScanResult, CoreError> {
    if out.code > 1 {
        return Err(CoreError::CommandFailed {
            program: program.into(),
            code: out.code,
            stderr: out.stderr.trim().to_string(),
        });
    }
    let mut result = parse_scan(&out.stdout);
    result.via_daemon = via_daemon;
    Ok(result)
}

/// Sortie d'un programme absent : code 127 du shell SSH, ou message du
/// helper privilégié / du shell localisé (« introuvable »,
/// « command not found »). Les codes 0 et 1 sont ceux d'une analyse réelle
/// (rien trouvé / infecté) et une erreur d'analyse (fichier absent, droits)
/// n'est pas prise pour une absence de programme.
fn program_missing(out: &ExecOutput) -> bool {
    if out.code <= 1 {
        return false;
    }
    let text = format!("{}\n{}", out.stdout, out.stderr);
    out.code == 127 || missing_program_text(&text)
}

/// Même détection côté erreur : `ProgramNotFound` en direct, message du
/// helper privilégié sinon.
fn error_program_missing(e: &CoreError) -> bool {
    matches!(e, CoreError::ProgramNotFound { .. }) || missing_program_text(&e.to_string())
}

/// Texte d'un programme absent (helper privilégié, shell localisé).
fn missing_program_text(text: &str) -> bool {
    let t = text.to_lowercase();
    t.contains("introuvable") || t.contains("command not found")
}

/// Journaux systemd d'une unité ClamAV.
pub async fn logs(t: &dyn Transport, which: ClamLogSource, lines: u32) -> Result<String, CoreError> {
    let unit = match which {
        ClamLogSource::Daemon => "clamav-daemon",
        ClamLogSource::Freshclam => "clamav-freshclam",
    };
    let n = lines.to_string();
    let out = exec_lax(
        t,
        &CommandSpec::new(Program::Journalctl, &["-u", unit, "-n", &n, "--no-pager"]),
    )
    .await?;
    Ok(out.stdout)
}

/// Conversion de l'action de service en nom systemctl (exposé pour l'UI).
pub fn action_name(action: ServiceAction) -> &'static str {
    action.systemctl_name()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_version_reelle() {
        let db = parse_version("ClamAV 1.4.6/28169/Fri Oct 30 07:26:48 2026").unwrap();
        assert_eq!(db.engine, "1.4.6");
        assert_eq!(db.sigs, 28169);
        assert_eq!(db.db_date, "Fri Oct 30 07:26:48 2026");
    }

    #[test]
    fn parse_version_invalide() {
        assert!(parse_version("n'importe quoi").is_none());
        assert!(parse_version("ClamAV 1.4.6/abc/d").is_none());
    }

    #[test]
    fn parse_scan_sortie() {
        let raw = "/tmp/eicar.txt: Eicar-Test-Signature FOUND\n/tmp/ok.txt: OK\n";
        let r = parse_scan(raw);
        assert_eq!(r.infected.len(), 1);
        assert_eq!(r.infected[0].0, "/tmp/eicar.txt");
        assert_eq!(r.infected[0].1, "Eicar-Test-Signature");
    }

    #[test]
    fn parse_scan_vide() {
        let r = parse_scan("");
        assert!(r.infected.is_empty());
    }

    /// Réponse simulée de `clamdscan`.
    enum Reponse {
        /// Sortie de commande (code, stdout, stderr).
        Sortie(ExecOutput),
        /// Absence remontée par le helper privilégié (message, pas de type).
        AbsentViaHelper,
        /// Absence remontée en direct par `LocalRoot`.
        AbsentEnDirect,
    }

    /// Cible de test : `clamdscan` répond comme réglé, `clamscan` renvoie
    /// toujours le fichier EICAR.
    struct Cible {
        daemon: Reponse,
        /// Programmes réellement appelés, dans l'ordre.
        seen: std::sync::Mutex<Vec<&'static str>>,
    }

    impl Cible {
        fn new(daemon: Reponse) -> Cible {
            Cible {
                daemon,
                seen: std::sync::Mutex::new(Vec::new()),
            }
        }

        fn seen(&self) -> Vec<&'static str> {
            self.seen.lock().unwrap().clone()
        }
    }

    #[async_trait::async_trait]
    impl Transport for Cible {
        async fn exec(&self, spec: &CommandSpec) -> Result<ExecOutput, CoreError> {
            self.seen.lock().unwrap().push(spec.program.name());
            match spec.program {
                Program::Clamdscan => match &self.daemon {
                    Reponse::Sortie(out) => Ok(out.clone()),
                    Reponse::AbsentViaHelper => {
                        Err(CoreError::Other("programme « clamdscan » introuvable".into()))
                    }
                    Reponse::AbsentEnDirect => Err(CoreError::ProgramNotFound {
                        program: "clamdscan".into(),
                    }),
                },
                Program::Clamscan => Ok(ExecOutput {
                    stdout: "/tmp/eicar.txt: Eicar-Test-Signature FOUND\n".into(),
                    stderr: String::new(),
                    code: 1,
                }),
                other => panic!("programme inattendu : {other}"),
            }
        }

        fn describe(&self) -> String {
            "cible de test".into()
        }
    }

    fn out(code: i32, stdout: &str, stderr: &str) -> ExecOutput {
        ExecOutput {
            stdout: stdout.into(),
            stderr: stderr.into(),
            code,
        }
    }

    /// Régression : sans le paquet `clamdscan`, le helper répond « programme
    /// introuvable ». L'analyse doit se rabattre sur `clamscan` et rendre un
    /// résultat, en signalant qu'elle n'est pas passée par le démon.
    #[tokio::test]
    async fn scan_replie_sur_clamscan_si_le_client_manque() {
        for reponse in [Reponse::AbsentViaHelper, Reponse::AbsentEnDirect] {
            let t = Cible::new(reponse);
            let r = scan(&t, "/tmp/clamtest", true).await.expect("analyse");
            assert_eq!(r.infected.len(), 1);
            assert!(!r.via_daemon, "l'analyse s'est faite en autonome");
            assert_eq!(t.seen(), vec!["clamdscan", "clamscan"]);
        }
    }

    /// Même repli quand l'absence arrive en sortie de commande (code 127
    /// d'un shell SSH) et non en erreur de transport.
    #[tokio::test]
    async fn scan_replie_sur_clamscan_apres_un_code_127() {
        let t = Cible::new(Reponse::Sortie(out(
            127,
            "",
            "bash: ligne 1: clamdscan : commande introuvable\n",
        )));
        let r = scan(&t, "/tmp/clamtest", true).await.expect("analyse");
        assert!(!r.via_daemon);
        assert_eq!(t.seen(), vec!["clamdscan", "clamscan"]);
    }

    /// Une vraie erreur du démon (code 2) n'est pas masquée par le repli.
    #[tokio::test]
    async fn scan_ne_masque_pas_une_erreur_du_demon() {
        let t = Cible::new(Reponse::Sortie(out(
            2,
            "",
            "ERROR: Could not connect to clamd on LocalSocket /var/run/clamav/clamd.ctl\n",
        )));
        let e = scan(&t, "/tmp/clamtest", true).await.expect_err("erreur");
        assert!(e.to_string().contains("clamdscan"), "{e}");
        assert_eq!(t.seen(), vec!["clamdscan"], "aucun repli");
    }

    /// Un chemin absent n'est pas un client manquant : pas de repli, c'est
    /// l'erreur d'origine qui remonte.
    #[tokio::test]
    async fn scan_ne_replie_pas_sur_un_chemin_absent() {
        let t = Cible::new(Reponse::Sortie(out(
            2,
            "",
            "ERROR: Can't open file or directory /tmp/nope: No such file or directory\n",
        )));
        let e = scan(&t, "/tmp/nope", true).await.expect_err("erreur");
        assert!(e.to_string().contains("clamdscan"), "{e}");
        assert_eq!(t.seen(), vec!["clamdscan"], "aucun repli");
    }

    /// Client présent : l'analyse passe par le démon et le dit.
    #[tokio::test]
    async fn scan_via_le_demon() {
        let t = Cible::new(Reponse::Sortie(out(0, "/tmp/ok.txt: OK\n", "")));
        let r = scan(&t, "/tmp/clamtest", true).await.expect("analyse");
        assert!(r.via_daemon);
        assert!(r.infected.is_empty());
        assert_eq!(t.seen(), vec!["clamdscan"]);
    }

    /// Intégration réelle (ignorée par défaut) : exige ClamAV local et
    /// /tmp/clamtest avec le fichier EICAR de test.
    /// Lancer : cargo test -p bastion-core --ignored -- --nocapture
    #[tokio::test]
    #[ignore = "nécessite ClamAV installé + /tmp/clamtest (EICAR)"]
    async fn integration_reelle_scan_et_version() {
        let t = crate::local::LocalRoot;
        let db = db_info(&t).await.expect("clamscan --version");
        assert!(!db.engine.is_empty(), "version moteur : {db:?}");
        assert!(db.sigs > 0, "signatures : {db:?}");

        let (daemon, freshclam) = services_state(&t).await.expect("systemctl is-active");
        println!("daemon={daemon:?} freshclam={freshclam:?}");
        assert!(daemon == "active" || daemon == "inactive", "état inattendu : {daemon}");

        let r = scan(&t, "/tmp/clamtest", daemon == "active").await.expect("scan");
        assert_eq!(r.infected.len(), 1, "EICAR attendu : {:?}", r.infected);
        assert!(r.infected[0].1.contains("Eicar"));
    }
}
