//! Spécification des commandes système et liste blanche.
//!
//! Toute commande exécutée par Bastion passe par une [`CommandSpec`], validée
//! deux fois : côté interface avant l'envoi, et côté helper root avant
//! l'exécution (défense en profondeur). Les programmes sont invoqués par
//! argv direct en local (jamais via un shell) ; en SSH, chaque argument est
//! échappé par [`quote_shell`].

use crate::error::CoreError;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Programmes autorisés. C'est la *seule* surface d'attaque offerte par le
/// helper root : rien d'autre ne peut être exécuté.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Program {
    Ufw,
    Fail2banClient,
    Systemctl,
    Journalctl,
    Clamscan,
    Clamdscan,
    /// `systemd-run` : **un seul usage**, plafonner une analyse ClamAV
    /// (`--scope -p CPUQuota=N% -- clamscan …`, voir [`validate_systemd_run`]).
    /// Rien d'autre ne peut être lancé par ce programme.
    SystemdRun,
    // ── Entretien (nettoyage de routine d'un système Debian) ──────────────
    /// Gestionnaire de paquets : seules quelques sous-commandes de
    /// nettoyage sont autorisées (voir [`validate_apt_get`]).
    AptGet,
    /// Nettoyage des fichiers temporaires selon `/etc/tmpfiles.d`.
    SystemdTmpfiles,
    /// Interrogation des paquets installés (noyaux).
    DpkgQuery,
    /// Mesure d'occupation (`du -sk`) sur une liste close de chemins.
    Du,
    /// Espace disque (`df -B1`) de la racine.
    Df,
    /// Version du noyau en cours (`uname -r`).
    Uname,
    Snap,
    Flatpak,
    Docker,
    /// Programme *symbolique* : aucune exécution, seulement le dépôt du
    /// fichier de politique Fail2Ban figé (voir [`crate::jail`]). Le seul
    /// argument accepté est l'absence d'argument.
    JailPolicy,
}

impl Program {
    pub fn name(&self) -> &'static str {
        match self {
            Program::Ufw => "ufw",
            Program::Fail2banClient => "fail2ban-client",
            Program::Systemctl => "systemctl",
            Program::Journalctl => "journalctl",
            Program::Clamscan => "clamscan",
            Program::Clamdscan => "clamdscan",
            Program::SystemdRun => "systemd-run",
            Program::AptGet => "apt-get",
            Program::SystemdTmpfiles => "systemd-tmpfiles",
            Program::DpkgQuery => "dpkg-query",
            Program::Du => "du",
            Program::Df => "df",
            Program::Uname => "uname",
            Program::Snap => "snap",
            Program::Flatpak => "flatpak",
            Program::Docker => "docker",
            Program::JailPolicy => "bastion-jail-policy",
        }
    }

    pub fn from_name(s: &str) -> Option<Program> {
        match s {
            "ufw" => Some(Program::Ufw),
            "fail2ban-client" => Some(Program::Fail2banClient),
            "systemctl" => Some(Program::Systemctl),
            "journalctl" => Some(Program::Journalctl),
            "clamscan" => Some(Program::Clamscan),
            "clamdscan" => Some(Program::Clamdscan),
            "systemd-run" => Some(Program::SystemdRun),
            "apt-get" => Some(Program::AptGet),
            "systemd-tmpfiles" => Some(Program::SystemdTmpfiles),
            "dpkg-query" => Some(Program::DpkgQuery),
            "du" => Some(Program::Du),
            "df" => Some(Program::Df),
            "uname" => Some(Program::Uname),
            "snap" => Some(Program::Snap),
            "flatpak" => Some(Program::Flatpak),
            "docker" => Some(Program::Docker),
            "bastion-jail-policy" => Some(Program::JailPolicy),
            _ => None,
        }
    }
}

impl fmt::Display for Program {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Une commande à exécuter sur la cible.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandSpec {
    pub program: Program,
    pub args: Vec<String>,
}

impl CommandSpec {
    pub fn new(program: Program, args: &[&str]) -> CommandSpec {
        CommandSpec {
            program,
            args: args.iter().map(|s| s.to_string()).collect(),
        }
    }

    /// Représentation lisible (journal, aperçu dans l'interface).
    pub fn display(&self) -> String {
        let mut s = String::from(self.program.name());
        for a in &self.args {
            s.push(' ');
            s.push_str(a);
        }
        s
    }

    /// Commande shell exacte envoyée en SSH (arguments échappés).
    pub fn to_shell(&self) -> String {
        let mut s = String::from(self.program.name());
        for a in &self.args {
            s.push(' ');
            s.push_str(&quote_shell(a));
        }
        s
    }

    /// Même commande, exécutée dans un scope systemd plafonné à `percent` %
    /// d'un processeur. Seule cette forme est acceptée par
    /// [`validate_systemd_run`] : le plafond est appliqué par le noyau
    /// (cgroup v2), pas par une politesse de l'outil.
    pub fn under_cpu_cap(self, percent: u8) -> CommandSpec {
        let quota = format!("CPUQuota={}%", percent.clamp(1, CPU_CAP_MAX));
        let mut args: Vec<String> = vec![
            "--scope".into(),
            "--quiet".into(),
            "-p".into(),
            quota,
            "--".into(),
            self.program.name().into(),
        ];
        args.extend(self.args);
        CommandSpec {
            program: Program::SystemdRun,
            args,
        }
    }
}

/// Échappement POSIX : tout est entre apostrophes, les apostrophes internes
/// sont refermées-échappées-rouvertes. Aucun contenu ne peut sortir du
/// délimiteur, l'injection shell est impossible.
pub fn quote_shell(arg: &str) -> String {
    if !arg.is_empty()
        && arg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./:=@+%".contains(c))
    {
        arg.to_string()
    } else {
        format!("'{}'", arg.replace('\'', "'\\''"))
    }
}

/// Garde-fous génériques : pas d'argument vide, interdiction des caractères
/// de contrôle, taille raisonnable.
///
/// Note sécurité : l'exécution locale se fait par argv direct (jamais de
/// shell) et le transport SSH échappe chaque argument via [`quote_shell`]
/// (testée unitairement) — les métacaractères ne sont donc pas dangereux
/// en soi ; les rejeter casserait des commentaires légitimes (« SMTP ; prod »).
fn generic_ok(args: &[String]) -> Result<(), String> {
    if args.len() > 48 {
        return Err("trop d'arguments".into());
    }
    for a in args {
        if a.is_empty() {
            return Err("argument vide".into());
        }
        if a.len() > 512 {
            return Err("argument trop long".into());
        }
        if a.chars().any(|c| c.is_control()) {
            return Err("caractère de contrôle interdit".into());
        }
    }
    Ok(())
}

/// Validation complète d'une spec par la liste blanche.
/// Retourne une description lisible de la raison du refus.
pub fn validate(spec: &CommandSpec) -> Result<(), String> {
    generic_ok(&spec.args)?;

    match spec.program {
        Program::Ufw => validate_ufw(&spec.args),
        Program::Fail2banClient => validate_f2b(&spec.args),
        Program::Systemctl => validate_systemctl(&spec.args),
        Program::Journalctl => validate_journalctl(&spec.args),
        Program::Clamscan => validate_clamscan(&spec.args),
        Program::Clamdscan => validate_clamdscan(&spec.args),
        Program::SystemdRun => validate_systemd_run(&spec.args),
        Program::AptGet => validate_apt_get(&spec.args),
        Program::SystemdTmpfiles => validate_systemd_tmpfiles(&spec.args),
        Program::DpkgQuery => validate_dpkg_query(&spec.args),
        Program::Du => validate_du(&spec.args),
        Program::Df => validate_df(&spec.args),
        Program::Uname => validate_uname(&spec.args),
        Program::Snap => validate_snap(&spec.args),
        Program::Flatpak => validate_flatpak(&spec.args),
        Program::Docker => validate_docker(&spec.args),
        Program::JailPolicy => validate_jail_policy(&spec.args),
    }
}

// ─── Entretien : sous-ensembles fermés ──────────────────────────────────────
//
// Principe : chaque programme d'entretien n'accepte qu'une liste *explicite*
// de formes d'arguments. Aucun chemin, nom de paquet ou option ne vient de
// l'interface sans être validé ici — le helper root réapplique ce contrôle
// avant exécution.

/// Chemins dont `du -sk` peut mesurer l'occupation : liste close, connue à
/// la compilation. Aucun chemin fourni par l'utilisateur n'entre ici.
pub const DU_PATHS: &[&str] = &[
    "/var/cache/apt/archives",
    "/var/cache",
    "/tmp",
    "/var/tmp",
    "/var/log",
];

/// Paquet noyau supprimable : `linux-image-<version>` ou
/// `linux-headers-<version>`, la version commençant par un chiffre. Refuse
/// les métapaquets (`linux-image-amd64`), les motifs (`*`) et toute option.
fn is_kernel_package(p: &str) -> bool {
    let Some(rest) = p
        .strip_prefix("linux-image-")
        .or_else(|| p.strip_prefix("linux-headers-"))
    else {
        return false;
    };
    if rest.is_empty() || rest.len() > 64 {
        return false;
    }
    let starts_with_digit = rest.starts_with(|c: char| c.is_ascii_digit());
    starts_with_digit
        && rest
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".+~:-".contains(c))
}

/// Jeux de paquets que Bastion sait installer, dans cet ordre exact.
/// Liste close : aucun nom de paquet ne vient de l'interface, et rien
/// d'autre ne peut être installé par le helper.
///
/// `clamdscan` est le client du démon ClamAV : paquet distinct depuis
/// Debian 11, seulement *recommandé* par `clamav-daemon` (donc absent
/// d'une installation en `--no-install-recommends`, voir
/// [`crate::install::Service::extra_packages`]).
pub const INSTALL_SETS: &[&[&str]] = &[
    &["ufw"],
    &["fail2ban"],
    &["clamav", "clamav-daemon", "clamav-freshclam"],
    &["clamdscan"],
];

fn is_install_set(pkgs: &[&str]) -> bool {
    INSTALL_SETS.contains(&pkgs)
}

/// `apt-get` : cache, orphelins, simulation, purge de noyaux identifiés,
/// rafraîchissement des listes et installation des seuls services gérés par
/// Bastion ([`INSTALL_SETS`]). Rien d'autre (pas de `-o`, pas de `upgrade`,
/// pas de nom de paquet libre).
fn validate_apt_get(args: &[String]) -> Result<(), String> {
    let a: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    match a.as_slice() {
        ["--version"] | ["autoclean"] | ["clean"] | ["update"] => Ok(()),
        ["install", "-y", "--no-install-recommends", pkgs @ ..] => {
            if is_install_set(pkgs) {
                Ok(())
            } else {
                Err(format!(
                    "paquets non autorisés à l'installation : « {} »",
                    pkgs.join(" ")
                ))
            }
        }
        ["autoremove", "-y"] | ["autoremove", "--purge", "-y"] => Ok(()),
        ["-s", "autoremove"] | ["-s", "autoremove", "--purge"] => Ok(()),
        ["purge", "-y", pkgs @ ..] => {
            if pkgs.is_empty() || pkgs.len() > 8 {
                return Err("apt-get purge : 1 à 8 paquets attendus".into());
            }
            for p in pkgs {
                if !is_kernel_package(p) {
                    return Err(format!("paquet noyau non autorisé : « {p} »"));
                }
            }
            // Une purge sans image (headers seuls) laisserait un système
            // incohérent : on exige au moins un paquet `linux-image-`.
            if !pkgs.iter().any(|p| p.starts_with("linux-image-")) {
                return Err("apt-get purge : au moins un linux-image- attendu".into());
            }
            Ok(())
        }
        _ => Err(format!(
            "commande apt-get non autorisée : « {} »",
            args.join(" ")
        )),
    }
}

fn validate_systemd_tmpfiles(args: &[String]) -> Result<(), String> {
    let a: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    match a.as_slice() {
        ["--clean"] | ["--version"] => Ok(()),
        _ => Err("forme « systemd-tmpfiles --clean » attendue".into()),
    }
}

/// Format `dpkg-query` figé : paquet, version, état d'installation.
/// Chaîne brute : la séquence `\n` est interprétée par `dpkg-query`, pas par
/// le shell ni par Rust.
pub const DPKG_FORMAT: &str = r"-f=${Package} ${Version} ${Status}\n";

/// Motif et format figés : `dpkg-query -W -f=… linux-image-*`.
fn validate_dpkg_query(args: &[String]) -> Result<(), String> {
    let a: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    match a.as_slice() {
        ["-W", DPKG_FORMAT, "linux-image-*"] | ["-W", DPKG_FORMAT, "linux-headers-*"] => Ok(()),
        _ => Err("forme « dpkg-query -W -f=… linux-(image|headers)-* » attendue".into()),
    }
}

fn validate_du(args: &[String]) -> Result<(), String> {
    let a: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    match a.as_slice() {
        ["-sk", path] if DU_PATHS.contains(path) => Ok(()),
        ["-sk", path] => Err(format!("chemin de mesure non autorisé : « {path} »")),
        _ => Err("forme « du -sk <chemin autorisé> » attendue".into()),
    }
}

fn validate_df(args: &[String]) -> Result<(), String> {
    let a: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    match a.as_slice() {
        ["-B1", "/"] | ["--version"] => Ok(()),
        _ => Err("forme « df -B1 / » attendue".into()),
    }
}

fn validate_uname(args: &[String]) -> Result<(), String> {
    let a: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    match a.as_slice() {
        ["-r"] => Ok(()),
        _ => Err("forme « uname -r » attendue".into()),
    }
}

fn validate_snap(args: &[String]) -> Result<(), String> {
    let a: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    match a.as_slice() {
        ["list", "--all"] | ["version"] | ["--version"] => Ok(()),
        ["remove", name, "--revision", rev] => {
            let name_ok = !name.is_empty()
                && name.len() <= 64
                && name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
            let rev_ok = !rev.is_empty()
                && rev.len() <= 12
                && rev.chars().all(|c| c.is_ascii_digit());
            if name_ok && rev_ok {
                Ok(())
            } else {
                Err("forme « snap remove <nom> --revision <N> » attendue".into())
            }
        }
        _ => Err(format!(
            "commande snap non autorisée : « {} »",
            args.join(" ")
        )),
    }
}

fn validate_flatpak(args: &[String]) -> Result<(), String> {
    let a: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    match a.as_slice() {
        ["uninstall", "--unused", "-y"] | ["--version"] => Ok(()),
        _ => Err("forme « flatpak uninstall --unused -y » attendue".into()),
    }
}

/// Programme symbolique : **aucun** argument. Le contenu et le chemin sont
/// des constantes du cœur ; rien ne peut être choisi par l'appelant.
fn validate_jail_policy(args: &[String]) -> Result<(), String> {
    if args.is_empty() {
        Ok(())
    } else {
        Err("la politique Fail2Ban ne prend aucun argument".into())
    }
}

fn validate_docker(args: &[String]) -> Result<(), String> {
    let a: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    match a.as_slice() {
        ["system", "df"] | ["system", "prune", "-f"] | ["--version"] => Ok(()),
        _ => Err(format!(
            "commande docker non autorisée : « {} »",
            args.join(" ")
        )),
    }
}

/// Unités systemd autorisées (pare-feu, anti-intrusion, antivirus).
const ALLOWED_UNITS: &[&str] = &[
    "fail2ban",
    "ufw",
    "clamav-daemon",
    "clamav-freshclam",
    "clamav-clamonacc",
];

/// Chemins refusés pour une analyse ClamAV (pseudo-systèmes, exécution,
/// temporaires volatils) : scanned en root, on évite les zones à risque.
fn clam_path_ok(p: &str) -> bool {
    if !p.starts_with('/') || p.len() > 512 {
        return false;
    }
    !p.starts_with("/proc")
        && !p.starts_with("/sys")
        && !p.starts_with("/dev")
        && !p.starts_with("/run")
}

/// `clamscan` : soit `--version`, soit analyse de 1 à 4 chemins absolus
/// sûrs avec les seuls indicateurs de lecture autorisés.
///
/// `--verbose` est admis : il fait afficher `Scanning <fichier>` puis
/// `<fichier>: OK` pour chaque fichier, matière première de l'affichage en
/// direct. Il n'écrit rien et ne change pas le verdict.
fn validate_clamscan(args: &[String]) -> Result<(), String> {
    if args.len() == 1 && args[0] == "--version" {
        return Ok(());
    }
    let mut paths = 0;
    for a in args {
        match a.as_str() {
            "-r" | "-i" | "--infected" | "--no-summary" | "--suppress-ok-results"
            | "--cross-fs" | "--verbose" => {}
            other => {
                if !clam_path_ok(other) {
                    return Err(format!("chemin d'analyse non autorisé : « {other} »"));
                }
                paths += 1;
            }
        }
    }
    if paths == 0 || paths > 4 {
        return Err("clamscan attend 1 à 4 chemins absolus".into());
    }
    Ok(())
}

/// `clamdscan` : idem, via le démon (indicateurs dédiés).
fn validate_clamdscan(args: &[String]) -> Result<(), String> {
    if args.len() == 1 && args[0] == "--version" {
        return Ok(());
    }
    let mut paths = 0;
    for a in args {
        match a.as_str() {
            "--no-summary" | "--multiscan" | "--fdpass" => {}
            other => {
                if !clam_path_ok(other) {
                    return Err(format!("chemin d'analyse non autorisé : « {other} »"));
                }
                paths += 1;
            }
        }
    }
    if paths == 0 || paths > 4 {
        return Err("clamdscan attend 1 à 4 chemins absolus".into());
    }
    Ok(())
}

/// Part maximale de processeur qu'un plafond peut demander (en pour cent).
pub const CPU_CAP_MAX: u8 = 100;

/// `systemd-run` : **une seule forme**, le plafond d'une analyse autonome.
///
/// ```text
/// systemd-run --scope --quiet -p CPUQuota=<1..100>% -- clamscan <args>
/// ```
///
/// Tout le reste est refusé : pas d'unité nommée, pas de variable
/// d'environnement, pas d'autre propriété, pas d'autre programme — la seule
/// commande encapsulable est `clamscan`, elle-même validée. Un scope
/// transitoire ne survit pas à la commande : rien n'est laissé derrière.
fn validate_systemd_run(args: &[String]) -> Result<(), String> {
    const PREFIX: &str = "--scope";
    const QUIET: &str = "--quiet";
    const PROP: &str = "-p";
    const SEP: &str = "--";
    match args.first().map(String::as_str) {
        Some(PREFIX) => {}
        _ => return Err("systemd-run : « --scope » attendu".into()),
    }
    if args.get(1).map(String::as_str) != Some(QUIET) {
        return Err("systemd-run : « --quiet » attendu".into());
    }
    if args.get(2).map(String::as_str) != Some(PROP) {
        return Err("systemd-run : « -p » attendu".into());
    }
    let prop = args
        .get(3)
        .ok_or("systemd-run : propriété manquante")?;
    let quota = prop
        .strip_prefix("CPUQuota=")
        .and_then(|v| v.strip_suffix('%'))
        .ok_or("systemd-run : seule la propriété « CPUQuota=<n>% » est autorisée")?;
    let percent: u8 = quota
        .parse()
        .map_err(|_| format!("systemd-run : plafond illisible « {quota} »"))?;
    if percent == 0 || percent > CPU_CAP_MAX {
        return Err(format!(
            "systemd-run : plafond hors bornes (1 à {CPU_CAP_MAX} %)"
        ));
    }
    if args.get(4).map(String::as_str) != Some(SEP) {
        return Err("systemd-run : séparateur « -- » attendu".into());
    }
    // Commande encapsulée : `clamscan` uniquement, avec ses propres règles.
    match args.get(5).map(String::as_str) {
        Some("clamscan") => {}
        Some(other) => {
            return Err(format!(
                "systemd-run : seul « clamscan » peut être plafonné, pas « {other} »"
            ))
        }
        None => return Err("systemd-run : commande manquante après « -- »".into()),
    }
    validate_clamscan(&args[6..])
}

fn validate_ufw(args: &[String]) -> Result<(), String> {
    let first = args.first().map(|s| s.as_str()).unwrap_or_default();
    match first {
        "--version" | "version" => Ok(()),
        "status" => {
            if args.len() == 1 {
                Ok(())
            } else if args.len() == 2
                && matches!(args[1].as_str(), "verbose" | "numbered")
            {
                Ok(())
            } else {
                Err("forme « status [verbose|numbered] » attendue".into())
            }
        }
        "enable" | "disable" | "reload" | "reset" if args.len() == 1 => Ok(()),
        "default" if args.len() == 3 => {
            let policy = args[1].as_str();
            let dir = args[2].as_str();
            let policy_ok = matches!(policy, "allow" | "deny" | "reject");
            let dir_ok = matches!(dir, "incoming" | "outgoing" | "routed");
            if policy_ok && dir_ok {
                Ok(())
            } else {
                Err("forme « default <allow|deny|reject> <incoming|outgoing|routed> » attendue".into())
            }
        }
        "logging" if args.len() == 2 => {
            let lvl = args[1].as_str();
            matches!(lvl, "on" | "off" | "low" | "medium" | "high" | "full")
                .then_some(())
                .ok_or_else(|| "niveau de journalisation inconnu".to_string())
        }
        "logging" => Err("forme « logging <niveau> » attendue".into()),
        "app" => match args.get(1).map(|s| s.as_str()) {
            Some("list") | Some("--list-available") if args.len() == 2 => Ok(()),
            _ => Err("sous-commande ufw app non autorisée".into()),
        },
        "show" if args.len() == 2 => match args[1].as_str() {
            "listening" | "report" | "raw" => Ok(()),
            _ => Err("sous-commande ufw show non autorisée".into()),
        },
        "show" => Err("forme « show <listening|report|raw> » attendue".into()),
        "--force" => {
            // --force delete NUM : suppression sans prompt.
            // --force enable   : activation sans confirmation interactive.
            let delete = args.len() == 3 && args[1] == "delete" && args[2].parse::<u32>().is_ok();
            let enable = args.len() == 2 && args[1] == "enable";
            if delete || enable {
                Ok(())
            } else {
                Err("forme « ufw --force delete N » ou « ufw --force enable » attendue".into())
            }
        }
        "insert" => {
            // insert N allow|deny|reject|limit [in|out] [from A] [to A] [port P] [proto T] [comment C]
            let n = args
                .get(1)
                .and_then(|s| s.parse::<u32>().ok())
                .ok_or_else(|| "numéro d'insertion invalide".to_string())?;
            if n == 0 {
                return Err("numéro d'insertion invalide".into());
            }
            validate_rule_args(&args[2..])
        }
        "allow" | "deny" | "reject" | "limit" => validate_rule_args(args),
        _ => Err(format!("commande ufw non autorisée : « {first} »")),
    }
}

/// Valide la partie « règle » : action [in|out] puis soit un positionnel
/// (port/service/profil, éventuellement suivi de « comment X »), soit des
/// clauses from/to/port/proto/comment.
/// Formes vérifiées empiriquement contre ufw 0.36 :
///  allow 22/tcp · allow out 8080 · allow in from A to B port P proto T
///  allow from A to any port P proto tcp comment 'x' · insert N allow …
fn validate_rule_args(args: &[String]) -> Result<(), String> {
    let mut i = 0;
    let action = args.first().map(|s| s.as_str()).unwrap_or_default();
    if !matches!(action, "allow" | "deny" | "reject" | "limit") {
        return Err(format!("action inconnue « {action} »"));
    }
    i += 1;
    // direction optionnelle (« in » / « out »)
    if let Some(dir) = args.get(i) {
        if matches!(dir.as_str(), "in" | "out") {
            i += 1;
        }
    }

    // Forme 1 : positionnel (port / service / profil d'application).
    if let Some(first) = args.get(i) {
        if !matches!(first.as_str(), "from" | "to" | "port" | "proto" | "comment") {
            i += 1;
            // Commentaire optionnel en clôture.
            if args.get(i).map(|s| s.as_str()) == Some("comment") {
                if args.len() != i + 2 {
                    return Err("« comment » attend exactement une valeur".into());
                }
                i += 2;
            }
            if i != args.len() {
                return Err("arguments superflus après la règle".into());
            }
            return Ok(());
        }
    }

    // Forme 2 : clauses nommées.
    while i < args.len() {
        match args[i].as_str() {
            "from" | "to" | "port" | "proto" | "comment" => {
                i += 1;
                if i >= args.len() {
                    return Err(format!("valeur manquante pour « {} »", args[i - 1]));
                }
                i += 1;
            }
            other => {
                return Err(format!("mot-clé inattendu « {other} » dans la règle"));
            }
        }
    }
    Ok(())
}

fn validate_f2b(args: &[String]) -> Result<(), String> {
    let first = args.first().map(|s| s.as_str()).unwrap_or_default();
    let is_jail = |s: &str| {
        !s.is_empty()
            && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
            && s.len() <= 64
    };
    let is_ip = |s: &str| {
        !s.is_empty()
            && s.chars().all(|c| c.is_ascii_alphanumeric() || ".:/".contains(c))
            && s.len() <= 64
    };
    match first {
        "--version" | "ping" => Ok(()),
        "status" => {
            // status | status <jail>
            if args.len() == 1 {
                Ok(())
            } else if args.len() == 2 && is_jail(&args[1]) {
                Ok(())
            } else {
                Err("forme « status [jail] » attendue".into())
            }
        }
        "set" => {
            // set <jail> banip|unbanip <ip>
            if args.len() == 4
                && is_jail(&args[1])
                && matches!(args[2].as_str(), "banip" | "unbanip")
                && is_ip(&args[3])
            {
                Ok(())
            } else {
                Err("forme « set <jail> banip|unbanip <ip> » attendue".into())
            }
        }
        "get" => {
            // get <jail> bannedips|bantime|findtime|maxretry
            if args.len() == 3
                && is_jail(&args[1])
                && matches!(
                    args[2].as_str(),
                    "bannedips" | "bantime" | "findtime" | "maxretry"
                )
            {
                Ok(())
            } else {
                Err("paramètre get non autorisé".into())
            }
        }
        "reload" => {
            if args.len() == 1 || (args.len() == 2 && is_jail(&args[1])) {
                Ok(())
            } else {
                Err("forme « reload [jail] » attendue".into())
            }
        }
        // `restart` ne prend rien, `banned` liste tout ou un bassin, `unban`
        // prend une seule adresse : aucune forme libre ne subsiste.
        "restart" if args.len() == 1 => Ok(()),
        "banned" if args.len() == 1 || (args.len() == 2 && is_jail(&args[1])) => Ok(()),
        "unban" if args.len() == 2 && is_ip(&args[1]) => Ok(()),
        "restart" | "banned" | "unban" => Err(format!(
            "forme « {first} [jail|ip] » attendue"
        )),
        _ => Err(format!("commande fail2ban-client non autorisée : « {first} »")),
    }
}

fn validate_systemctl(args: &[String]) -> Result<(), String> {
    if args.len() < 2 || args.len() > 3 {
        return Err("systemctl attend 2 à 3 arguments".into());
    }
    // Avec trois arguments, le jeton du milieu doit être « --now » : sinon
    // `systemctl stop autre-unité fail2ban` arrêterait aussi une unité hors
    // liste blanche (systemctl accepte plusieurs unités à la suite).
    if args.len() == 3 && args[1] != "--now" {
        return Err(format!("option systemctl non autorisée : « {} »", args[1]));
    }
    let action = args[0].as_str();
    let unit = args.last().unwrap();
    let unit = unit.strip_suffix(".service").unwrap_or(unit);
    if !ALLOWED_UNITS.contains(&unit) {
        return Err(format!("unité systemd non autorisée : « {unit} »"));
    }
    match action {
        "start" | "stop" | "restart" | "reload" | "reload-or-restart" | "enable" | "is-active"
        | "is-enabled" | "status" => Ok(()),
        _ => Err(format!("action systemctl non autorisée : « {action} »")),
    }
}

fn validate_journalctl(args: &[String]) -> Result<(), String> {
    // Entretien : mesure et purge des journaux (formes closes).
    if args.len() == 1 {
        if args[0] == "--disk-usage" {
            return Ok(());
        }
        if let Some(v) = args[0].strip_prefix("--vacuum-time=") {
            return match v {
                "7d" | "14d" | "30d" | "90d" => Ok(()),
                _ => Err(format!("durée de rétention non autorisée : « {v} »")),
            };
        }
    }
    let mut i = 0;
    let mut has_unit_or_kernel = false;
    while i < args.len() {
        match args[i].as_str() {
            "--no-pager" | "-r" | "-k" | "-b" | "--utc" => {
                if args[i] == "-k" || args[i] == "-b" {
                    has_unit_or_kernel = true;
                }
                i += 1;
            }
            "-u" => {
                let unit = args.get(i + 1).ok_or("valeur manquante pour -u")?;
                let unit = unit.strip_suffix(".service").unwrap_or(unit);
                if !ALLOWED_UNITS.contains(&unit) {
                    return Err(format!("unité journalctl non autorisée : « {unit} »"));
                }
                has_unit_or_kernel = true;
                i += 2;
            }
            "-n" => {
                args.get(i + 1)
                    .and_then(|s| s.parse::<u32>().ok())
                    .filter(|n| *n <= 1000)
                    .ok_or("« -n » attend un nombre ≤ 1000")?;
                i += 2;
            }
            "--grep" => {
                args.get(i + 1).ok_or("valeur manquante pour --grep")?;
                i += 2;
            }
            other => return Err(format!("option journalctl non autorisée : « {other} »")),
        }
    }
    if !has_unit_or_kernel {
        return Err("journalctl exige -u <unité> ou -k".into());
    }
    Ok(())
}

/// Résout le chemin d'un programme sur la cible locale (PATH + sbin).
pub fn resolve_local(program: Program) -> Option<std::path::PathBuf> {
    let name = program.name();
    let mut candidates: Vec<std::path::PathBuf> = [
        "/usr/sbin", "/sbin", "/usr/local/sbin", "/usr/bin", "/bin", "/usr/local/bin",
    ]
    .iter()
    .map(|d| std::path::PathBuf::from(d).join(name))
    .collect();
    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            candidates.push(dir.join(name));
        }
    }
    candidates
        .into_iter()
        .find(|p| p.is_file())
        .or_else(|| {
            // Dernier recours : laisser le PATH du processus faire le travail.
            if which_in_path(name).is_some() {
                Some(std::path::PathBuf::from(name))
            } else {
                None
            }
        })
}

fn which_in_path(name: &str) -> Option<std::path::PathBuf> {
    let path = std::env::var("PATH").ok()?;
    std::env::split_paths(&path)
        .map(|d| d.join(name))
        .find(|p| p.is_file())
}

/// Convertit une spec en erreur `NotWhitelisted` si elle est refusée.
pub fn ensure_whitelisted(spec: &CommandSpec) -> Result<(), CoreError> {
    validate(spec).map_err(CoreError::NotWhitelisted)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(program: Program, args: &[&str]) -> CommandSpec {
        CommandSpec::new(program, args)
    }

    #[test]
    fn shell_quoting_bloque_injection() {
        assert_eq!(quote_shell("22/tcp"), "22/tcp");
        assert_eq!(quote_shell("a b"), "'a b'");
        assert_eq!(quote_shell("x'; rm -rf /"), "'x'\\''; rm -rf /'");
        assert_eq!(quote_shell("commentaire à l'arrache"), "'commentaire à l'\\''arrache'");
        // L'apostrophe interne ne peut pas fermer le délimiteur
        assert!(quote_shell("'; id").starts_with('\''));
    }

    #[test]
    fn whitelist_ufw() {
        assert!(validate(&spec(Program::Ufw, &["status", "verbose"])).is_ok());
        assert!(validate(&spec(Program::Ufw, &["allow", "22/tcp"])).is_ok());
        assert!(validate(&spec(Program::Ufw, &["allow", "in", "8080"])).is_ok());
        assert!(
            validate(&spec(Program::Ufw, &["allow", "from", "10.0.0.0/8", "to", "any", "port", "8080", "proto", "tcp", "comment", "web"])).is_ok()
        );
        assert!(validate(&spec(Program::Ufw, &["insert", "1", "allow", "22"])).is_ok());
        assert!(validate(&spec(Program::Ufw, &["--force", "delete", "3"])).is_ok());
        assert!(validate(&spec(Program::Ufw, &["app", "list"])).is_ok());
        assert!(validate(&spec(Program::Ufw, &["show", "report"])).is_ok());
        assert!(validate(&spec(Program::Ufw, &["logging", "medium"])).is_ok());
        // Refus
        assert!(validate(&spec(Program::Ufw, &["allow", "22", ";", "id"])).is_err());
        assert!(validate(&spec(Program::Ufw, &["--force", "delete", "abc"])).is_err());
        assert!(validate(&spec(Program::Ufw, &["version"])).is_ok());
        assert!(validate(&spec(Program::Ufw, &["reset"])).is_ok());
        assert!(validate(&spec(Program::Ufw, &["default", "deny", "incoming"])).is_ok());
        assert!(validate(&spec(Program::Ufw, &["default", "deny", "hostile"])).is_err());
        assert!(validate(&spec(Program::Ufw, &["logging", "low"])).is_ok());
        assert!(validate(&spec(Program::Ufw, &["show", "raw"])).is_ok());
        // Arguments en trop : refusés, la forme est fermée.
        assert!(validate(&spec(Program::Ufw, &["logging", "low", "x"])).is_err());
        assert!(validate(&spec(Program::Ufw, &["logging"])).is_err());
        assert!(validate(&spec(Program::Ufw, &["show", "raw", "x"])).is_err());
    }

    #[test]
    fn whitelist_f2b() {
        assert!(validate(&spec(Program::Fail2banClient, &["status"])).is_ok());
        assert!(validate(&spec(Program::Fail2banClient, &["status", "sshd"])).is_ok());
        assert!(
            validate(&spec(Program::Fail2banClient, &["set", "sshd", "unbanip", "1.2.3.4"])).is_ok()
        );
        assert!(
            validate(&spec(Program::Fail2banClient, &["get", "sshd", "bantime"])).is_ok()
        );
        assert!(
            validate(&spec(Program::Fail2banClient, &["set", "sshd", "unbanip", "x; id"])).is_err()
        );
        assert!(validate(&spec(Program::Fail2banClient, &["reload", "sshd"])).is_ok());
        assert!(validate(&spec(Program::Fail2banClient, &["banned"])).is_ok());
        assert!(validate(&spec(Program::Fail2banClient, &["banned", "sshd"])).is_ok());
        assert!(validate(&spec(Program::Fail2banClient, &["restart"])).is_ok());
        assert!(validate(&spec(Program::Fail2banClient, &["unban", "1.2.3.4"])).is_ok());
        // Formes libres refusées : plus aucun argument n'échappe à la liste.
        assert!(validate(&spec(Program::Fail2banClient, &["restart", "x"])).is_err());
        assert!(validate(&spec(Program::Fail2banClient, &["banned", "a b"])).is_err());
        assert!(validate(&spec(Program::Fail2banClient, &["unban"])).is_err());
        assert!(validate(&spec(Program::Fail2banClient, &["unban", "1.2.3.4", "x"])).is_err());
    }

    #[test]
    fn whitelist_systemctl_journalctl() {
        assert!(validate(&spec(Program::Systemctl, &["restart", "fail2ban"])).is_ok());
        assert!(validate(&spec(Program::Systemctl, &["is-active", "fail2ban.service"])).is_ok());
        assert!(validate(&spec(Program::Systemctl, &["start", "nginx"])).is_err());
        // Trois arguments : seul « --now » est admis au milieu, sinon
        // `systemctl stop nginx fail2ban` agirait sur une unité hors liste.
        assert!(validate(&spec(Program::Systemctl, &["restart", "--now", "fail2ban"])).is_ok());
        assert!(validate(&spec(Program::Systemctl, &["stop", "nginx", "fail2ban"])).is_err());
        assert!(validate(&spec(Program::Systemctl, &["stop", "--force", "fail2ban"])).is_err());
        assert!(
            validate(&spec(Program::Journalctl, &["-u", "fail2ban", "-n", "200", "--no-pager"])).is_ok()
        );
        assert!(
            validate(&spec(Program::Journalctl, &["-k", "--grep", "UFW", "-n", "200", "--no-pager"])).is_ok()
        );
        assert!(validate(&spec(Program::Journalctl, &["-n", "200"])).is_err());
        assert!(validate(&spec(Program::Journalctl, &["-u", "sshd", "-n", "5"])).is_err());
    }

    #[test]
    fn display_et_shell() {
        let s = spec(Program::Ufw, &["allow", "8080/tcp"]);
        assert_eq!(s.display(), "ufw allow 8080/tcp");
        assert_eq!(s.to_shell(), "ufw allow 8080/tcp");
        let s = spec(Program::Ufw, &["allow", "Apache Full"]);
        assert_eq!(s.to_shell(), "ufw allow 'Apache Full'");
    }

    // ── Entretien ────────────────────────────────────────────────────────
    #[test]
    fn whitelist_apt_get() {
        for args in [
            vec!["clean"],
            vec!["autoclean"],
            vec!["autoremove", "-y"],
            vec!["autoremove", "--purge", "-y"],
            vec!["-s", "autoremove"],
            vec!["-s", "autoremove", "--purge"],
        ] {
            assert!(
                validate(&spec(Program::AptGet, &args)).is_ok(),
                "refusé à tort : {args:?}"
            );
        }
        assert!(validate(&spec(
            Program::AptGet,
            &[
                "purge",
                "-y",
                "linux-image-6.1.0-40-amd64",
                "linux-headers-6.1.0-40-amd64"
            ]
        ))
        .is_ok());

        // Refus : mise à jour du système, option libre, paquet arbitraire,
        // métapaquet, motif, paquet noyau sans version, purge sans image.
        for args in [
            vec!["install", "nginx"],
            vec!["upgrade", "-y"],
            vec!["autoremove"],
            vec!["autoremove", "--purge"],
            vec!["clean", "-o", "APT::Get::Assume-Yes=true"],
            vec!["purge", "-y", "nginx"],
            vec!["purge", "-y", "linux-image-amd64"],
            vec!["purge", "-y", "linux-image-*"],
            vec!["purge", "-y", "linux-image-6.1.0-40-amd64;id"],
            vec!["purge", "-y", "linux-headers-6.1.0-40-amd64"],
            vec!["purge", "-y", "-o", "quiet=0"],
            vec!["purge", "-y"],
        ] {
            assert!(
                validate(&spec(Program::AptGet, &args)).is_err(),
                "accepté à tort : {args:?}"
            );
        }
        // 9 paquets : au-delà de la borne.
        let mut many = vec!["purge".to_string(), "-y".to_string()];
        many.push("linux-image-1".into());
        for i in 0..8 {
            many.push(format!("linux-image-6.1.0-{i}-amd64"));
        }
        assert!(
            validate(&CommandSpec {
                program: Program::AptGet,
                args: many
            })
            .is_err()
        );
    }

    #[test]
    fn whitelist_installation_de_services() {
        // Formes acceptées : rafraîchissement des listes et jeux de paquets
        // des trois services gérés, dans l'ordre exact.
        for args in [
            vec!["update"],
            vec!["install", "-y", "--no-install-recommends", "ufw"],
            vec!["install", "-y", "--no-install-recommends", "fail2ban"],
            vec![
                "install",
                "-y",
                "--no-install-recommends",
                "clamav",
                "clamav-daemon",
                "clamav-freshclam",
            ],
        ] {
            assert!(
                validate(&spec(Program::AptGet, &args)).is_ok(),
                "refusé à tort : {args:?}"
            );
        }
        assert!(validate(&spec(Program::Ufw, &["--force", "enable"])).is_ok());
        assert!(validate(&spec(Program::Systemctl, &["enable", "fail2ban"])).is_ok());
        assert!(validate(&spec(Program::Systemctl, &["enable", "clamav-daemon"])).is_ok());

        // Refus : paquet arbitraire, jeux partiels ou dans le désordre,
        // installation sans option, activation d'une unité non gérée.
        for args in [
            vec!["install", "-y", "--no-install-recommends", "nginx"],
            vec!["install", "-y", "--no-install-recommends", "ufw", "nginx"],
            vec!["install", "-y", "--no-install-recommends"],
            vec!["install", "-y", "ufw"],
            vec!["install", "ufw"],
            vec!["-y", "install", "ufw"],
            vec![
                "install",
                "-y",
                "--no-install-recommends",
                "clamav-daemon",
                "clamav",
            ],
            vec!["install", "-y", "ufw", "--no-install-recommends"],
        ] {
            assert!(
                validate(&spec(Program::AptGet, &args)).is_err(),
                "accepté à tort : {args:?}"
            );
        }
        assert!(validate(&spec(Program::Ufw, &["--force", "disable"])).is_err());
        assert!(validate(&spec(Program::Ufw, &["--force", "enable", "now"])).is_err());
        assert!(validate(&spec(Program::Systemctl, &["enable", "nginx"])).is_err());
        assert!(validate(&spec(Program::Systemctl, &["enable", "fail2ban", "x"])).is_err());
    }

    #[test]
    fn whitelist_politique_fail2ban() {
        // Programme symbolique : aucun argument, jamais.
        assert!(validate(&spec(Program::JailPolicy, &[])).is_ok());
        for args in [
            vec!["/etc/passwd"],
            vec!["--force"],
            vec!["bantime", "0"],
            vec![";", "id"],
        ] {
            assert!(
                validate(&spec(Program::JailPolicy, &args)).is_err(),
                "accepté à tort : {args:?}"
            );
        }
        assert_eq!(
            Program::from_name("bastion-jail-policy"),
            Some(Program::JailPolicy)
        );
        assert_eq!(Program::JailPolicy.name(), "bastion-jail-policy");
    }

    #[test]
    fn whitelist_entretien_lecture() {
        assert!(validate(&spec(Program::SystemdTmpfiles, &["--clean"])).is_ok());
        assert!(validate(&spec(
            Program::DpkgQuery,
            &["-W", DPKG_FORMAT, "linux-image-*"]
        ))
        .is_ok());
        assert!(validate(&spec(Program::Du, &["-sk", "/var/log"])).is_ok());
        assert!(validate(&spec(Program::Du, &["-sk", "/etc"])).is_err());
        assert!(validate(&spec(Program::Du, &["-sk", "/var/log", "/etc"])).is_err());
        assert!(validate(&spec(Program::Du, &["-s", "/var/log"])).is_err());
        assert!(validate(&spec(Program::Df, &["-B1", "/"])).is_ok());
        assert!(validate(&spec(Program::Df, &["-B1", "/home"])).is_err());
        assert!(validate(&spec(Program::Df, &["-B1", "/ ; id"])).is_err());
        assert!(validate(&spec(Program::Uname, &["-r"])).is_ok());
        assert!(validate(&spec(Program::Uname, &["-a"])).is_err());
        assert!(validate(&spec(Program::Journalctl, &["--disk-usage"])).is_ok());
        assert!(validate(&spec(Program::Journalctl, &["--vacuum-time=14d"])).is_ok());
        assert!(validate(&spec(Program::Journalctl, &["--vacuum-time=1s"])).is_err());
        assert!(validate(&spec(Program::Journalctl, &["--vacuum-size=1G"])).is_err());
        assert!(validate(&spec(Program::Journalctl, &["--rotate"])).is_err());
        assert!(validate(&spec(Program::DpkgQuery, &["-W", DPKG_FORMAT, "*"])).is_err());
        // Format tronqué ou motif trop large : refusés.
        assert!(validate(&spec(
            Program::DpkgQuery,
            &["-W", "-f=${Package} ${Version}", "linux-image-*"]
        ))
        .is_err());
        assert!(validate(&spec(
            Program::DpkgQuery,
            &["-W", DPKG_FORMAT, "linux-image-*", "extra"]
        ))
        .is_err());
    }

    #[test]
    fn whitelist_conteneurs() {
        assert!(validate(&spec(Program::Snap, &["list", "--all"])).is_ok());
        assert!(validate(&spec(
            Program::Snap,
            &["remove", "core18", "--revision", "2812"]
        ))
        .is_ok());
        assert!(validate(&spec(
            Program::Snap,
            &["remove", "core18", "--revision", "12;id"]
        ))
        .is_err());
        assert!(validate(&spec(
            Program::Snap,
            &["remove", "core 18", "--revision", "12"]
        ))
        .is_err());
        assert!(validate(&spec(Program::Snap, &["remove", "core18"])).is_err());
        assert!(validate(&spec(Program::Snap, &["install", "foo"])).is_err());
        assert!(validate(&spec(Program::Flatpak, &["uninstall", "--unused", "-y"])).is_ok());
        assert!(validate(&spec(Program::Flatpak, &["uninstall", "org.gimp.GIMP", "-y"])).is_err());
        assert!(validate(&spec(Program::Flatpak, &["--version"])).is_ok());
        assert!(validate(&spec(Program::Docker, &["system", "df"])).is_ok());
        assert!(validate(&spec(Program::Docker, &["system", "prune", "-f"])).is_ok());
        assert!(validate(&spec(Program::Docker, &["system", "prune", "-a"])).is_err());
        assert!(validate(&spec(Program::Docker, &["run", "alpine"])).is_err());
        assert!(validate(&spec(Program::Docker, &["volume", "prune", "-f"])).is_err());
    }

    /// Le programme du helper est reconstruit depuis son nom : aucun
    /// programme hors liste ne peut être obtenu par un nom inconnu.
    /// `systemd-run` n'accepte qu'une forme : le plafond d'une analyse.
    #[test]
    fn whitelist_systemd_run() {
        let ok = [
            vec!["--scope", "--quiet", "-p", "CPUQuota=70%", "--", "clamscan", "-i", "-r", "--no-summary", "/home"],
            vec!["--scope", "--quiet", "-p", "CPUQuota=100%", "--", "clamscan", "-r", "--verbose", "/tmp"],
        ];
        for args in ok {
            let spec = CommandSpec::new(Program::SystemdRun, &args);
            assert!(validate(&spec).is_ok(), "refusé à tort : {}", spec.display());
        }
        let ko = [
            // Unité nommée : le scope sortirait du périmètre.
            vec!["--unit=evil", "--scope", "--quiet", "-p", "CPUQuota=70%", "--", "clamscan", "/tmp"],
            // Autre propriété que le plafond.
            vec!["--scope", "--quiet", "-p", "MemoryMax=1G", "--", "clamscan", "/tmp"],
            // Plafond hors bornes ou illisible.
            vec!["--scope", "--quiet", "-p", "CPUQuota=0%", "--", "clamscan", "/tmp"],
            vec!["--scope", "--quiet", "-p", "CPUQuota=101%", "--", "clamscan", "/tmp"],
            vec!["--scope", "--quiet", "-p", "CPUQuota=abc%", "--", "clamscan", "/tmp"],
            // Programme encapsulé non autorisé.
            vec!["--scope", "--quiet", "-p", "CPUQuota=70%", "--", "sh", "-c", "id"],
            vec!["--scope", "--quiet", "-p", "CPUQuota=70%", "--", "clamdscan", "/tmp"],
            // Arguments du clamscan encapsulé non validés.
            vec!["--scope", "--quiet", "-p", "CPUQuota=70%", "--", "clamscan", "--remove", "/tmp"],
            vec!["--scope", "--quiet", "-p", "CPUQuota=70%", "--", "clamscan", "etc"],
            vec!["--scope", "--quiet", "-p", "CPUQuota=70%", "--", "clamscan", "/proc/1"],
            // Forme incomplète.
            vec!["--scope", "-p", "CPUQuota=70%", "--", "clamscan", "/tmp"],
            vec!["--scope", "--quiet", "-p", "CPUQuota=70%", "clamscan", "/tmp"],
            vec!["--scope", "--quiet", "-p", "CPUQuota=70%", "--"],
        ];
        for args in ko {
            let spec = CommandSpec::new(Program::SystemdRun, &args);
            assert!(validate(&spec).is_err(), "accepté à tort : {}", spec.display());
        }
    }

    /// La commande plafonnée produite par le cœur franchit sa propre liste
    /// blanche, et le plafond est borné.
    #[test]
    fn commande_plafonnee_valide() {
        let base = CommandSpec::new(Program::Clamscan, &["-i", "-r", "--no-summary", "/home"]);
        let capped = base.clone().under_cpu_cap(70);
        assert_eq!(
            capped.display(),
            "systemd-run --scope --quiet -p CPUQuota=70% -- clamscan -i -r --no-summary /home"
        );
        assert!(validate(&capped).is_ok());
        // Bornes : jamais 0 %, jamais au-delà du maximum.
        assert!(validate(&base.clone().under_cpu_cap(0)).is_ok());
        assert!(base.clone().under_cpu_cap(0).display().contains("CPUQuota=1%"));
        assert!(base.under_cpu_cap(200).display().contains("CPUQuota=100%"));
    }

    #[test]
    fn noms_de_programmes_clos() {
        for p in [
            Program::AptGet,
            Program::SystemdTmpfiles,
            Program::DpkgQuery,
            Program::Du,
            Program::Df,
            Program::Uname,
            Program::Snap,
            Program::Flatpak,
            Program::Docker,
        ] {
            assert_eq!(Program::from_name(p.name()), Some(p));
        }
        assert_eq!(Program::from_name("systemd-run"), Some(Program::SystemdRun));
        assert_eq!(Program::from_name("rm"), None);
        assert_eq!(Program::from_name("/bin/sh"), None);
        assert_eq!(Program::from_name("docker-compose"), None);
    }
}
