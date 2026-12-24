//! Installation des services gérés par Bastion (UFW, Fail2Ban, ClamAV).
//!
//! La séquence de commandes est figée ici : l'interface ne fournit qu'un
//! [`Service`] et le port SSH à préserver. Aucun nom de paquet, aucune option
//! ne vient de l'extérieur ; chaque étape reste une [`CommandSpec`] validée
//! par la liste blanche, comme n'importe quelle autre commande.
//!
//! Deux règles de sûreté portent le module :
//!
//! 1. une étape *obligatoire* en échec interrompt la séquence ;
//! 2. pour UFW, l'activation est la **dernière** étape et n'est atteinte que
//!    si la règle SSH a été ajoutée — un pare-feu n'est jamais activé sans
//!    que l'accès d'administration soit préservé.

use crate::error::CoreError;
use crate::exec::{CommandSpec, Program};
use crate::transport::{exec_lax, ExecOutput, Transport};

/// Services que Bastion sait installer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Service {
    Ufw,
    Fail2ban,
    Clamav,
}

impl Service {
    /// Identifiant stable (journal, préférences, tests).
    pub fn key(self) -> &'static str {
        match self {
            Service::Ufw => "ufw",
            Service::Fail2ban => "fail2ban",
            Service::Clamav => "clamav",
        }
    }

    /// Paquets Debian installés par l'étape principale, dans cet ordre exact
    /// (voir `exec::INSTALL_SETS`).
    pub fn packages(self) -> &'static [&'static str] {
        match self {
            Service::Ufw => &["ufw"],
            Service::Fail2ban => &["fail2ban"],
            Service::Clamav => &["clamav", "clamav-daemon", "clamav-freshclam"],
        }
    }

    /// Paquets complémentaires, installés par une étape *facultative*.
    ///
    /// `clamdscan` est le client qui interroge le démon : depuis Debian 11
    /// il vit dans son propre paquet, seulement *recommandé* par
    /// `clamav-daemon`. Une installation en `--no-install-recommends` le
    /// laisse donc de côté, et l'analyse via le démon échoue (« programme
    /// clamdscan introuvable ») alors que ClamAV est bien installé. Le
    /// paquet étant absent des distributions plus anciennes, il est
    /// installé à part pour ne jamais faire échouer l'installation.
    pub fn extra_packages(self) -> &'static [&'static str] {
        match self {
            Service::Clamav => &["clamdscan"],
            _ => &[],
        }
    }

    /// Tous les paquets de l'installation, dans l'ordre annoncé à
    /// l'utilisateur (principal puis complémentaires).
    pub fn all_packages(self) -> Vec<&'static str> {
        let mut all = self.packages().to_vec();
        all.extend(self.extra_packages());
        all
    }

    /// Outil sondé pour savoir si le service est présent.
    pub fn tool(self) -> Tool {
        match self {
            Service::Ufw => Tool::Ufw,
            Service::Fail2ban => Tool::Fail2ban,
            Service::Clamav => Tool::Clamav,
        }
    }

    pub fn from_key(s: &str) -> Option<Service> {
        match s {
            "ufw" => Some(Service::Ufw),
            "fail2ban" => Some(Service::Fail2ban),
            "clamav" => Some(Service::Clamav),
            _ => None,
        }
    }
}

/// Une étape de la séquence d'installation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepKind {
    /// `apt-get update` : rafraîchit la liste des paquets disponibles.
    UpdateLists,
    /// `apt-get install` des paquets du service.
    InstallPackages,
    /// `apt-get install` d'un paquet complémentaire, facultatif : absent de
    /// certaines distributions (voir [`Service::extra_packages`]).
    InstallExtraPackages,
    /// Politique entrante par défaut : refus.
    UfwDefaultDenyIncoming,
    /// Politique sortante par défaut : autorisation (navigation, mises à jour).
    UfwDefaultAllowOutgoing,
    /// Seul port entrant laissé ouvert : SSH.
    UfwAllowSsh { port: u16 },
    /// Activation du pare-feu (dernière étape).
    UfwEnable,
    /// `systemctl enable` : le service redémarre avec la machine.
    EnableUnit { unit: &'static str },
    /// `systemctl start`.
    StartUnit { unit: &'static str },
}

/// Étape exécutable : nature, commande exacte, et caractère obligatoire.
#[derive(Debug, Clone)]
pub struct Step {
    pub kind: StepKind,
    pub spec: CommandSpec,
    /// En cas d'échec : interrompt la séquence (`true`) ou continue (`false`).
    pub required: bool,
}

/// Compose la séquence d'installation d'un service.
///
/// `ssh_port` est le seul paramètre variable : il est borné au type `u16`,
/// interpolé dans une forme de règle fixe, et complété par 22 s'il est nul
/// (port inconnu). Aucun port supplémentaire n'est ouvert.
pub fn plan(service: Service, ssh_port: u16) -> Vec<Step> {
    let ssh_port = if ssh_port == 0 { 22 } else { ssh_port };
    let mut steps = vec![
        Step {
            kind: StepKind::UpdateLists,
            spec: CommandSpec::new(Program::AptGet, &["update"]),
            required: true,
        },
        Step {
            kind: StepKind::InstallPackages,
            spec: install_spec(service),
            required: true,
        },
    ];

    // Paquets complémentaires : jamais obligatoires (une distribution plus
    // ancienne peut ne pas les fournir), donc jamais bloquants.
    if let Some(spec) = extra_install_spec(service) {
        steps.push(Step {
            kind: StepKind::InstallExtraPackages,
            spec,
            required: false,
        });
    }

    match service {
        Service::Ufw => {
            steps.push(Step {
                kind: StepKind::UfwDefaultDenyIncoming,
                spec: CommandSpec::new(Program::Ufw, &["default", "deny", "incoming"]),
                required: true,
            });
            steps.push(Step {
                kind: StepKind::UfwDefaultAllowOutgoing,
                spec: CommandSpec::new(Program::Ufw, &["default", "allow", "outgoing"]),
                required: true,
            });
            // Abréviation de la règle : « allow 22/tcp comment 'SSH (Bastion)' ».
            let rule = format!("{ssh_port}/tcp");
            steps.push(Step {
                kind: StepKind::UfwAllowSsh { port: ssh_port },
                spec: CommandSpec::new(
                    Program::Ufw,
                    &["allow", &rule, "comment", "SSH (Bastion)"],
                ),
                required: true,
            });
            steps.push(Step {
                kind: StepKind::UfwEnable,
                spec: CommandSpec::new(Program::Ufw, &["--force", "enable"]),
                required: true,
            });
        }
        Service::Fail2ban => {
            steps.push(Step {
                kind: StepKind::EnableUnit { unit: "fail2ban" },
                spec: CommandSpec::new(Program::Systemctl, &["enable", "fail2ban"]),
                required: true,
            });
            steps.push(Step {
                kind: StepKind::StartUnit { unit: "fail2ban" },
                spec: CommandSpec::new(Program::Systemctl, &["start", "fail2ban"]),
                required: true,
            });
        }
        Service::Clamav => {
            // Le démon a besoin des signatures : freshclam d'abord, sans
            // bloquer l'installation si le téléchargement échoue (réseau).
            steps.push(Step {
                kind: StepKind::EnableUnit { unit: "clamav-freshclam" },
                spec: CommandSpec::new(Program::Systemctl, &["enable", "clamav-freshclam"]),
                required: false,
            });
            steps.push(Step {
                kind: StepKind::StartUnit { unit: "clamav-freshclam" },
                spec: CommandSpec::new(Program::Systemctl, &["start", "clamav-freshclam"]),
                required: false,
            });
            steps.push(Step {
                kind: StepKind::EnableUnit { unit: "clamav-daemon" },
                spec: CommandSpec::new(Program::Systemctl, &["enable", "clamav-daemon"]),
                required: false,
            });
            steps.push(Step {
                kind: StepKind::StartUnit { unit: "clamav-daemon" },
                spec: CommandSpec::new(Program::Systemctl, &["start", "clamav-daemon"]),
                required: false,
            });
        }
    }
    steps
}

fn install_spec(service: Service) -> CommandSpec {
    let mut args = vec!["install", "-y", "--no-install-recommends"];
    args.extend(service.packages());
    CommandSpec::new(Program::AptGet, &args)
}

/// Installation des paquets complémentaires, s'il y en a.
fn extra_install_spec(service: Service) -> Option<CommandSpec> {
    let extra = service.extra_packages();
    if extra.is_empty() {
        return None;
    }
    let mut args = vec!["install", "-y", "--no-install-recommends"];
    args.extend(extra);
    Some(CommandSpec::new(Program::AptGet, &args))
}

/// Résultat d'une étape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepOutcome {
    pub kind: StepKind,
    pub ok: bool,
    /// Message d'erreur (queue de stderr) quand l'étape a échoué.
    pub detail: String,
}

/// Bilan d'une installation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallReport {
    pub service: Service,
    pub outcomes: Vec<StepOutcome>,
    /// Première étape obligatoire en échec : la séquence s'est arrêtée là.
    pub aborted: Option<(StepKind, String)>,
}

impl InstallReport {
    /// Les paquets sont-ils installés ? (l'étape d'installation a réussi)
    pub fn installed(&self) -> bool {
        self.outcomes
            .iter()
            .any(|o| o.kind == StepKind::InstallPackages && o.ok)
    }

    /// Le paquet complémentaire a-t-il été installé ? (client du démon
    /// ClamAV, facultatif sur les distributions anciennes)
    pub fn extra_installed(&self) -> bool {
        self.outcomes
            .iter()
            .any(|o| o.kind == StepKind::InstallExtraPackages && o.ok)
    }

    /// Tout ce qui était obligatoire a-t-il réussi ?
    pub fn complete(&self) -> bool {
        self.aborted.is_none() && self.installed()
    }

    /// Première erreur lisible, s'il y en a une.
    pub fn error(&self) -> Option<String> {
        if let Some((_, d)) = &self.aborted {
            return Some(d.clone());
        }
        self.outcomes
            .iter()
            .find(|o| !o.ok)
            .map(|o| o.detail.clone())
    }
}

/// Exécute la séquence d'installation d'un service.
///
/// Une étape obligatoire en échec arrête la suite (l'étape suivante d'une
/// installation ratée n'a pas de sens) ; une étape facultative en échec est
/// seulement consignée (par exemple un démon ClamAV qui démarre lentement).
pub async fn run(
    t: &dyn Transport,
    service: Service,
    ssh_port: u16,
) -> Result<InstallReport, CoreError> {
    let mut outcomes: Vec<StepOutcome> = Vec::new();
    let mut aborted: Option<(StepKind, String)> = None;

    for step in plan(service, ssh_port) {
        let res = exec_lax(t, &step.spec).await;
        let (ok, detail) = match res {
            Ok(out) if out.success() => (true, String::new()),
            Ok(out) => (false, tail(&out)),
            Err(e) => (false, e.to_string()),
        };
        outcomes.push(StepOutcome {
            kind: step.kind,
            ok,
            detail: detail.clone(),
        });
        if !ok && step.required {
            aborted = Some((step.kind, detail));
            break;
        }
    }

    Ok(InstallReport {
        service,
        outcomes,
        aborted,
    })
}

fn tail(out: &ExecOutput) -> String {
    let mut s = out.stderr.trim().to_string();
    if s.is_empty() {
        s = out.stdout.trim().to_string();
    }
    s.lines()
        .rev()
        .take(3)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>()
        .join("\n")
}

// ─── Sonde de présence ──────────────────────────────────────────────────────

/// Outil dont on teste la présence sur la cible.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tool {
    Ufw,
    Fail2ban,
    Clamav,
}

impl Tool {
    pub fn service(self) -> Service {
        match self {
            Tool::Ufw => Service::Ufw,
            Tool::Fail2ban => Service::Fail2ban,
            Tool::Clamav => Service::Clamav,
        }
    }

    /// Commande de version, déjà autorisée par la liste blanche.
    pub fn spec(self) -> CommandSpec {
        match self {
            Tool::Ufw => CommandSpec::new(Program::Ufw, &["--version"]),
            Tool::Fail2ban => CommandSpec::new(Program::Fail2banClient, &["--version"]),
            Tool::Clamav => CommandSpec::new(Program::Clamscan, &["--version"]),
        }
    }
}

/// Présence d'un outil sur la cible.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum ToolStatus {
    /// Pas encore sondé.
    #[default]
    Unknown,
    /// Présent : première ligne de la sortie de version.
    Installed(String),
    /// Absent de la cible.
    Missing,
    /// Présent mais en erreur (droits, exécution impossible…).
    Unusable(String),
}

impl ToolStatus {
    pub fn is_missing(&self) -> bool {
        matches!(self, ToolStatus::Missing)
    }

    pub fn version(&self) -> Option<&str> {
        match self {
            ToolStatus::Installed(v) => Some(v.as_str()),
            _ => None,
        }
    }
}

/// Sonde un outil : `--version` suffit et ne modifie rien.
pub async fn probe(t: &dyn Transport, tool: Tool) -> ToolStatus {
    match exec_lax(t, &tool.spec()).await {
        Ok(out) => classify(&out),
        // Un binaire absent remonte différemment selon le canal : erreur
        // typée en direct (`LocalRoot`), message du helper privilégié, ou
        // code 127 en SSH. Le texte tranche dans tous les cas.
        Err(e) => {
            let text = e.to_string();
            if matches!(e, CoreError::ProgramNotFound { .. }) || missing_text(&text) {
                ToolStatus::Missing
            } else {
                ToolStatus::Unusable(text)
            }
        }
    }
}

/// Interprète la sortie d'une sonde `--version`.
///
/// Fonction pure : testée indépendamment du transport. Un binaire absent est
/// signalé différemment selon le canal — 127 en SSH, message du helper en
/// local — d'où la détection textuelle en plus du code de retour.
fn classify(out: &ExecOutput) -> ToolStatus {
    let text = format!("{}\n{}", out.stdout, out.stderr);
    if out.success() {
        let first = out.stdout.lines().next().unwrap_or_default().trim();
        if first.is_empty() {
            return ToolStatus::Unusable("sortie de version vide".into());
        }
        return ToolStatus::Installed(first.to_string());
    }
    if out.code == 127 || missing_text(&text) {
        ToolStatus::Missing
    } else {
        let msg = out.stderr.trim();
        ToolStatus::Unusable(if msg.is_empty() {
            format!("code {}", out.code)
        } else {
            msg.to_string()
        })
    }
}

fn missing_text(text: &str) -> bool {
    let t = text.to_lowercase();
    t.contains("introuvable")
        || t.contains("command not found")
        || t.contains("no such file")
        || t.contains("not found")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(stdout: &str) -> ExecOutput {
        ExecOutput {
            stdout: stdout.into(),
            stderr: String::new(),
            code: 0,
        }
    }

    #[test]
    fn ufw_ouvre_uniquement_le_port_ssh() {
        let steps = plan(Service::Ufw, 2222);
        let specs: Vec<String> = steps.iter().map(|s| s.spec.display()).collect();
        assert_eq!(
            specs,
            vec![
                "apt-get update",
                "apt-get install -y --no-install-recommends ufw",
                "ufw default deny incoming",
                "ufw default allow outgoing",
                "ufw allow 2222/tcp comment SSH (Bastion)",
                "ufw --force enable",
            ]
        );
        // L'activation est la dernière étape : elle ne peut être atteinte
        // qu'après l'ajout de la règle SSH.
        assert_eq!(steps.last().unwrap().kind, StepKind::UfwEnable);
        let rules: Vec<&Step> = steps
            .iter()
            .filter(|s| s.spec.program == Program::Ufw && s.kind != StepKind::UfwEnable)
            .collect();
        assert_eq!(rules.len(), 3, "aucune autre règle que SSH");
    }

    #[test]
    fn port_ssh_nul_replie_sur_22() {
        let steps = plan(Service::Ufw, 0);
        assert!(steps
            .iter()
            .any(|s| s.spec.display() == "ufw allow 22/tcp comment SSH (Bastion)"));
    }

    #[test]
    fn sequences_fail2ban_et_clamav() {
        let f2b: Vec<String> = plan(Service::Fail2ban, 22)
            .iter()
            .map(|s| s.spec.display())
            .collect();
        assert_eq!(
            f2b,
            vec![
                "apt-get update",
                "apt-get install -y --no-install-recommends fail2ban",
                "systemctl enable fail2ban",
                "systemctl start fail2ban",
            ]
        );
        let clam: Vec<String> = plan(Service::Clamav, 22)
            .iter()
            .map(|s| s.spec.display())
            .collect();
        assert_eq!(
            clam,
            vec![
                "apt-get update",
                "apt-get install -y --no-install-recommends clamav clamav-daemon clamav-freshclam",
                "apt-get install -y --no-install-recommends clamdscan",
                "systemctl enable clamav-freshclam",
                "systemctl start clamav-freshclam",
                "systemctl enable clamav-daemon",
                "systemctl start clamav-daemon",
            ]
        );
    }

    /// Régression : `clamdscan` (client du démon) n'est qu'un *Recommends* de
    /// `clamav-daemon` depuis Debian 11. Oublié, il faisait échouer l'analyse
    /// via le démon (« programme « clamdscan » introuvable ») alors que
    /// ClamAV était installé.
    #[test]
    fn clamav_installe_le_client_du_demon() {
        let steps = plan(Service::Clamav, 22);
        let installs: Vec<&str> = steps
            .iter()
            .filter(|s| s.spec.program == Program::AptGet)
            .map(|s| s.spec.args.last().map(String::as_str).unwrap_or_default())
            .collect();
        assert!(
            installs.contains(&"clamdscan"),
            "le client du démon doit être installé : {installs:?}"
        );
        // Le paquet reste facultatif : une distribution qui ne le fournit
        // pas (Debian 10) ne doit pas faire échouer l'installation.
        let client = steps
            .iter()
            .find(|s| s.spec.args.last().map(String::as_str) == Some("clamdscan"))
            .expect("étape clamdscan");
        assert!(!client.required, "l'étape clamdscan ne doit pas être bloquante");
        assert_eq!(client.kind, StepKind::InstallExtraPackages);
        assert_eq!(
            Service::Clamav.all_packages(),
            vec!["clamav", "clamav-daemon", "clamav-freshclam", "clamdscan"]
        );
    }

    #[test]
    fn chaque_etape_passe_la_liste_blanche() {
        for service in [Service::Ufw, Service::Fail2ban, Service::Clamav] {
            for port in [0u16, 22, 8022, 65535] {
                for step in plan(service, port) {
                    crate::exec::validate(&step.spec).unwrap_or_else(|e| {
                        panic!("étape refusée ({:?} {port}) : {e}", step.spec.display())
                    });
                }
            }
        }
    }

    /// Chaque jeu de paquets déclaré par un service est autorisé par la
    /// liste blanche du helper : les deux listes ne peuvent pas diverger.
    #[test]
    fn paquets_declares_tous_autorises() {
        for service in [Service::Ufw, Service::Fail2ban, Service::Clamav] {
            for pkgs in [service.packages(), service.extra_packages()] {
                if pkgs.is_empty() {
                    continue;
                }
                let mut args = vec![
                    "install".to_string(),
                    "-y".to_string(),
                    "--no-install-recommends".to_string(),
                ];
                args.extend(pkgs.iter().map(|p| p.to_string()));
                let spec = CommandSpec {
                    program: Program::AptGet,
                    args,
                };
                crate::exec::validate(&spec).unwrap_or_else(|e| {
                    panic!("jeu de paquets refusé ({}) : {e}", spec.display())
                });
            }
        }
    }

    #[test]
    fn sonde_absente_selon_le_canal() {
        // SSH : code 127.
        assert_eq!(
            classify(&ExecOutput {
                stdout: String::new(),
                stderr: "bash: ufw: command not found".into(),
                code: 127,
            }),
            ToolStatus::Missing
        );
        // Helper privilégié : message français, code -1.
        assert_eq!(
            classify(&ExecOutput {
                stdout: String::new(),
                stderr: "programme « fail2ban-client » introuvable".into(),
                code: -1,
            }),
            ToolStatus::Missing
        );
        // Présent.
        assert_eq!(classify(&ok("ufw 0.36.2\nCopyright 2008-2023")),
            ToolStatus::Installed("ufw 0.36.2".into()));
        // Présent mais inutilisable (droits).
        assert_eq!(
            classify(&ExecOutput {
                stdout: String::new(),
                stderr: "Permission denied".into(),
                code: 1,
            }),
            ToolStatus::Unusable("Permission denied".into())
        );
    }

    /// Le helper privilégié ne renvoie pas `ProgramNotFound` mais une erreur
    /// générique : la sonde doit tout de même conclure à l'absence.
    #[tokio::test]
    async fn sonde_du_helper_reconnait_l_absence() {
        use async_trait::async_trait;
        use crate::error::CoreError;
        use crate::exec::CommandSpec;
        use crate::transport::ExecOutput;

        struct AbsentHelper;
        #[async_trait]
        impl Transport for AbsentHelper {
            async fn exec(&self, _spec: &CommandSpec) -> Result<ExecOutput, CoreError> {
                Err(CoreError::Other(
                    "programme « ufw » introuvable".into(),
                ))
            }
            fn describe(&self) -> String {
                "helper".into()
            }
        }
        assert_eq!(probe(&AbsentHelper, Tool::Ufw).await, ToolStatus::Missing);

        struct Broken;
        #[async_trait]
        impl Transport for Broken {
            async fn exec(&self, _spec: &CommandSpec) -> Result<ExecOutput, CoreError> {
                Err(CoreError::Other("délai dépassé".into()))
            }
            fn describe(&self) -> String {
                "timeout".into()
            }
        }
        assert!(matches!(
            probe(&Broken, Tool::Ufw).await,
            ToolStatus::Unusable(_)
        ));
    }

    #[test]
    fn sonde_ignore_les_sorties_vides() {
        assert!(matches!(
            classify(&ok("   \n")),
            ToolStatus::Unusable(_)
        ));
    }

    /// Une étape complémentaire en échec (paquet absent d'une distribution
    /// ancienne) n'interrompt pas l'installation et n'est pas comptée comme
    /// installée : le bilan reste complet, le client reste à ajouter.
    #[test]
    fn echec_du_complement_n_interrompt_rien() {
        let report = |extra_ok: bool| InstallReport {
            service: Service::Clamav,
            outcomes: vec![
                StepOutcome {
                    kind: StepKind::InstallPackages,
                    ok: true,
                    detail: String::new(),
                },
                StepOutcome {
                    kind: StepKind::InstallExtraPackages,
                    ok: extra_ok,
                    detail: if extra_ok {
                        String::new()
                    } else {
                        "E: Impossible de trouver le paquet « clamdscan »".into()
                    },
                },
            ],
            aborted: None,
        };
        let ok = report(true);
        assert!(ok.complete() && ok.installed() && ok.extra_installed());
        let partiel = report(false);
        assert!(partiel.complete(), "l'installation reste valable");
        assert!(partiel.installed());
        assert!(!partiel.extra_installed(), "le client manque encore");
    }

    #[test]
    fn cles_de_service_stables() {
        for s in [Service::Ufw, Service::Fail2ban, Service::Clamav] {
            assert_eq!(Service::from_key(s.key()), Some(s));
            assert_eq!(s.tool().service(), s);
        }
        assert_eq!(Service::from_key("nginx"), None);
    }
}
