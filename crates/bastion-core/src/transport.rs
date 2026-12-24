//! Abstraction de transport : exécuter une commande sur la cible, quelle que
//! soit la manière d'y accéder (local root, helper polkit, SSH).

use crate::error::CoreError;
use crate::exec::{ensure_whitelisted, CommandSpec, Program};
use async_trait::async_trait;

/// Délai d'attente d'une commande selon le programme. Les analyses
/// antivirus peuvent parcourir des dizaines de milliers de fichiers : elles
/// disposent de plusieurs heures. Les opérations d'entretien (paquets,
/// conteneurs, journaux) durent légitimement plusieurs minutes ; tout le
/// reste reste borné court (commande bloquée, connexion perdue…).
pub fn command_timeout(program: &Program) -> std::time::Duration {
    match program {
        Program::Clamscan | Program::Clamdscan => std::time::Duration::from_secs(4 * 3600),
        // Le seul usage de `systemd-run` est d'encapsuler une analyse : le
        // délai est celui du programme encapsulé.
        Program::SystemdRun => std::time::Duration::from_secs(4 * 3600),
        // APT réécrit des centaines de fichiers, apt-get autoremove peut
        // reconstruire des initramfs : quinze minutes sont raisonnables.
        Program::AptGet => std::time::Duration::from_secs(15 * 60),
        // Nettoyage de /tmp et /var/tmp piloté par tmpfiles.d.
        Program::SystemdTmpfiles => std::time::Duration::from_secs(10 * 60),
        // Compressions de journaux : mesure et purge.
        Program::Journalctl => std::time::Duration::from_secs(5 * 60),
        Program::Snap => std::time::Duration::from_secs(5 * 60),
        Program::Flatpak => std::time::Duration::from_secs(10 * 60),
        Program::Docker => std::time::Duration::from_secs(10 * 60),
        // Mesures locales : `du` peut parcourir un cache volumineux.
        Program::Du => std::time::Duration::from_secs(2 * 60),
        _ => std::time::Duration::from_secs(60),
    }
}

/// Résultat d'une commande système.
#[derive(Debug, Clone, Default)]
pub struct ExecOutput {
    pub stdout: String,
    pub stderr: String,
    pub code: i32,
}

impl ExecOutput {
    pub fn success(&self) -> bool {
        self.code == 0
    }
}

/// Rappel d'avancement : une ligne de sortie, au fil de l'eau.
///
/// La borne `for<'a>` est indispensable : sans elle, la ligne emprunte la
/// sortie accumulée pour une durée unique et empêche de la rendre ensuite.
pub type LineSink<'s> = &'s (dyn for<'a> Fn(&'a str) + Send + Sync);

/// Accumulateur borné pour une sortie **suivie en direct**.
///
/// Une analyse de plusieurs millions de fichiers annonce chacun d'eux : tout
/// garder remplirait la mémoire du processus (le helper tourne en root) pour
/// des lignes que le verdict n'utilise pas. Sont donc écartées les lignes
/// d'avancement — « Scanning <fichier> » (`clamscan --verbose`) et
/// « <fichier>: OK » (`clamdscan --multiscan`) — et le reste est conservé
/// jusqu'à [`ScanOutput::MAX`] octets, au-delà desquels la sortie est
/// tronquée avec une ligne le signalant.
///
/// Le verdict, lui, ne dépend que des lignes « <fichier>: <signature>
/// FOUND » (voir [`crate::clamav::parse_scan`]) et des messages d'erreur :
/// tous deux sont conservés.
#[derive(Debug, Default, Clone)]
pub struct ScanOutput {
    text: String,
    truncated: bool,
}

impl ScanOutput {
    /// Taille maximale de sortie conservée, en octets.
    pub const MAX: usize = 1024 * 1024;

    /// Ajoute une ligne si elle peut porter un verdict.
    pub fn push(&mut self, line: &str) {
        let line = line.trim_end_matches(['\r', '\n']);
        if line.starts_with("Scanning ") || line.ends_with(": OK") {
            return;
        }
        if self.text.len() + line.len() + 1 > Self::MAX {
            if !self.truncated {
                self.truncated = true;
                self.text.push_str("sortie tronquée (limite atteinte)\n");
            }
            return;
        }
        self.text.push_str(line);
        self.text.push('\n');
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn into_string(self) -> String {
        self.text
    }
}

/// Un transport est capable d'exécuter des [`CommandSpec`] sur une cible.
#[async_trait]
pub trait Transport: Send + Sync {
    async fn exec(&self, spec: &CommandSpec) -> Result<ExecOutput, CoreError>;

    /// Exécute une commande en remontant sa sortie standard **au fil de
    /// l'eau**, ligne par ligne, à `sink`.
    ///
    /// Sert aux analyses ClamAV : `clamscan --verbose` et `clamdscan`
    /// annoncent chaque fichier, ce qui alimente l'affichage en direct. La
    /// sortie complète reste accumulée et renvoyée, si bien que le verdict
    /// ne dépend jamais du flux. Un transport qui ne sait pas suivre en
    /// direct retombe sur [`Transport::exec`] et rend les lignes d'un coup.
    async fn exec_stream(
        &self,
        spec: &CommandSpec,
        sink: LineSink<'_>,
    ) -> Result<ExecOutput, CoreError> {
        let out = self.exec(spec).await?;
        for line in out.stdout.lines() {
            sink(line);
        }
        Ok(out)
    }

    /// Libère la connexion (déconnexion SSH, fermeture socket…).
    async fn shutdown(&self) {}

    /// Description affichée dans la barre supérieure.
    fn describe(&self) -> String;

    /// La cible est-elle cette machine ? Les opérations de configuration
    /// système (politique Fail2Ban) y sont réservées : elles ne traversent
    /// jamais le réseau.
    fn is_local(&self) -> bool {
        false
    }
}

/// Exécute une spec et exige un code nul. En cas d'échec, le message système
/// est complété d'une piste actionnable quand la cause est identifiable.
pub async fn exec_checked(t: &dyn Transport, spec: &CommandSpec) -> Result<String, CoreError> {
    ensure_whitelisted(spec)?;
    let out = t.exec(spec).await?;
    if out.success() {
        return Ok(out.stdout);
    }
    let mut stderr = out.stderr.trim().to_string();
    if stderr.is_empty() {
        stderr = out.stdout.trim().to_string();
    }
    // Indices ergonomiques : les causes les plus fréquentes reçoivent une
    // explication en clair, la commande exacte restant dans le Journal.
    if stderr.contains("You need to be root") {
        stderr.push_str(
            "\n→ La cible exige les droits root : en SSH, activez « Exécuter via sudo » (avec le mot de passe sudo si nécessaire) ou connectez-vous en root.",
        );
    } else if stderr.contains("a password is required")
        || stderr.contains("sudo: no tty")
        || stderr.contains("no password was provided")
    {
        stderr.push_str(
            "\n→ Le sudo distant exige un mot de passe : renseignez « Mot de passe sudo » sur l'écran de connexion.",
        );
    } else if stderr.contains("could not be found") || stderr.contains("command not found") {
        stderr.push_str(
            "\n→ L'outil semble absent de la cible : vérifiez qu'ufw/fail2ban y sont installés.",
        );
    }
    Err(CoreError::CommandFailed {
        program: spec.program.name().to_string(),
        code: out.code,
        stderr,
    })
}

/// Comme [`exec_checked`] mais tolère un code non nul (sorties d'information).
pub async fn exec_lax(t: &dyn Transport, spec: &CommandSpec) -> Result<ExecOutput, CoreError> {
    ensure_whitelisted(spec)?;
    t.exec(spec).await
}

/// Comme [`exec_lax`], en suivant la sortie standard ligne par ligne.
pub async fn exec_lax_stream(
    t: &dyn Transport,
    spec: &CommandSpec,
    sink: LineSink<'_>,
) -> Result<ExecOutput, CoreError> {
    ensure_whitelisted(spec)?;
    t.exec_stream(spec, sink).await
}

#[cfg(test)]
mod tests {
    use super::*;

    /// L'avancement fichier par fichier n'entre pas dans la sortie conservée ;
    /// les lignes qui décident du verdict, elles, sont gardées.
    #[test]
    fn sortie_conservee_sans_avancement() {
        let mut acc = ScanOutput::default();
        acc.push("Scanning /tmp/a.txt");
        acc.push("/tmp/a.txt: OK");
        acc.push("/tmp/eicar.txt: Eicar-Test-Signature FOUND");
        acc.push("LibClamAV Warning: moteur indisponible");
        let texte = acc.into_string();
        assert!(!texte.contains("Scanning"), "avancement conservé : {texte}");
        assert!(!texte.contains(": OK"), "verdict OK conservé : {texte}");
        assert!(texte.contains("Eicar-Test-Signature FOUND"), "menace perdue");
        assert!(texte.contains("LibClamAV Warning"), "avertissement perdu");
    }

    /// Une analyse de plusieurs millions de fichiers ne remplit pas la
    /// mémoire : la sortie conservée est plafonnée et le dit.
    #[test]
    fn sortie_conservee_est_bornee() {
        let mut acc = ScanOutput::default();
        for i in 0..(ScanOutput::MAX / 8 + 10) {
            acc.push(&format!("/f/{i}: Virus Scolaire FOUND"));
        }
        let texte = acc.into_string();
        assert!(texte.len() <= ScanOutput::MAX + 64, "taille : {}", texte.len());
        assert!(texte.contains("tronquée"), "troncature non signalée");
    }

    /// Les analyses ClamAV disposent d'heures ; le reste reste borné court.
    #[test]
    fn delai_attente_par_commande() {
        assert_eq!(
            command_timeout(&Program::Clamscan),
            std::time::Duration::from_secs(4 * 3600)
        );
        assert_eq!(
            command_timeout(&Program::Clamdscan),
            std::time::Duration::from_secs(4 * 3600)
        );
        // Le scope qui encapsule une analyse garde le délai de l'analyse.
        assert_eq!(
            command_timeout(&Program::SystemdRun),
            std::time::Duration::from_secs(4 * 3600)
        );
        assert_eq!(command_timeout(&Program::Ufw), std::time::Duration::from_secs(60));
        assert_eq!(command_timeout(&Program::Systemctl), std::time::Duration::from_secs(60));
        // Entretien : les opérations longues ont un délai dédié, les mesures
        // restent bornées plus court.
        assert_eq!(command_timeout(&Program::AptGet), std::time::Duration::from_secs(900));
        assert_eq!(
            command_timeout(&Program::SystemdTmpfiles),
            std::time::Duration::from_secs(600)
        );
        assert_eq!(command_timeout(&Program::Docker), std::time::Duration::from_secs(600));
        assert_eq!(command_timeout(&Program::Du), std::time::Duration::from_secs(120));
        assert_eq!(command_timeout(&Program::Df), std::time::Duration::from_secs(60));
    }
}
