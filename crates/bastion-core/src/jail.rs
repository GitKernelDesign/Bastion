//! Politique Fail2Ban par défaut de Bastion pour un poste de travail.
//!
//! Le fichier déposé sur la cible est **figé dans le cœur** : aucune valeur ne
//! vient de l'interface, aucun chemin n'est calculé à l'exécution. C'est ce qui
//! permet d'offrir une écriture de fichier privilégiée sans ouvrir la moindre
//! surface d'injection : le seul effet possible est « écrire *ce* contenu à
//! *cet* emplacement ».
//!
//! Choix de la politique (ordinateur à usage quotidien) :
//!
//! - la menace dominante est la force brute SSH ;
//! - quatre essais ratés en dix minutes séparent nettement un utilisateur qui
//!   se trompe d'un robot qui essaie des dictionnaires ;
//! - une heure de bannissement décourage sans punir durablement quelqu'un qui
//!   s'est trompé (et Bastion sait débannir en un clic) ;
//! - la récidive double la durée à chaque nouvelle série, jusqu'à une semaine :
//!   l'escalade remplace un second service (jail `recidive`) et sa dépendance
//!   à un fichier de journal ;
//! - la machine elle-même n'est jamais bannie.
//!
//! Précédence : le fichier est un `.conf` de `jail.d`, donc chargé **avant**
//! `jail.local`. Une personnalisation explicite de l'administrateur reste donc
//! prioritaire — Bastion pose des valeurs par défaut, il n'écrase personne.

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

/// Répertoire d'installation de Fail2Ban (doit exister pour agir).
pub const F2B_DIR: &str = "/etc/fail2ban";

/// Fichier de politique déposé par Bastion (unique chemin autorisé).
pub const JAIL_PATH: &str = "/etc/fail2ban/jail.d/50-bastion.conf";

/// Prison protégée par la politique.
pub const JAIL_SSHD: &str = "sshd";

/// Bannissement de base (secondes).
pub const BANTIME_SECS: u64 = 3600;
/// Fenêtre d'observation (secondes).
pub const FINDTIME_SECS: u64 = 600;
/// Essais ratés tolérés dans la fenêtre.
pub const MAXRETRY: u64 = 4;

/// Contenu exact déposé sur la cible.
pub const JAIL_CONTENT: &str = "\
# Bastion - politique Fail2Ban par defaut pour un poste de travail.
# Fichier ecrit par Bastion : ne pas modifier a la main.
# Charge avant jail.local : toute personnalisation de l'administrateur
# reste prioritaire.

[DEFAULT]
# Quatre essais rates en dix minutes : un usage quotidien se trompe
# rarement quatre fois de suite, un robot d'attaque beaucoup plus vite.
maxretry = 4
findtime = 10m
# Une heure de bannissement decourage sans bloquer durablement.
bantime = 1h
# Recidive : la duree double a chaque nouvelle serie de tentatives,
# jusqu'a une semaine.
bantime.increment = true
bantime.maxtime = 1w
# Ne jamais bannir la machine elle-meme.
ignoreip = 127.0.0.1/8 ::1

[sshd]
enabled = true
";

/// Écrit le fichier de politique, ou explique pourquoi c'est impossible.
///
/// Refus explicites : Fail2Ban absent (le répertoire n'existe pas), écriture
/// partielle (temporaire puis `rename` atomique), chemin existant qui serait un
/// lien symbolique (il est remplacé, jamais suivi).
pub fn write() -> Result<(), String> {
    let dir = Path::new(F2B_DIR);
    if !dir.is_dir() {
        return Err(format!(
            "Fail2Ban n'est pas installé sur cette machine ({F2B_DIR} absent)"
        ));
    }
    let jail_dir = Path::new(JAIL_PATH)
        .parent()
        .ok_or_else(|| "chemin de politique invalide".to_string())?;
    std::fs::create_dir_all(jail_dir)
        .map_err(|e| format!("création de {} : {e}", jail_dir.display()))?;

    // Temporaire dans le même répertoire : le rename final est atomique et
    // remplace un éventuel lien symbolique au lieu de le suivre.
    let tmp = jail_dir.join(".50-bastion.conf.tmp");
    let _ = std::fs::remove_file(&tmp);
    {
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .map_err(|e| format!("écriture de {} : {e}", tmp.display()))?;
        f.write_all(JAIL_CONTENT.as_bytes())
            .map_err(|e| format!("écriture de {} : {e}", tmp.display()))?;
        f.sync_all()
            .map_err(|e| format!("synchronisation de {} : {e}", tmp.display()))?;
    }
    std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o644))
        .map_err(|e| format!("permissions de {} : {e}", tmp.display()))?;
    std::fs::rename(&tmp, JAIL_PATH).map_err(|e| format!("installation de {JAIL_PATH} : {e}"))?;
    Ok(())
}

/// Valeurs effectives d'une prison, telles que `fail2ban-client get` les rend.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PolicyValues {
    pub bantime: Option<u64>,
    pub findtime: Option<u64>,
    pub maxretry: Option<u64>,
}

impl PolicyValues {
    /// La politique recommandée est-elle celle qui s'applique réellement ?
    pub fn conforms(&self) -> bool {
        self.conforms_to(BANTIME_SECS, FINDTIME_SECS, MAXRETRY)
    }

    pub fn conforms_to(&self, bantime: u64, findtime: u64, maxretry: u64) -> bool {
        self.bantime == Some(bantime) && self.findtime == Some(findtime) && self.maxretry == Some(maxretry)
    }

    /// Toutes les valeurs sont-elles connues ?
    pub fn complete(&self) -> bool {
        self.bantime.is_some() && self.findtime.is_some() && self.maxretry.is_some()
    }
}

/// Interprète une durée Fail2Ban : entier en secondes, ou suffixe `y mo w d h
/// m s` (« 1h », « 10m », « 1w »). `None` si la valeur n'est pas reconnue.
pub fn parse_seconds(raw: &str) -> Option<u64> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    if let Ok(n) = s.parse::<u64>() {
        return Some(n);
    }
    // Un seul suffixe, préfixé d'un entier non signé. La découpe se fait sur
    // une frontière de caractère : une entrée non ASCII (« 1é ») ne doit pas
    // faire paniquer le parseur.
    let (idx, unit) = s.char_indices().last()?;
    let num = &s[..idx];
    let n: u64 = num.trim().parse().ok()?;
    let mult = match unit.to_ascii_lowercase() {
        's' => 1,
        'm' => 60,
        'h' => 3600,
        'd' => 86_400,
        'w' => 604_800,
        'y' => 31_536_000,
        _ => return None,
    };
    n.checked_mul(mult)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Une durée non ASCII ne doit pas faire paniquer le parseur.
    #[test]
    fn duree_supportee_meme_non_ascii() {
        assert_eq!(parse_seconds("1h"), Some(3600));
        assert_eq!(parse_seconds(" 30m "), Some(1800));
        assert_eq!(parse_seconds("1é"), None);
        assert_eq!(parse_seconds("é"), None);
        assert_eq!(parse_seconds("h"), None);
        // Espaces tolérés entre le nombre et l'unité (comportement existant).
        assert_eq!(parse_seconds("1 h"), Some(3600));
        assert_eq!(parse_seconds(""), None);
        assert_eq!(parse_seconds("999999999999999999999y"), None);
    }

    #[test]
    fn contenu_fige_et_coherent() {
        // Les valeurs annoncées par l'interface sont celles du fichier.
        assert!(JAIL_CONTENT.contains("maxretry = 4"));
        assert!(JAIL_CONTENT.contains("findtime = 10m"));
        assert!(JAIL_CONTENT.contains("bantime = 1h"));
        assert!(JAIL_CONTENT.contains("bantime.increment = true"));
        assert!(JAIL_CONTENT.contains("bantime.maxtime = 1w"));
        assert!(JAIL_CONTENT.contains("ignoreip = 127.0.0.1/8 ::1"));
        assert!(JAIL_CONTENT.contains("[sshd]"));
        assert!(JAIL_CONTENT.contains("enabled = true"));
        // Aucune interpolation, aucune variable.
        assert!(!JAIL_CONTENT.contains('{') && !JAIL_CONTENT.contains('$'));
        // Chemin sous /etc/fail2ban, en .conf (chargé avant jail.local).
        assert!(JAIL_PATH.starts_with(F2B_DIR));
        assert!(JAIL_PATH.ends_with(".conf"));
    }

    #[test]
    fn conformite_des_valeurs() {
        let ok = PolicyValues {
            bantime: Some(3600),
            findtime: Some(600),
            maxretry: Some(4),
        };
        assert!(ok.conforms() && ok.complete());
        assert!(!ok.conforms_to(7200, 600, 4));

        let defaut_debian = PolicyValues {
            bantime: Some(600),
            findtime: Some(600),
            maxretry: Some(5),
        };
        assert!(!defaut_debian.conforms());
        assert!(defaut_debian.complete());

        let inconnu = PolicyValues::default();
        assert!(!inconnu.conforms());
        assert!(!inconnu.complete());
    }

    #[test]
    fn durees_fail2ban() {
        assert_eq!(parse_seconds("3600"), Some(3600));
        assert_eq!(parse_seconds(" 600 "), Some(600));
        assert_eq!(parse_seconds("1h"), Some(3600));
        assert_eq!(parse_seconds("10m"), Some(600));
        assert_eq!(parse_seconds("1w"), Some(604_800));
        assert_eq!(parse_seconds("1d"), Some(86_400));
        assert_eq!(
            parse_seconds("1M"),
            Some(60),
            "suffixe insensible à la casse"
        );
        assert_eq!(parse_seconds(""), None);
        assert_eq!(parse_seconds("h"), None);
        assert_eq!(parse_seconds("-1h"), None);
        assert_eq!(parse_seconds("abc"), None);
    }

    #[test]
    fn ecriture_refusee_si_fail2ban_absent() {
        // Sur une machine sans Fail2Ban, l'écriture refuse sans rien créer.
        if !Path::new(F2B_DIR).is_dir() {
            let err = write().unwrap_err();
            assert!(err.contains("n'est pas installé"), "message : {err}");
            assert!(!Path::new(JAIL_PATH).exists());
        }
    }
}
