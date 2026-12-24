//! Opérations de haut niveau : chaque variante d'[`Op`] est une intention
//! utilisateur, exécutée par le worker sur le transport courant. L'interface
//! ne construit jamais de commande elle-même.

use crate::clamav;
use crate::error::CoreError;
use crate::exec::CommandSpec;
use crate::fail2ban as f2b;
use crate::install::{self, InstallReport, Service, Tool, ToolStatus};
use crate::maintenance::{self, JournalRetention, MaintDiag, MaintReport, MaintTask};
use crate::model::*;
use crate::transport::Transport;
use crate::ufw;

/// Action de service systemd (fail2ban).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceAction {
    Start,
    Stop,
    Restart,
    ReloadOrRestart,
}

impl ServiceAction {
    pub fn systemctl_name(&self) -> &'static str {
        match self {
            ServiceAction::Start => "start",
            ServiceAction::Stop => "stop",
            ServiceAction::Restart => "restart",
            ServiceAction::ReloadOrRestart => "reload-or-restart",
        }
    }
}

/// Une opération demandée par l'interface.
#[derive(Debug, Clone)]
pub enum Op {
    Ping,
    // UFW
    UfwStatus,
    UfwRules,
    UfwEnable,
    UfwDisable,
    UfwReload,
    UfwReset,
    UfwSetDefault {
        dir: Direction,
        policy: Policy,
    },
    UfwSetLogging {
        level: LogLevel,
    },
    UfwAddRule {
        rule: NewRule,
    },
    UfwDeleteRule {
        index: u32,
    },
    UfwAppProfiles,
    UfwReport,
    /// État systemd du service ufw (« active », « inactive »…).
    UfwServiceState,
    /// Action systemd sur le service ufw (start/stop/restart).
    UfwServiceAction {
        action: ServiceAction,
    },
    // Fail2Ban
    F2bStatus,
    /// Détails d'une prison (status + bannedips + paramètres).
    F2bJail {
        jail: String,
    },
    F2bBanIp {
        jail: String,
        ip: String,
    },
    F2bUnbanIp {
        jail: String,
        ip: String,
    },
    F2bBannedAll,
    F2bServiceAction {
        action: ServiceAction,
    },
    /// État systemd du service fail2ban (« active », « inactive »…).
    ServiceState,
    F2bReloadJail {
        jail: Option<String>,
    },
    F2bLogs {
        which: LogSource,
        lines: u32,
    },
    // ClamAV
    /// États systemd de clamav-daemon et clamav-freshclam.
    ClamServicesState,
    /// Action systemd sur une unité ClamAV.
    ClamServiceAction {
        unit: String,
        action: ServiceAction,
    },
    /// Bases de signatures (moteur, nombre, date).
    ClamDbInfo,
    /// Mise à jour des bases (redémarre clamav-freshclam).
    ClamUpdate,
    /// Analyse antivirus d'un chemin.
    ClamScan {
        path: String,
        use_daemon: bool,
        /// Plafond de processeur en pour cent (voir
        /// [`clamav::ScanOptions::cpu_cap`]).
        cpu_cap: Option<u8>,
    },
    /// Journaux d'une unité ClamAV.
    ClamLogs {
        which: ClamLogSource,
        lines: u32,
    },
    // Entretien
    /// Diagnostic d'occupation de la cible (lecture seule).
    MaintDiag,
    /// Exécute une routine de nettoyage. Les arguments système sont figés
    /// dans le cœur : l'interface ne fournit qu'une tâche et une durée de
    /// rétention pour les journaux.
    MaintRun {
        task: MaintTask,
        retention: JournalRetention,
    },
    // Installation des services
    /// Installe un service absent (paquets figés, voir [`install::plan`]).
    /// `ssh_port` est le seul paramètre : le port à laisser ouvert lorsque
    /// UFW est installé.
    InstallService {
        service: Service,
        ssh_port: u16,
    },
    /// Sonde la présence d'un outil sur la cible (`--version`, lecture seule).
    ProbeTool {
        tool: Tool,
    },
    // Politique Fail2Ban
    /// Dépose la politique Fail2Ban recommandée (contenu figé, voir
    /// [`crate::jail`]) puis redémarre le service. Réservé à la machine
    /// locale : la configuration système ne traverse jamais le réseau.
    F2bPolicy,
}

/// Résultat typé d'une opération.
#[derive(Debug, Clone)]
pub enum OpResult {
    Pong,
    Ack,
    FirewallStatus(Box<FirewallStatus>),
    Rules(Vec<Rule>),
    AppProfiles(Vec<String>),
    Report(String),
    F2bGlobal(Box<F2bGlobal>),
    F2bJail(Box<JailInfo>),
    BannedAll(Vec<(String, Vec<String>)>),
    ClamServices(String, String),
    ClamDb(Box<ClamDb>),
    ClamScanResult(Box<ClamScanResult>),
    MaintDiag(Box<MaintDiag>),
    MaintReport(Box<MaintReport>),
    InstallReport(Box<InstallReport>),
    ToolStatus(ToolStatus),
    Text(String),
}

impl Op {
    /// Libellé court pour le journal.
    pub fn describe(&self) -> &'static str {
        match self {
            Op::Ping => "Test de connexion",
            Op::UfwStatus => "UFW : état",
            Op::UfwRules => "UFW : règles",
            Op::UfwEnable => "UFW : activation",
            Op::UfwDisable => "UFW : désactivation",
            Op::UfwReload => "UFW : rechargement",
            Op::UfwReset => "UFW : réinitialisation",
            Op::UfwSetDefault { .. } => "UFW : politique par défaut",
            Op::UfwSetLogging { .. } => "UFW : journalisation",
            Op::UfwAddRule { .. } => "UFW : ajout de règle",
            Op::UfwDeleteRule { .. } => "UFW : suppression de règle",
            Op::UfwAppProfiles => "UFW : profils",
            Op::UfwReport => "UFW : rapport",
            Op::UfwServiceState => "UFW : état du service",
            Op::UfwServiceAction { .. } => "UFW : service",
            Op::F2bStatus => "Fail2Ban : état",
            Op::F2bJail { .. } => "Fail2Ban : prison",
            Op::F2bBanIp { .. } => "Fail2Ban : bannissement",
            Op::F2bUnbanIp { .. } => "Fail2Ban : débannissement",
            Op::F2bBannedAll => "Fail2Ban : IP bannies",
            Op::F2bServiceAction { .. } => "Fail2Ban : service",
            Op::ServiceState => "Fail2Ban : état du service",
            Op::F2bReloadJail { .. } => "Fail2Ban : rechargement",
            Op::F2bLogs { .. } => "Journaux système",
            Op::ClamServicesState => "ClamAV : état des services",
            Op::ClamServiceAction { .. } => "ClamAV : service",
            Op::ClamDbInfo => "ClamAV : bases de signatures",
            Op::ClamUpdate => "ClamAV : mise à jour des bases",
            Op::ClamScan { .. } => "ClamAV : analyse",
            Op::ClamLogs { .. } => "ClamAV : journaux",
            Op::MaintDiag => "Entretien : diagnostic",
            Op::MaintRun { task, .. } => task.describe(),
            Op::InstallService { .. } => "Service : installation",
            Op::ProbeTool { .. } => "Service : présence",
            Op::F2bPolicy => "Fail2Ban : politique recommandée",
        }
    }
}

/// Exécute une opération sur un transport.
pub async fn run_op(t: &dyn Transport, op: &Op) -> Result<OpResult, CoreError> {
    run_op_with(t, op, None).await
}

/// Comme [`run_op`], en suivant en direct la sortie des analyses ClamAV :
/// chaque ligne de l'outil (fichier annoncé, verdict) est passée à `sink`.
pub async fn run_op_with(
    t: &dyn Transport,
    op: &Op,
    sweep: Option<crate::transport::LineSink<'_>>,
) -> Result<OpResult, CoreError> {
    match op {
        Op::Ping => {
            let out = crate::transport::exec_lax(t, &CommandSpec::new(crate::exec::Program::Fail2banClient, &["ping"])).await?;
            let _ = out;
            Ok(OpResult::Pong)
        }
        Op::UfwStatus => ufw::status(t).await.map(|s| OpResult::FirewallStatus(Box::new(s))),
        Op::UfwRules => ufw::rules(t).await.map(OpResult::Rules),
        Op::UfwEnable => ufw::enable(t).await.map(|_| OpResult::Ack),
        Op::UfwDisable => ufw::disable(t).await.map(|_| OpResult::Ack),
        Op::UfwReload => ufw::reload(t).await.map(|_| OpResult::Ack),
        Op::UfwReset => ufw::reset(t).await.map(|_| OpResult::Ack),
        Op::UfwSetDefault { dir, policy } => {
            ufw::set_default(t, *dir, *policy).await.map(|_| OpResult::Ack)
        }
        Op::UfwSetLogging { level } => {
            ufw::set_logging(t, *level).await.map(|_| OpResult::Ack)
        }
        Op::UfwAddRule { rule } => ufw::add_rule(t, rule).await.map(|_| OpResult::Ack),
        Op::UfwDeleteRule { index } => {
            ufw::delete_rule(t, *index).await.map(|_| OpResult::Ack)
        }
        Op::UfwAppProfiles => ufw::app_profiles(t).await.map(OpResult::AppProfiles),
        Op::UfwReport => ufw::report(t).await.map(OpResult::Report),
        Op::UfwServiceState => ufw::service_state(t).await.map(OpResult::Text),
        Op::UfwServiceAction { action } => {
            ufw::service_action(t, action.systemctl_name()).await.map(|_| OpResult::Ack)
        }
        Op::F2bStatus => f2b::global_status(t).await.map(|g| OpResult::F2bGlobal(Box::new(g))),
        Op::F2bJail { jail } => f2b::jail_status(t, jail).await.map(|j| OpResult::F2bJail(Box::new(j))),
        Op::F2bBanIp { jail, ip } => f2b::ban_ip(t, jail, ip).await.map(|_| OpResult::Ack),
        Op::F2bUnbanIp { jail, ip } => f2b::unban_ip(t, jail, ip).await.map(|_| OpResult::Ack),
        Op::F2bBannedAll => f2b::banned_all(t).await.map(OpResult::BannedAll),
        Op::F2bServiceAction { action } => {
            f2b::service_action(t, action.systemctl_name()).await.map(|_| OpResult::Ack)
        }
        Op::ServiceState => f2b::service_state(t).await.map(OpResult::Text),
        Op::F2bReloadJail { jail } => f2b::reload(t, jail.as_deref()).await.map(|_| OpResult::Ack),
        Op::F2bLogs { which, lines } => {
            f2b::system_logs(t, *which, *lines).await.map(OpResult::Text)
        }
        Op::ClamServicesState => clamav::services_state(t)
            .await
            .map(|(d, f)| OpResult::ClamServices(d, f)),
        Op::ClamServiceAction { unit, action } => clamav::service_action(
            t,
            unit,
            action.systemctl_name(),
        )
        .await
        .map(|_| OpResult::Ack),
        Op::ClamDbInfo => clamav::db_info(t).await.map(|db| OpResult::ClamDb(Box::new(db))),
        Op::ClamUpdate => {
            clamav::service_action(t, "clamav-freshclam", "restart")
                .await
                .map(|_| OpResult::Ack)
        }
        Op::ClamScan {
            path,
            use_daemon,
            cpu_cap,
        } => {
            let opts = clamav::ScanOptions {
                use_daemon: *use_daemon,
                cpu_cap: *cpu_cap,
            };
            clamav::scan(t, path, opts, sweep)
                .await
                .map(|r| OpResult::ClamScanResult(Box::new(r)))
        }
        Op::ClamLogs { which, lines } => {
            clamav::logs(t, *which, *lines).await.map(OpResult::Text)
        }
        Op::MaintDiag => maintenance::diagnose(t)
            .await
            .map(|d| OpResult::MaintDiag(Box::new(d))),
        Op::MaintRun { task, retention } => maintenance::run_task(t, *task, *retention)
            .await
            .map(|r| OpResult::MaintReport(Box::new(r))),
        Op::InstallService { service, ssh_port } => install::run(t, *service, *ssh_port)
            .await
            .map(|r| OpResult::InstallReport(Box::new(r))),
        Op::ProbeTool { tool } => Ok(OpResult::ToolStatus(install::probe(t, *tool).await)),
        Op::F2bPolicy => {
            if !t.is_local() {
                return Err(CoreError::Other(
                    "la politique Fail2Ban ne s'applique qu'à la machine locale".into(),
                ));
            }
            // 1. dépôt du fichier figé (aucun argument, aucun choix possible).
            let out = crate::transport::exec_lax(
                t,
                &CommandSpec::new(crate::exec::Program::JailPolicy, &[]),
            )
            .await?;
            if !out.success() {
                let mut stderr = out.stderr.trim().to_string();
                if stderr.is_empty() {
                    stderr = out.stdout.trim().to_string();
                }
                return Err(CoreError::CommandFailed {
                    program: "politique Fail2Ban".into(),
                    code: out.code,
                    stderr,
                });
            }
            // 2. prise en compte par le service.
            crate::transport::exec_checked(
                t,
                &CommandSpec::new(crate::exec::Program::Systemctl, &["restart", "fail2ban"]),
            )
            .await?;
            Ok(OpResult::Ack)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::ExecOutput;
    use async_trait::async_trait;
    use std::sync::Mutex;

    /// Transport factice : réponses scriptées pour les tests.
    struct FakeTransport {
        responses: Mutex<Vec<(CommandSpec, ExecOutput)>>,
        /// Le transport simule-t-il la machine locale ?
        local: bool,
    }

    #[async_trait]
    impl Transport for FakeTransport {
        async fn exec(&self, spec: &CommandSpec) -> Result<ExecOutput, CoreError> {
            let mut r = self.responses.lock().unwrap();
            if let Some(pos) = r.iter().position(|(s, _)| s == spec) {
                let (_, out) = r.remove(pos);
                return Ok(out);
            }
            Ok(ExecOutput {
                stdout: String::new(),
                stderr: format!("pas de réponse scriptée pour {}", spec.display()),
                code: 1,
            })
        }
        fn describe(&self) -> String {
            "FakeTransport".into()
        }

        fn is_local(&self) -> bool {
            self.local
        }
    }

    fn t_with(spec: CommandSpec, out: ExecOutput) -> FakeTransport {
        FakeTransport {
            responses: Mutex::new(vec![(spec, out)]),
            local: false,
        }
    }

    fn ok_out(stdout: &str) -> ExecOutput {
        ExecOutput {
            stdout: stdout.into(),
            stderr: String::new(),
            code: 0,
        }
    }

    #[tokio::test]
    async fn op_ufw_status_parse_la_sortie() {
        let t = t_with(
            CommandSpec::new(crate::exec::Program::Ufw, &["status", "verbose"]),
            ok_out("Status: active\nLogging: on (low)\nDefault: deny (incoming), allow (outgoing), deny (routed)\n"),
        );
        let res = run_op(&t, &Op::UfwStatus).await.unwrap();
        match res {
            OpResult::FirewallStatus(s) => {
                assert!(s.active);
                assert_eq!(s.defaults.incoming, Some(Policy::Deny));
                assert!(!s.defaults.routed_disabled);
            }
            _ => panic!("mauvais type de résultat"),
        }
    }

    #[tokio::test]
    async fn op_ufw_add_rule_envoie_les_bons_arguments() {
        // NewRule de test : Proto::Any → forme simple « allow 8080 ».
        let t = t_with(
            CommandSpec::new(crate::exec::Program::Ufw, &["allow", "8080"]),
            ok_out("Rule added\n"),
        );
        let rule = NewRule {
            action: RuleAction::Allow,
            dir: NewRuleDir::In,
            port: Some("8080".into()),
            proto: Proto::Any,
            from_addr: None,
            to_addr: None,
            app_profile: None,
            insert_at: None,
            comment: None,
        };
        run_op(&t, &Op::UfwAddRule { rule }).await.unwrap();
    }

    #[tokio::test]
    async fn op_erreur_remonte_le_stderr() {
        let t = FakeTransport {
            local: false,
            responses: Mutex::new(vec![(
                CommandSpec::new(crate::exec::Program::Ufw, &["enable"]),
                ExecOutput {
                    stdout: String::new(),
                    stderr: "ERROR: problème\n".into(),
                    code: 1,
                },
            )]),
        };
        let err = run_op(&t, &Op::UfwEnable).await.unwrap_err();
        match err {
            CoreError::CommandFailed { stderr, .. } => assert!(stderr.contains("problème")),
            other => panic!("mauvaise erreur : {other:?}"),
        }
    }

    #[tokio::test]
    async fn op_f2b_ban_ip() {
        let t = t_with(
            CommandSpec::new(crate::exec::Program::Fail2banClient, &["set", "sshd", "banip", "1.2.3.4"]),
            ok_out("1\n"),
        );
        run_op(&t, &Op::F2bBanIp { jail: "sshd".into(), ip: "1.2.3.4".into() }).await.unwrap();
    }

    /// Transport factice multi-réponses : chaque spec est servie une fois.
    fn t_multi(pairs: Vec<(CommandSpec, ExecOutput)>) -> FakeTransport {
        FakeTransport {
            responses: Mutex::new(pairs),
            local: false,
        }
    }

    /// Même transport, mais présenté comme la machine locale.
    fn local(mut t: FakeTransport) -> FakeTransport {
        t.local = true;
        t
    }

    #[tokio::test]
    async fn op_maint_diag_agrege_les_mesures() {
        let t = t_multi(vec![
            (
                CommandSpec::new(crate::exec::Program::Du, &["-sk", "/var/cache/apt/archives"]),
                ok_out("409600\t/var/cache/apt/archives\n"),
            ),
            (
                CommandSpec::new(crate::exec::Program::Du, &["-sk", "/var/log"]),
                ExecOutput { stdout: "1024\t/var/log\n".into(), stderr: "permission".into(), code: 1 },
            ),
            (
                CommandSpec::new(crate::exec::Program::Du, &["-sk", "/tmp"]),
                ok_out("2048\t/tmp\n"),
            ),
            (
                CommandSpec::new(crate::exec::Program::Du, &["-sk", "/var/tmp"]),
                ok_out("0\t/var/tmp\n"),
            ),
            (
                CommandSpec::new(crate::exec::Program::Journalctl, &["--disk-usage"]),
                ok_out("Archived and active journals take up 95M in the file system.\n"),
            ),
            (
                CommandSpec::new(crate::exec::Program::Df, &["-B1", "/"]),
                ok_out("Filesystem 1B-blocks Used Available Use% Mounted\n/dev/root 1000 400 600 40% /\n"),
            ),
            (
                CommandSpec::new(crate::exec::Program::Uname, &["-r"]),
                ok_out("7.3.9+deb14-amd64\n"),
            ),
            (
                CommandSpec::new(
                    crate::exec::Program::DpkgQuery,
                    &["-W", crate::exec::DPKG_FORMAT, "linux-image-*"],
                ),
                ok_out(
                    "linux-image-7.3.8+deb14-amd64 7.3.8-1 install ok installed\n\
                     linux-image-7.3.9+deb14-amd64 7.3.9-1 install ok installed\n\
                     linux-image-amd64 7.3.9-1 install ok installed\n",
                ),
            ),
            (
                CommandSpec::new(
                    crate::exec::Program::DpkgQuery,
                    &["-W", crate::exec::DPKG_FORMAT, "linux-headers-*"],
                ),
                ok_out(""),
            ),
            (
                CommandSpec::new(crate::exec::Program::AptGet, &["-s", "autoremove"]),
                ok_out("Remv linux-image-7.3.8+deb14-amd64 [7.3.8-1]\n"),
            ),
            (
                CommandSpec::new(crate::exec::Program::Snap, &["version"]),
                ok_out("snap 2.63\n"),
            ),
            (
                CommandSpec::new(crate::exec::Program::Snap, &["list", "--all"]),
                ok_out(
                    "Name Version Rev Tracking Publisher Notes\n\
                     core18 20240401 2812 latest/stable canonical disabled\n",
                ),
            ),
            (
                CommandSpec::new(crate::exec::Program::Flatpak, &["--version"]),
                ExecOutput { stdout: String::new(), stderr: "not found".into(), code: 1 },
            ),
            (
                CommandSpec::new(crate::exec::Program::Docker, &["--version"]),
                ok_out("Docker version 27.0.3\n"),
            ),
            (
                CommandSpec::new(crate::exec::Program::Docker, &["system", "df"]),
                ok_out("TYPE TOTAL ACTIVE SIZE RECLAIMABLE\nImages 12 3 4.2GB 1.1GB\n"),
            ),
        ]);

        match run_op(&t, &Op::MaintDiag).await.unwrap() {
            OpResult::MaintDiag(d) => {
                assert_eq!(d.apt_cache_bytes, Some(409_600 * 1024));
                assert_eq!(d.log_bytes, Some(1024 * 1024));
                assert_eq!(d.tmp_bytes, Some(2 * 1024 * 1024));
                assert_eq!(d.journal_bytes, Some(95 * 1024 * 1024));
                assert_eq!(d.fs_total_bytes, Some(1000));
                assert_eq!(d.fs_free_bytes, Some(600));
                assert_eq!(d.apt_removable, Some(1));
                assert_eq!(d.running_kernel.as_deref(), Some("7.3.9+deb14-amd64"));
                assert_eq!(d.kernels.len(), 2);
                assert_eq!(d.snap_revisions.len(), 1);
                assert!(d.snap_present);
                assert!(!d.flatpak_present);
                assert!(d.docker_present);
                // Deux noyaux installés seulement : le plus récent hors courant
                // est conservé par sécurité, rien n'est supprimable.
                assert_eq!(d.removable_kernels(), 0);
            }
            other => panic!("mauvais type de résultat : {other:?}"),
        }
    }

    #[tokio::test]
    async fn op_maint_noyaux_purge_la_liste_calculee() {
        let t = t_multi(vec![
            (
                CommandSpec::new(crate::exec::Program::Uname, &["-r"]),
                ok_out("7.3.9+deb14-amd64\n"),
            ),
            (
                CommandSpec::new(
                    crate::exec::Program::DpkgQuery,
                    &["-W", crate::exec::DPKG_FORMAT, "linux-image-*"],
                ),
                ok_out(
                    "linux-image-6.12.107+deb13-amd64 6.12.107-1 install ok installed\n\
                     linux-image-6.12.118+deb13-amd64 6.12.118-1 install ok installed\n\
                     linux-image-7.3.8+deb14-amd64 7.3.8-1 install ok installed\n\
                     linux-image-7.3.9+deb14-amd64 7.3.9-1 install ok installed\n",
                ),
            ),
            (
                CommandSpec::new(
                    crate::exec::Program::DpkgQuery,
                    &["-W", crate::exec::DPKG_FORMAT, "linux-headers-*"],
                ),
                ok_out(""),
            ),
            (
                CommandSpec::new(
                    crate::exec::Program::AptGet,
                    &[
                        "purge",
                        "-y",
                        "linux-image-6.12.107+deb13-amd64",
                        "linux-image-6.12.118+deb13-amd64",
                    ],
                ),
                ok_out("Suppression de linux-image-6.12.107+deb13-amd64 (6.12.107-1)…\n"),
            ),
        ]);
        let res = run_op(
            &t,
            &Op::MaintRun {
                task: crate::maintenance::MaintTask::Kernels,
                retention: crate::maintenance::JournalRetention::Days14,
            },
        )
        .await
        .unwrap();
        match res {
            OpResult::MaintReport(r) => {
                assert!(r.summary.contains("2 noyau"), "résumé : {}", r.summary);
                assert!(r.details.iter().any(|l| l.contains("Suppression de")));
                assert!(r.errors.is_empty());
            }
            other => panic!("mauvais type de résultat : {other:?}"),
        }
    }

    /// Aucun noyau à retirer : la commande apt-get purge ne doit **pas**
    /// être envoyée (le transport factice n'a aucune réponse scriptée et
    /// échouerait).
    #[tokio::test]
    async fn op_maint_noyaux_ne_purge_rien_sans_plan() {
        let t = t_multi(vec![
            (
                CommandSpec::new(crate::exec::Program::Uname, &["-r"]),
                ok_out("7.3.9+deb14-amd64\n"),
            ),
            (
                CommandSpec::new(
                    crate::exec::Program::DpkgQuery,
                    &["-W", crate::exec::DPKG_FORMAT, "linux-image-*"],
                ),
                ok_out("linux-image-7.3.9+deb14-amd64 7.3.9-1 install ok installed\n"),
            ),
            (
                CommandSpec::new(
                    crate::exec::Program::DpkgQuery,
                    &["-W", crate::exec::DPKG_FORMAT, "linux-headers-*"],
                ),
                ok_out(""),
            ),
        ]);
        match run_op(
            &t,
            &Op::MaintRun {
                task: crate::maintenance::MaintTask::Kernels,
                retention: crate::maintenance::JournalRetention::Days7,
            },
        )
        .await
        .unwrap()
        {
            OpResult::MaintReport(r) => {
                assert!(r.summary.contains("aucun ancien noyau"), "résumé : {}", r.summary);
            }
            other => panic!("mauvais type de résultat : {other:?}"),
        }
    }

    #[tokio::test]
    async fn installation_ufw_ouvre_le_port_ssh_avant_d_activer() {
        let ufw = |a: &[&str]| CommandSpec::new(crate::exec::Program::Ufw, a);
        let t = t_multi(vec![
            (
                CommandSpec::new(crate::exec::Program::AptGet, &["update"]),
                ok_out(""),
            ),
            (
                CommandSpec::new(
                    crate::exec::Program::AptGet,
                    &["install", "-y", "--no-install-recommends", "ufw"],
                ),
                ok_out(""),
            ),
            (ufw(&["default", "deny", "incoming"]), ok_out("")),
            (ufw(&["default", "allow", "outgoing"]), ok_out("")),
            (
                ufw(&["allow", "2222/tcp", "comment", "SSH (Bastion)"]),
                ok_out("Rule added\n"),
            ),
            (ufw(&["--force", "enable"]), ok_out("Firewall is active\n")),
        ]);
        match run_op(
            &t,
            &Op::InstallService {
                service: Service::Ufw,
                ssh_port: 2222,
            },
        )
        .await
        .unwrap()
        {
            OpResult::InstallReport(r) => {
                assert!(r.complete(), "séquence incomplète : {r:?}");
                assert!(r.installed());
                assert_eq!(r.outcomes.len(), 6);
            }
            other => panic!("mauvais type de résultat : {other:?}"),
        }
    }

    #[tokio::test]
    async fn installation_ufw_n_active_jamais_sans_la_regle_ssh() {
        // La règle SSH échoue : le pare-feu ne doit pas être activé.
        let ufw = |a: &[&str]| CommandSpec::new(crate::exec::Program::Ufw, a);
        let t = t_multi(vec![
            (
                CommandSpec::new(crate::exec::Program::AptGet, &["update"]),
                ok_out(""),
            ),
            (
                CommandSpec::new(
                    crate::exec::Program::AptGet,
                    &["install", "-y", "--no-install-recommends", "ufw"],
                ),
                ok_out(""),
            ),
            (ufw(&["default", "deny", "incoming"]), ok_out("")),
            (ufw(&["default", "allow", "outgoing"]), ok_out("")),
            (
                ufw(&["allow", "22/tcp", "comment", "SSH (Bastion)"]),
                ExecOutput {
                    stdout: String::new(),
                    stderr: "ERROR: Could not add rule".into(),
                    code: 1,
                },
            ),
            // Aucune réponse scriptée pour « --force enable » : l'exécuter
            // produirait une erreur « pas de réponse scriptée ».
            (ufw(&["--force", "enable"]), ok_out("")),
        ]);
        match run_op(
            &t,
            &Op::InstallService {
                service: Service::Ufw,
                ssh_port: 22,
            },
        )
        .await
        .unwrap()
        {
            OpResult::InstallReport(r) => {
                assert!(!r.complete());
                assert_eq!(r.outcomes.len(), 5, "activation non tentée");
                let (kind, _) = r.aborted.clone().unwrap();
                assert!(matches!(kind, crate::install::StepKind::UfwAllowSsh { .. }));
                assert!(r.error().unwrap().contains("Could not add rule"));
            }
            other => panic!("mauvais type de résultat : {other:?}"),
        }
    }

    /// Politique Fail2Ban : dépôt du fichier figé **puis** redémarrage, et
    /// uniquement sur la machine locale.
    #[tokio::test]
    async fn politique_fail2ban_locale() {
        let t = local(t_multi(vec![
            (
                CommandSpec::new(crate::exec::Program::JailPolicy, &[]),
                ok_out("/etc/fail2ban/jail.d/50-bastion.conf installé\n"),
            ),
            (
                CommandSpec::new(crate::exec::Program::Systemctl, &["restart", "fail2ban"]),
                ok_out(""),
            ),
        ]));
        assert!(matches!(
            run_op(&t, &Op::F2bPolicy).await.unwrap(),
            OpResult::Ack
        ));

        // Cible distante : refus avant toute écriture.
        let distant = t_multi(vec![(
            CommandSpec::new(crate::exec::Program::JailPolicy, &[]),
            ok_out(""),
        )]);
        let err = run_op(&distant, &Op::F2bPolicy).await.unwrap_err();
        assert!(err.to_string().contains("machine locale"), "{err}");
    }

    /// Fail2Ban absent : l'écriture échoue et le service n'est pas redémarré.
    #[tokio::test]
    async fn politique_refusee_si_le_fichier_ne_peut_pas_etre_ecrit() {
        let t = local(t_with(
            CommandSpec::new(crate::exec::Program::JailPolicy, &[]),
            ExecOutput {
                stdout: String::new(),
                stderr: "Fail2Ban n'est pas installé sur cette machine (/etc/fail2ban absent)".into(),
                code: 1,
            },
        ));
        let err = run_op(&t, &Op::F2bPolicy).await.unwrap_err();
        match err {
            CoreError::CommandFailed { stderr, .. } => {
                assert!(stderr.contains("n'est pas installé"), "{stderr}")
            }
            other => panic!("mauvaise erreur : {other:?}"),
        }
    }

    #[tokio::test]
    async fn sonde_outil_installe_et_absent() {
        let t = t_with(
            CommandSpec::new(crate::exec::Program::Fail2banClient, &["--version"]),
            ok_out("Fail2Ban v1.1.0\n"),
        );
        match run_op(&t, &Op::ProbeTool { tool: Tool::Fail2ban }).await.unwrap() {
            OpResult::ToolStatus(s) => {
                assert_eq!(s, ToolStatus::Installed("Fail2Ban v1.1.0".into()))
            }
            other => panic!("mauvais type de résultat : {other:?}"),
        }

        // Binaire absent : 127 en SSH.
        let t = t_with(
            CommandSpec::new(crate::exec::Program::Ufw, &["--version"]),
            ExecOutput {
                stdout: String::new(),
                stderr: "bash: ufw: command not found".into(),
                code: 127,
            },
        );
        match run_op(&t, &Op::ProbeTool { tool: Tool::Ufw }).await.unwrap() {
            OpResult::ToolStatus(s) => assert!(s.is_missing()),
            other => panic!("mauvais type de résultat : {other:?}"),
        }
    }

    #[tokio::test]
    async fn op_ufw_service_etat_et_redemarrage() {        let t = t_with(
            CommandSpec::new(crate::exec::Program::Systemctl, &["is-active", "ufw"]),
            ok_out("active\n"),
        );
        match run_op(&t, &Op::UfwServiceState).await.unwrap() {
            OpResult::Text(s) => assert_eq!(s, "active"),
            other => panic!("mauvais type de résultat : {other:?}"),
        }

        let t = t_with(
            CommandSpec::new(crate::exec::Program::Systemctl, &["restart", "ufw"]),
            ok_out(""),
        );
        run_op(&t, &Op::UfwServiceAction { action: ServiceAction::Restart }).await.unwrap();
    }
}

