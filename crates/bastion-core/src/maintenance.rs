//! Entretien : diagnostic et nettoyage de routine d'un système Debian.
//!
//! Deux principes gouvernent ce module :
//!
//! 1. **Aucune commande construite par l'interface.** Chaque tâche est une
//!    variante fermée de [`MaintTask`] ; les arguments sont figés ici et
//!    revalidés par la liste blanche ([`crate::exec::validate`]) au moment
//!    de l'exécution, y compris côté helper root.
//! 2. **Mesurer avant, mesurer après.** [`diagnose`] ne lit que des tailles
//!    et des listes (aucune écriture) ; l'interface compare deux diagnostics
//!    pour chiffrer le gain réel, sans jamais se fier à la sortie d'un outil
//!    pour annoncer un résultat.
//!
//! Les outils absents (Docker, Snap, Flatpak…) ne sont pas des erreurs : le
//! diagnostic les signale comme indisponibles et l'interface masque l'action.

use crate::error::CoreError;
use crate::exec::{CommandSpec, Program, DPKG_FORMAT};
use crate::transport::{exec_checked, exec_lax, Transport};
use std::cmp::Ordering;

/// Durée de rétention des journaux proposée par l'interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JournalRetention {
    Days7,
    Days14,
    Days30,
}

impl JournalRetention {
    pub fn days(self) -> u32 {
        match self {
            JournalRetention::Days7 => 7,
            JournalRetention::Days14 => 14,
            JournalRetention::Days30 => 30,
        }
    }

    /// Argument exact de `journalctl --vacuum-time=…` (liste close validée
    /// par la liste blanche).
    pub fn arg(self) -> &'static str {
        match self {
            JournalRetention::Days7 => "--vacuum-time=7d",
            JournalRetention::Days14 => "--vacuum-time=14d",
            JournalRetention::Days30 => "--vacuum-time=30d",
        }
    }

    pub fn all() -> [JournalRetention; 3] {
        [
            JournalRetention::Days7,
            JournalRetention::Days14,
            JournalRetention::Days30,
        ]
    }
}

/// Une routine de nettoyage exécutable sur la cible.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaintTask {
    /// Cache des paquets (`apt-get autoclean` puis `clean`).
    AptCache,
    /// Paquets orphelins et configurations résiduelles (`autoremove --purge`).
    AptOrphans,
    /// Anciens noyaux, calculés à partir du noyau en cours d'exécution.
    Kernels,
    /// Journaux systemd (`journalctl --vacuum-time`).
    Journal,
    /// Fichiers temporaires (`systemd-tmpfiles --clean`).
    TempFiles,
    /// Révisions désactivées de Snap.
    Snap,
    /// Applications Flatpak inutilisées.
    Flatpak,
    /// Données Docker non utilisées (images, conteneurs arrêtés, cache).
    Docker,
}

impl MaintTask {
    /// Toutes les tâches, dans l'ordre d'affichage.
    pub fn all() -> [MaintTask; 8] {
        [
            MaintTask::AptCache,
            MaintTask::AptOrphans,
            MaintTask::Kernels,
            MaintTask::Journal,
            MaintTask::TempFiles,
            MaintTask::Snap,
            MaintTask::Flatpak,
            MaintTask::Docker,
        ]
    }

    /// Identifiant stable (journalisation, tests).
    pub fn id(self) -> &'static str {
        match self {
            MaintTask::AptCache => "apt-cache",
            MaintTask::AptOrphans => "apt-orphans",
            MaintTask::Kernels => "kernels",
            MaintTask::Journal => "journal",
            MaintTask::TempFiles => "temp-files",
            MaintTask::Snap => "snap",
            MaintTask::Flatpak => "flatpak",
            MaintTask::Docker => "docker",
        }
    }

    /// Libellé court pour le journal des commandes.
    pub fn describe(self) -> &'static str {
        match self {
            MaintTask::AptCache => "Entretien : cache APT",
            MaintTask::AptOrphans => "Entretien : paquets orphelins",
            MaintTask::Kernels => "Entretien : anciens noyaux",
            MaintTask::Journal => "Entretien : journaux système",
            MaintTask::TempFiles => "Entretien : fichiers temporaires",
            MaintTask::Snap => "Entretien : révisions Snap",
            MaintTask::Flatpak => "Entretien : Flatpak inutilisés",
            MaintTask::Docker => "Entretien : données Docker",
        }
    }
}

/// Paquet noyau installé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KernelEntry {
    /// Version du noyau, ex. « 6.12.107+deb13-amd64 ».
    pub version: String,
    /// Paquet `linux-image-…`.
    pub image: String,
    /// Paquet `linux-headers-…` de la même version, s'il est installé.
    pub headers: Option<String>,
    /// Vrai pour le noyau en cours d'exécution.
    pub running: bool,
}

/// Révision Snap désactivée (ancienne version conservée par Snap).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapRevision {
    pub name: String,
    pub revision: String,
}

impl SnapRevision {
    pub fn label(&self) -> String {
        format!("{} (r{})", self.name, self.revision)
    }
}

/// Photographie de l'occupation d'une cible. Toutes les mesures sont
/// optionnelles : un outil absent ou refusé laisse le champ à `None`, ce qui
/// est affiché comme « indisponible » plutôt que comme zéro.
#[derive(Debug, Clone, Default)]
pub struct MaintDiag {
    pub apt_cache_bytes: Option<u64>,
    pub log_bytes: Option<u64>,
    pub tmp_bytes: Option<u64>,
    pub var_tmp_bytes: Option<u64>,
    /// Occupation des journaux systemd (`journalctl --disk-usage`).
    pub journal_bytes: Option<u64>,
    pub fs_total_bytes: Option<u64>,
    pub fs_free_bytes: Option<u64>,
    /// Nombre de paquets que `autoremove` supprimerait (simulation APT).
    pub apt_removable: Option<u32>,
    pub running_kernel: Option<String>,
    pub kernels: Vec<KernelEntry>,
    pub snap_revisions: Vec<SnapRevision>,
    pub snap_present: bool,
    pub flatpak_present: bool,
    pub docker_present: bool,
    /// Sortie brute de `docker system df` (information).
    pub docker_df: Option<String>,
}

impl MaintDiag {
    /// Paquets à purger pour retirer les anciens noyaux.
    ///
    /// Règles de sécurité :
    /// * sans noyau en cours identifié (`uname -r`), **rien** n'est proposé ;
    /// * le noyau en cours est toujours conservé ;
    /// * le plus récent des autres noyaux est conservé (filet de sécurité) ;
    /// * au plus trois noyaux sont proposés par passe (six paquets au total,
    ///   borne de la liste blanche `apt-get purge`).
    pub fn kernel_purge_plan(&self) -> Vec<String> {
        if self.running_kernel.is_none() {
            return Vec::new();
        }
        // Aucun paquet reconnu comme le noyau courant (noyau maison, `uname -r`
        // qui ne correspond à aucune entrée) : on ne propose rien, purger le
        // noyau en cours rendrait la machine non amorçable.
        if !self.kernels.iter().any(|k| k.running) {
            return Vec::new();
        }
        let mut candidates: Vec<&KernelEntry> = self.kernels.iter().filter(|k| !k.running).collect();
        if candidates.len() <= 1 {
            return Vec::new();
        }
        candidates.sort_by(|a, b| version_cmp(&a.version, &b.version));
        // Le plus récent reste installé : on ne retire que les précédents.
        candidates.pop();
        let mut plan = Vec::new();
        for k in candidates.iter().take(3) {
            plan.push(k.image.clone());
            if let Some(h) = &k.headers {
                plan.push(h.clone());
            }
        }
        plan
    }

    /// Nombre de noyaux réellement supprimables (hors noyau courant et hors
    /// filet de sécurité).
    pub fn removable_kernels(&self) -> usize {
        self.kernel_purge_plan()
            .iter()
            .filter(|p| p.starts_with("linux-image-"))
            .count()
    }

    /// Vrai si au moins une mesure a pu être obtenue.
    pub fn has_measures(&self) -> bool {
        self.apt_cache_bytes.is_some()
            || self.journal_bytes.is_some()
            || self.tmp_bytes.is_some()
            || self.fs_free_bytes.is_some()
    }
}

/// Résultat d'une tâche : message technique, lignes de détail et erreurs
/// partielles (une révision Snap peut échouer sans invalider le reste).
#[derive(Debug, Clone, Default)]
pub struct MaintReport {
    pub summary: String,
    pub details: Vec<String>,
    pub errors: Vec<String>,
    /// Octets mesurés avant/après par le cœur, quand la tâche s'y prête
    /// (cache APT, journaux, temporaires) ou à défaut via `df` (espace
    /// disque libre). `None` : aucune mesure exploitable.
    pub freed_bytes: Option<u64>,
}

// ---------------------------------------------------------------------------
// Analyse des sorties (fonctions pures, testées unitairement)
// ---------------------------------------------------------------------------

/// `du -sk` : « 1234\t/chemin ». `du` sort en code 1 quand un sous-répertoire
/// est illisible tout en affichant un total : on ne regarde que la sortie.
pub fn parse_du_kb(stdout: &str) -> Option<u64> {
    let first = stdout.lines().find(|l| !l.trim().is_empty())?;
    let kb = first.split_whitespace().next()?.parse::<u64>().ok()?;
    Some(kb.saturating_mul(1024))
}

/// `df -B1 /` : en-tête puis une ligne de chiffres.
/// On lit total (colonne 2) et disponible (colonne 4).
pub fn parse_df(stdout: &str) -> Option<(u64, u64)> {
    for line in stdout.lines().skip(1) {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() >= 4 {
            if let (Ok(total), Ok(free)) = (f[1].parse::<u64>(), f[3].parse::<u64>()) {
                return Some((total, free));
            }
        }
    }
    None
}

/// Convertit « 95M », « 1,2G », « 512K », « 1024B » en octets.
/// Le séparateur décimal peut être un point (C) ou une virgule (fr).
pub fn parse_size(token: &str) -> Option<u64> {
    let t = token.trim().trim_end_matches('.');
    if t.is_empty() {
        return None;
    }
    let (num, mult) = match t.chars().last()? {
        'B' => (&t[..t.len() - 1], 1u64),
        'K' | 'k' => (&t[..t.len() - 1], 1024),
        'M' | 'm' => (&t[..t.len() - 1], 1024 * 1024),
        'G' | 'g' => (&t[..t.len() - 1], 1024 * 1024 * 1024),
        'T' | 't' => (&t[..t.len() - 1], 1024u64.pow(4)),
        _ => (t, 1),
    };
    let normalized = num.replace(',', ".");
    let value: f64 = normalized.parse().ok()?;
    if !value.is_finite() || value < 0.0 {
        return None;
    }
    Some((value * mult as f64) as u64)
}

/// `journalctl --disk-usage` : la taille est le dernier jeton numérique
/// suivi d'une unité (« take up 95M », « occupent 95,3M »).
pub fn parse_journal_bytes(stdout: &str) -> Option<u64> {
    for line in stdout.lines().rev() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        for tok in tokens.iter().rev() {
            let has_unit = tok
                .chars()
                .last()
                .is_some_and(|c| "BKMGTPbkmgtp".contains(c));
            let numeric = tok
                .trim_end_matches(|c: char| c.is_ascii_alphabetic())
                .replace(',', ".");
            let looks_numeric = numeric
                .chars()
                .all(|c| c.is_ascii_digit() || c == '.')
                && numeric.chars().any(|c| c.is_ascii_digit());
            if has_unit && looks_numeric {
                return parse_size(tok);
            }
        }
    }
    None
}

/// Compare deux versions de noyau (« 6.12.9+deb13-amd64 ») : segments
/// numériques comparés en nombre, suffixe alphabétique en texte. Sert
/// uniquement à désigner le noyau le plus récent à conserver.
pub fn version_cmp(a: &str, b: &str) -> Ordering {
    let split = |v: &str| -> Vec<String> {
        v.split(['.', '-', '+', '~', ':'])
            .map(|s| s.to_string())
            .collect()
    };
    let (sa, sb) = (split(a), split(b));
    for (x, y) in sa.iter().zip(sb.iter()) {
        let ord = match (x.parse::<u64>(), y.parse::<u64>()) {
            (Ok(nx), Ok(ny)) => nx.cmp(&ny),
            _ => x.cmp(y),
        };
        if ord != Ordering::Equal {
            return ord;
        }
    }
    sa.len().cmp(&sb.len())
}

/// Liste des noyaux installés, à partir des sorties de `dpkg-query` sur
/// `linux-image-*` et `linux-headers-*` (`Paquet Version Statut`).
///
/// Seuls les paquets réellement installés (`install ok installed`) sont
/// retenus ; les métapaquets (`linux-image-amd64`) et les variantes
/// `-unsigned` sont écartés : ils ne désignent pas un noyau daté.
pub fn parse_kernels(images: &str, headers: &str, running: &str) -> Vec<KernelEntry> {
    let mut out: Vec<KernelEntry> = Vec::new();
    for line in images.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 2 {
            continue;
        }
        let (name, version) = (f[0], f[1]);
        if !line.contains("install ok installed") {
            continue;
        }
        if name.contains("-unsigned") || name.contains("-dbg") {
            continue;
        }
        let Some(key) = name.strip_prefix("linux-image-") else {
            continue;
        };
        if !key.starts_with(|c: char| c.is_ascii_digit()) || version.is_empty() {
            continue;
        }
        if out.iter().any(|k| k.version == key) {
            continue;
        }
        out.push(KernelEntry {
            version: key.to_string(),
            image: name.to_string(),
            headers: None,
            running: key == running,
        });
    }
    for line in headers.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 2 || !line.contains("install ok installed") {
            continue;
        }
        let Some(key) = f[0].strip_prefix("linux-headers-") else {
            continue;
        };
        if !key.starts_with(|c: char| c.is_ascii_digit()) {
            continue;
        }
        if let Some(k) = out.iter_mut().find(|k| k.version == key) {
            k.headers = Some(f[0].to_string());
        }
    }
    out.sort_by(|a, b| version_cmp(&a.version, &b.version));
    out
}

/// `snap list --all` : lignes dont la colonne « Notes » vaut « disabled ».
/// Nom en colonne 1, révision en colonne 3.
pub fn parse_snap_disabled(stdout: &str) -> Vec<SnapRevision> {
    let mut out = Vec::new();
    for line in stdout.lines().skip(1) {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 3 {
            continue;
        }
        let disabled = f.contains(&"disabled");
        if !disabled {
            continue;
        }
        let (name, rev) = (f[0], f[2]);
        if rev.chars().all(|c| c.is_ascii_digit()) {
            out.push(SnapRevision {
                name: name.to_string(),
                revision: rev.to_string(),
            });
        }
    }
    out
}

/// Nombre de paquets que `autoremove` supprimerait.
///
/// APT affiche une ligne par action (`Remv paquet [version]`, jeton non
/// traduit) ; à défaut, la ligne de synthèse anglaise (« 12 to remove ») ou
/// française (« 12 à enlever ») est utilisée.
pub fn parse_apt_removable(stdout: &str) -> Option<u32> {
    let mut count = 0u32;
    for line in stdout.lines() {
        if line.trim_start().starts_with("Remv ") {
            count += 1;
        }
    }
    if count > 0 {
        return Some(count);
    }
    for line in stdout.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        for (i, tok) in f.iter().enumerate() {
            if (*tok == "to" && f.get(i + 1) == Some(&"remove"))
                || (*tok == "à" && f.get(i + 1) == Some(&"enlever"))
            {
                // « 0 upgraded, …, 4 to remove » / « …, 3 à enlever » :
                // le nombre est le jeton qui précède immédiatement.
                let n = f.get(i.wrapping_sub(1));
                if let Some(n) = n.and_then(|s| s.parse::<u32>().ok()) {
                    return Some(n);
                }
            }
        }
    }
    None
}

/// Taille annoncée par `journalctl --vacuum-time` (« freed 12.3M »).
pub fn parse_freed_bytes(stdout: &str) -> Option<u64> {
    for line in stdout.lines() {
        if let Some(pos) = line.find("freed ") {
            let rest = &line[pos + "freed ".len()..];
            if let Some(tok) = rest.split_whitespace().next() {
                if let Some(b) = parse_size(tok) {
                    return Some(b);
                }
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Diagnostic
// ---------------------------------------------------------------------------

async fn du_bytes(t: &dyn Transport, path: &str) -> Option<u64> {
    let spec = CommandSpec::new(Program::Du, &["-sk", path]);
    let out = exec_lax(t, &spec).await.ok()?;
    parse_du_kb(&out.stdout)
}

async fn probe(t: &dyn Transport, spec: &CommandSpec) -> bool {
    matches!(exec_lax(t, spec).await, Ok(o) if o.success())
}

/// Mesure l'occupation de la cible. Aucune écriture : uniquement des
/// commandes de lecture (`du`, `df`, `journalctl --disk-usage`,
/// `dpkg-query`, `snap list`, `docker system df`).
pub async fn diagnose(t: &dyn Transport) -> Result<MaintDiag, CoreError> {
    let mut d = MaintDiag {
        apt_cache_bytes: du_bytes(t, "/var/cache/apt/archives").await,
        log_bytes: du_bytes(t, "/var/log").await,
        tmp_bytes: du_bytes(t, "/tmp").await,
        var_tmp_bytes: du_bytes(t, "/var/tmp").await,
        ..Default::default()
    };

    if let Ok(o) = exec_lax(t, &CommandSpec::new(Program::Journalctl, &["--disk-usage"])).await {
        d.journal_bytes = parse_journal_bytes(&o.stdout);
    }

    if let Ok(o) = exec_lax(t, &CommandSpec::new(Program::Df, &["-B1", "/"])).await {
        if let Some((total, free)) = parse_df(&o.stdout) {
            d.fs_total_bytes = Some(total);
            d.fs_free_bytes = Some(free);
        }
    }

    if let Ok(o) = exec_lax(t, &CommandSpec::new(Program::Uname, &["-r"])).await {
        if o.success() {
            let r = o.stdout.trim().to_string();
            if !r.is_empty() {
                d.running_kernel = Some(r);
            }
        }
    }

    let images = exec_lax(
        t,
        &CommandSpec::new(
            Program::DpkgQuery,
            &["-W", DPKG_FORMAT, "linux-image-*"],
        ),
    )
    .await
    .ok()
    .map(|o| o.stdout)
    .unwrap_or_default();
    let headers = exec_lax(
        t,
        &CommandSpec::new(
            Program::DpkgQuery,
            &["-W", DPKG_FORMAT, "linux-headers-*"],
        ),
    )
    .await
    .ok()
    .map(|o| o.stdout)
    .unwrap_or_default();
    d.kernels = parse_kernels(&images, &headers, d.running_kernel.as_deref().unwrap_or(""));

    if let Ok(o) = exec_lax(t, &CommandSpec::new(Program::AptGet, &["-s", "autoremove"])).await {
        d.apt_removable = parse_apt_removable(&o.stdout);
    }

    d.snap_present = probe(t, &CommandSpec::new(Program::Snap, &["version"])).await;
    if d.snap_present {
        if let Ok(o) = exec_lax(t, &CommandSpec::new(Program::Snap, &["list", "--all"])).await {
            d.snap_revisions = parse_snap_disabled(&o.stdout);
        }
    }
    d.flatpak_present = probe(t, &CommandSpec::new(Program::Flatpak, &["--version"])).await;
    d.docker_present = probe(t, &CommandSpec::new(Program::Docker, &["--version"])).await;
    if d.docker_present {
        if let Ok(o) = exec_lax(t, &CommandSpec::new(Program::Docker, &["system", "df"])).await {
            if o.success() {
                let text = o.stdout.lines().take(6).collect::<Vec<_>>().join("\n");
                if !text.trim().is_empty() {
                    d.docker_df = Some(text);
                }
            }
        }
    }

    Ok(d)
}

// ---------------------------------------------------------------------------
// Exécution des tâches
// ---------------------------------------------------------------------------

/// Lignes de détail d'une sortie d'outil. APT est localisé : on accepte les
/// préfixes anglais et français de la même action.
fn detail_lines(stdout: &str, prefixes: &[&str], max: usize) -> Vec<String> {
    stdout
        .lines()
        .filter(|l| {
            let t = l.trim_start();
            prefixes.iter().any(|p| t.starts_with(p))
        })
        .map(|l| l.trim().to_string())
        .take(max)
        .collect()
}

/// Différence positive entre deux mesures (`None` si l'une manque ou si le
/// nettoyage n'a rien libéré de mesurable).
fn freed(before: Option<u64>, after: Option<u64>) -> Option<u64> {
    match (before, after) {
        (Some(b), Some(a)) if b > a => Some(b - a),
        _ => None,
    }
}

async fn apt_cache_bytes(t: &dyn Transport) -> Option<u64> {
    du_bytes(t, "/var/cache/apt/archives").await
}

async fn temp_bytes(t: &dyn Transport) -> Option<u64> {
    let a = du_bytes(t, "/tmp").await;
    let b = du_bytes(t, "/var/tmp").await;
    match (a, b) {
        (None, None) => None,
        (a, b) => Some(a.unwrap_or(0) + b.unwrap_or(0)),
    }
}

async fn journal_bytes(t: &dyn Transport) -> Option<u64> {
    let out = exec_lax(t, &CommandSpec::new(Program::Journalctl, &["--disk-usage"]))
        .await
        .ok()?;
    parse_journal_bytes(&out.stdout)
}

async fn fs_free_bytes(t: &dyn Transport) -> Option<u64> {
    let out = exec_lax(t, &CommandSpec::new(Program::Df, &["-B1", "/"])).await.ok()?;
    parse_df(&out.stdout).map(|(_, free)| free)
}

/// Mesure une grandeur avant et après une opération de nettoyage.
macro_rules! measured {
    ($metric:expr, $body:expr) => {{
        let before = $metric.await;
        let report = $body.await;
        match report {
            Ok(mut r) => {
                r.freed_bytes = freed(before, $metric.await);
                Ok(r)
            }
            Err(e) => Err(e),
        }
    }};
}

/// Exécute une tâche de nettoyage. Les commandes sont figées ici ; la liste
/// blanche les revalide avant exécution.
pub async fn run_task(
    t: &dyn Transport,
    task: MaintTask,
    retention: JournalRetention,
) -> Result<MaintReport, CoreError> {
    match task {
        MaintTask::AptCache => measured!(apt_cache_bytes(t), async {
            exec_checked(t, &CommandSpec::new(Program::AptGet, &["autoclean"])).await?;
            let out = exec_checked(t, &CommandSpec::new(Program::AptGet, &["clean"])).await?;
            Ok(MaintReport {
                summary: format!(
                    "cache des paquets vidé ({})",
                    tail_line(&out).unwrap_or_else(|| "apt-get clean".into())
                ),
                details: Vec::new(),
                errors: Vec::new(),
                freed_bytes: None,
            })
        }),
        MaintTask::AptOrphans => {
            let out = exec_checked(
                t,
                &CommandSpec::new(Program::AptGet, &["autoremove", "--purge", "-y"]),
            )
            .await?;
            let removed = detail_lines(&out, &["Removing ", "Suppression de "], 40);
            Ok(MaintReport {
                summary: format!("{} paquet(s) retiré(s)", removed.len()),
                details: removed,
                errors: Vec::new(),
                freed_bytes: None,
            })
        }
        MaintTask::Kernels => {
            // La liste est établie **avant** toute suppression : sans noyau
            // en cours identifiable, rien n'est proposé.
            let running = exec_checked(t, &CommandSpec::new(Program::Uname, &["-r"]))
                .await?
                .trim()
                .to_string();
            let images = exec_lax(
                t,
                &CommandSpec::new(
                    Program::DpkgQuery,
                    &["-W", DPKG_FORMAT, "linux-image-*"],
                ),
            )
            .await
            .map(|o| o.stdout)
            .unwrap_or_default();
            let headers = exec_lax(
                t,
                &CommandSpec::new(
                    Program::DpkgQuery,
                    &["-W", DPKG_FORMAT, "linux-headers-*"],
                ),
            )
            .await
            .map(|o| o.stdout)
            .unwrap_or_default();
            let kernels = parse_kernels(&images, &headers, &running);
            let diag = MaintDiag {
                running_kernel: Some(running.clone()),
                kernels,
                ..Default::default()
            };
            let plan = diag.kernel_purge_plan();
            if plan.is_empty() {
                return Ok(MaintReport {
                    summary: format!("aucun ancien noyau à retirer (noyau en cours : {running})"),
                    details: Vec::new(),
                    errors: Vec::new(),
                    freed_bytes: None,
                });
            }
            measured!(fs_free_bytes(t), async {
                let mut args: Vec<&str> = vec!["purge", "-y"];
                args.extend(plan.iter().map(|s| s.as_str()));
                let out = exec_checked(t, &CommandSpec::new(Program::AptGet, &args)).await?;
                let mut details = detail_lines(&out, &["Removing ", "Suppression de "], 40);
                if details.is_empty() {
                    details = plan.clone();
                }
                Ok(MaintReport {
                    summary: format!(
                        "{} noyau(x) retiré(s)",
                        plan.iter()
                            .filter(|p| p.starts_with("linux-image-"))
                            .count()
                    ),
                    details,
                    errors: Vec::new(),
                    freed_bytes: None,
                })
            })
        }
        MaintTask::Journal => measured!(journal_bytes(t), async {
            let spec = CommandSpec::new(Program::Journalctl, &[retention.arg()]);
            let out = exec_checked(t, &spec).await?;
            let freed = parse_freed_bytes(&out);
            Ok(MaintReport {
                summary: freed
                    .map(|b| format!("journaux purgés, {} libérés (rétention {} j)", human_bytes(b), retention.days()))
                    .unwrap_or_else(|| format!("journaux purgés (rétention {} j)", retention.days())),
                details: out
                    .lines()
                    .filter(|l| !l.trim().is_empty())
                    .take(6)
                    .map(|l| l.trim().to_string())
                    .collect(),
                errors: Vec::new(),
                freed_bytes: None,
            })
        }),
        MaintTask::TempFiles => measured!(temp_bytes(t), async {
            let out = exec_checked(t, &CommandSpec::new(Program::SystemdTmpfiles, &["--clean"])).await?;
            Ok(MaintReport {
                summary: "fichiers temporaires expirés supprimés".into(),
                details: out
                    .lines()
                    .filter(|l| !l.trim().is_empty())
                    .take(20)
                    .map(|l| l.trim().to_string())
                    .collect(),
                errors: Vec::new(),
                freed_bytes: None,
            })
        }),
        MaintTask::Snap => {
            // On liste d'abord : rien à retirer ⇒ aucune commande d'écriture.
            let list = exec_checked(t, &CommandSpec::new(Program::Snap, &["list", "--all"])).await?;
            let revs = parse_snap_disabled(&list);
            if revs.is_empty() {
                return Ok(MaintReport {
                    summary: "aucune révision Snap désactivée".into(),
                    details: Vec::new(),
                    errors: Vec::new(),
                    freed_bytes: None,
                });
            }
            measured!(fs_free_bytes(t), async {
                let mut details = Vec::new();
                let mut errors = Vec::new();
                for r in revs.iter().take(8) {
                    let spec = CommandSpec::new(
                        Program::Snap,
                        &["remove", r.name.as_str(), "--revision", r.revision.as_str()],
                    );
                    match exec_lax(t, &spec).await {
                        Ok(o) if o.success() => details.push(r.label()),
                        Ok(o) => errors.push(format!(
                            "{} : {}",
                            r.label(),
                            first_non_empty(&o.stderr)
                                .or_else(|| first_non_empty(&o.stdout))
                                .unwrap_or_default()
                        )),
                        Err(e) => errors.push(format!("{} : {e}", r.label())),
                    }
                }
                Ok(MaintReport {
                    summary: format!("{} révision(s) Snap retirée(s)", details.len()),
                    details,
                    errors,
                    freed_bytes: None,
                })
            })
        }
        MaintTask::Flatpak => measured!(fs_free_bytes(t), async {
            let out = exec_checked(t, &CommandSpec::new(Program::Flatpak, &["uninstall", "--unused", "-y"]))
                .await?;
            Ok(MaintReport {
                summary: "applications Flatpak inutilisées retirées".into(),
                details: out
                    .lines()
                    .filter(|l| !l.trim().is_empty())
                    .take(20)
                    .map(|l| l.trim().to_string())
                    .collect(),
                errors: Vec::new(),
                freed_bytes: None,
            })
        }),
        MaintTask::Docker => measured!(fs_free_bytes(t), async {
            let out = exec_checked(t, &CommandSpec::new(Program::Docker, &["system", "prune", "-f"])).await?;
            Ok(MaintReport {
                summary: "données Docker non utilisées supprimées".into(),
                details: out
                    .lines()
                    .filter(|l| !l.trim().is_empty())
                    .take(20)
                    .map(|l| l.trim().to_string())
                    .collect(),
                errors: Vec::new(),
                freed_bytes: None,
            })
        }),
    }
}

fn tail_line(s: &str) -> Option<String> {
    s.lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .map(|l| l.trim().to_string())
}

fn first_non_empty(s: &str) -> Option<String> {
    s.lines()
        .find(|l| !l.trim().is_empty())
        .map(|l| l.trim().to_string())
}

/// Format court lisible : « 412 Mo », « 1,2 Go » (séparateur français).
pub fn human_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    let b = bytes as f64;
    if b >= KB * KB * KB {
        format!("{:.1} Go", b / (KB * KB * KB)).replace('.', ",")
    } else if b >= KB * KB {
        format!("{:.1} Mo", b / (KB * KB)).replace('.', ",")
    } else if b >= KB {
        format!("{:.0} Ko", b / KB)
    } else {
        format!("{bytes} o")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Entrée de noyau pour les tests de purge.
    fn noyau(version: &str, running: bool) -> KernelEntry {
        KernelEntry {
            version: version.into(),
            image: format!("linux-image-{version}"),
            headers: None,
            running,
        }
    }

    /// Aucun noyau installé n'est reconnu comme le noyau courant (`uname -r`
    /// ne correspond à rien) : rien n'est proposé à la purge, sinon le noyau
    /// en cours pourrait partir et la machine ne redémarrerait plus.
    #[test]
    fn purge_refusee_sans_noyau_courant_identifie() {
        let diag = MaintDiag {
            running_kernel: Some("6.12.0-maison".into()),
            kernels: vec![noyau("6.1.0-1-amd64", false), noyau("6.0.0-1-amd64", false)],
            ..Default::default()
        };
        assert!(diag.kernel_purge_plan().is_empty());
        assert_eq!(diag.removable_kernels(), 0);
    }

    /// Le noyau courant identifié est conservé, les anciens sont proposés.
    #[test]
    fn purge_conserve_le_noyau_courant() {
        let diag = MaintDiag {
            running_kernel: Some("6.6.0".into()),
            kernels: vec![
                noyau("6.1.0", false),
                noyau("6.5.0", false),
                noyau("6.6.0", true),
            ],
            ..Default::default()
        };
        let plan = diag.kernel_purge_plan();
        assert!(
            !plan.iter().any(|p| p.contains("6.6.0")),
            "noyau courant purgé : {plan:?}"
        );
        assert!(plan.iter().any(|p| p.contains("6.1.0")));
    }

    #[test]
    fn du_et_df() {
        assert_eq!(parse_du_kb("198504\t/var/log\n"), Some(203_268_096));
        assert_eq!(parse_du_kb(""), None);
        assert_eq!(parse_du_kb("pas un nombre\n"), None);
        let df = "Sys. de fichiers blocs de 1B Utilisé Disponible Uti% Monté sur\n\
                  /dev/mapper/vg-root 484151812096 184283602944 275199410176 41% /\n";
        assert_eq!(parse_df(df), Some((484151812096, 275199410176)));
        assert_eq!(parse_df("n'importe quoi"), None);
    }

    #[test]
    fn tailles_lisibles_et_journal() {
        assert_eq!(parse_size("95M"), Some(95 * 1024 * 1024));
        assert_eq!(parse_size("1,2G"), Some((1.2 * 1024.0 * 1024.0 * 1024.0) as u64));
        assert_eq!(parse_size("512K"), Some(512 * 1024));
        assert_eq!(parse_size("1024B"), Some(1024));
        assert_eq!(parse_size("abc"), None);
        let out = "Hint: you are not seeing everything.\n\
                   Archived and active journals take up 95M in the file system.\n";
        assert_eq!(parse_journal_bytes(out), Some(95 * 1024 * 1024));
        let fr = "Les journaux archivés et actifs occupent 95,3M dans le système de fichiers.\n";
        assert_eq!(parse_journal_bytes(fr), Some((95.3 * 1024.0 * 1024.0) as u64));
        assert_eq!(parse_freed_bytes("Vacuuming done, freed 12.3M of archived journals.\n"), Some((12.3 * 1024.0 * 1024.0) as u64));
        assert_eq!(human_bytes(0), "0 o");
        assert_eq!(human_bytes(2 * 1024 * 1024 * 1024), "2,0 Go");
    }

    #[test]
    fn simulation_apt() {
        let sim = "NOTE: This is only a simulation!\n\
                   Remv linux-image-6.1.0-40-amd64 [6.1.0-40]\n\
                   Remv linux-headers-6.1.0-40-amd64 [6.1.0-40]\n";
        assert_eq!(parse_apt_removable(sim), Some(2));
        let fr = "0 mis à jour, 0 nouvellement installés, 3 à enlever et 0 non mis à jour.\n";
        assert_eq!(parse_apt_removable(fr), Some(3));
        let en = "0 upgraded, 0 newly installed, 4 to remove and 0 not upgraded.\n";
        assert_eq!(parse_apt_removable(en), Some(4));
        assert_eq!(parse_apt_removable(""), None);
    }

    fn images() -> String {
        [
            "linux-image-6.12.107+deb13-amd64 6.12.107-1 install ok installed",
            "linux-image-6.12.118+deb13-amd64 6.12.118-1 install ok installed",
            "linux-image-7.3.8+deb14-amd64 7.3.8-1 install ok installed",
            "linux-image-7.3.9+deb14-amd64 7.3.9-1 install ok installed",
            "linux-image-amd64 7.3.9-1 install ok installed",
            "linux-image-6.12.107+deb13-amd64-unsigned  unknown ok not-installed",
            "linux-image-5.0.0-old 5.0.0-1 deinstall ok config-files",
        ]
        .join("\n")
    }

    #[test]
    fn noyaux_installes_seulement() {
        let k = parse_kernels(&images(), "", "7.3.9+deb14-amd64");
        // 4 images réelles : métapaquet, -unsigned et « config-files » écartés.
        assert_eq!(k.len(), 4, "noyaux : {k:?}");
        assert!(k.iter().all(|e| !e.image.contains("unsigned")));
        assert!(k.iter().all(|e| e.image != "linux-image-amd64"));
        assert!(k.iter().any(|e| e.running && e.version == "7.3.9+deb14-amd64"));
        let headers = "linux-headers-7.3.8+deb14-amd64 7.3.8-1 install ok installed";
        let k = parse_kernels(&images(), headers, "7.3.9+deb14-amd64");
        let k38 = k.iter().find(|e| e.version.starts_with("7.3.8")).unwrap();
        assert_eq!(
            k38.headers.as_deref(),
            Some("linux-headers-7.3.8+deb14-amd64")
        );
    }

    #[test]
    fn plan_noyaux_conserve_courant_et_plus_recent() {
        let k = parse_kernels(&images(), "", "7.3.9+deb14-amd64");
        let d = MaintDiag {
            running_kernel: Some("7.3.9+deb14-amd64".into()),
            kernels: k,
            ..Default::default()
        };
        let plan = d.kernel_purge_plan();
        // 6.12.107 et 6.12.118 partent ; 7.3.8 (le plus récent hors courant)
        // et 7.3.9 (courant) restent.
        assert_eq!(
            plan,
            vec![
                "linux-image-6.12.107+deb13-amd64".to_string(),
                "linux-image-6.12.118+deb13-amd64".to_string()
            ]
        );
        assert!(!plan.iter().any(|p| p.contains("7.3.8")));
        assert!(!plan.iter().any(|p| p.contains("7.3.9")));
        assert_eq!(d.removable_kernels(), 2);
    }

    #[test]
    fn plan_noyaux_vide_sans_noyau_courant_ou_sans_secours() {
        let k = parse_kernels(&images(), "", "");
        let d = MaintDiag {
            running_kernel: None,
            kernels: k.clone(),
            ..Default::default()
        };
        assert!(d.kernel_purge_plan().is_empty(), "sans uname -r, aucune purge");

        let d = MaintDiag {
            running_kernel: Some("7.3.9+deb14-amd64".into()),
            kernels: k.into_iter().filter(|e| e.running).collect(),
            ..Default::default()
        };
        assert!(d.kernel_purge_plan().is_empty(), "un seul noyau : conservé");
    }

    #[test]
    fn plan_noyaux_borne_a_trois() {
        let images = (0..8)
            .map(|i| format!("linux-image-6.0.{i}-amd64 6.0.{i}-1 install ok installed"))
            .collect::<Vec<_>>()
            .join("\n");
        let k = parse_kernels(&images, "", "6.0.7-amd64");
        let d = MaintDiag {
            running_kernel: Some("6.0.7-amd64".into()),
            kernels: k,
            ..Default::default()
        };
        let plan = d.kernel_purge_plan();
        assert_eq!(plan.len(), 3, "au plus 3 noyaux par passe : {plan:?}");
        // Les trois plus anciens sont proposés, pas les plus récents.
        assert!(plan.iter().any(|p| p.contains("6.0.0")));
        assert!(!plan.iter().any(|p| p.contains("6.0.6")));
    }

    #[test]
    fn revisions_snap() {
        let out = "Name               Version        Rev    Tracking       Publisher   Notes\n\
                   firefox            126.0-1        4300   latest/stable  mozilla✓    -\n\
                   core18             20240401       2812   latest/stable  canonical✓  disabled\n\
                   gtk-common-themes  0.1-81        3197   latest/stable  canonical✓  disabled\n\
                   bare               1.0              5   latest/stable  canonical✓  -\n";
        let r = parse_snap_disabled(out);
        assert_eq!(
            r,
            vec![
                SnapRevision { name: "core18".into(), revision: "2812".into() },
                SnapRevision { name: "gtk-common-themes".into(), revision: "3197".into() },
            ]
        );
        assert!(parse_snap_disabled("Name Version Rev\n").is_empty());
    }

    #[test]
    fn comparaison_de_versions() {
        assert_eq!(version_cmp("6.12.9+deb13-amd64", "6.12.118+deb13-amd64"), Ordering::Less);
        assert_eq!(version_cmp("7.0.0", "6.99.99"), Ordering::Greater);
        assert_eq!(version_cmp("6.12.9", "6.12.9"), Ordering::Equal);
        assert_eq!(version_cmp("6.9", "6.10"), Ordering::Less);
    }

    #[test]
    fn identifiants_de_taches_stables() {
        for t in MaintTask::all() {
            assert!(!t.id().is_empty());
            assert!(!t.describe().is_empty());
        }
        assert_eq!(MaintTask::all().len(), 8);
        assert_eq!(JournalRetention::all()[0].arg(), "--vacuum-time=7d");
        assert_eq!(JournalRetention::Days30.days(), 30);
    }
}

