//! Nettoyage de la session utilisateur : corbeille et caches.
//!
//! Ces fichiers appartiennent à l'utilisateur : ils sont traités par le
//! processus d'interface — **jamais** par le helper root, qui laisserait des
//! fichiers appartenant à root dans une corbeille utilisateur. Le nettoyage
//! n'est donc proposé que lorsque la cible est cette machine.
//!
//! Aucun chemin ne vient de l'interface : la liste est construite à partir de
//! `$XDG_DATA_HOME` / `$XDG_CACHE_HOME` (ou `$HOME`), puis vérifiée :
//! * le répertoire racine doit se résoudre **dans** `$HOME` (un `~/.cache`
//!   transformé en lien vers `/` est refusé) ;
//! * une cible qui est elle-même un lien symbolique est ignorée ;
//! * les entrées sont supprimées selon `symlink_metadata` : un lien n'est
//!   jamais suivi, seul le lien est retiré.

use std::io;
use std::path::{Path, PathBuf};

/// Tâches locales (sans privilèges, hors liste blanche de commandes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalTask {
    Trash,
    Caches,
}

impl LocalTask {
    /// Libellé pour le Journal (action locale, sans commande système).
    pub fn describe(self) -> &'static str {
        match self {
            LocalTask::Trash => "Entretien : corbeille",
            LocalTask::Caches => "Entretien : caches utilisateur",
        }
    }
}

/// Occupation mesurée de la session utilisateur.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LocalSizes {
    pub trash_bytes: u64,
    pub cache_bytes: u64,
}

/// Résultat d'un nettoyage local.
#[derive(Debug, Clone, Default)]
pub struct LocalReport {
    pub freed_bytes: u64,
    pub removed: usize,
    pub errors: Vec<String>,
}

/// Emplacements de la session utilisateur, résolus une fois depuis
/// l'environnement (XDG). Les tests les construisent explicitement : aucune
/// variable globale n'est modifiée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalPaths {
    /// `$XDG_DATA_HOME/Trash` (spécification XDG Desktop Trash).
    pub trash_root: PathBuf,
    /// `$XDG_CACHE_HOME`.
    pub cache_root: PathBuf,
}

impl LocalPaths {
    pub fn detect(home: &Path) -> LocalPaths {
        let data = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local").join("share"));
        let cache = std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".cache"));
        LocalPaths {
            trash_root: data.join("Trash"),
            cache_root: cache,
        }
    }

    /// Corbeille : contenu de `files/`, `info/`, `expunged/`.
    pub fn trash_targets(&self) -> Vec<PathBuf> {
        ["files", "info", "expunged"]
            .iter()
            .map(|n| self.trash_root.join(n))
            .collect()
    }

    /// Caches régénérables (voir [`CACHE_NAMES`]).
    pub fn cache_targets(&self) -> Vec<PathBuf> {
        CACHE_NAMES
            .iter()
            .map(|n| self.cache_root.join(n))
            .collect()
    }

    pub fn targets(&self, task: LocalTask) -> Vec<PathBuf> {
        match task {
            LocalTask::Trash => self.trash_targets(),
            LocalTask::Caches => self.cache_targets(),
        }
    }
}

/// Noms des caches retirés, sous `$XDG_CACHE_HOME`.
pub const CACHE_NAMES: &[&str] = &[
    "thumbnails",
    "fontconfig",
    "mesa_shader_cache",
    "gstreamer-1.0",
    "pip",
];

/// `$HOME` absolu et existant.
pub fn home_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    if !home.is_absolute() || !home.is_dir() {
        return None;
    }
    Some(home)
}

/// Une cible est-elle sûre ? Elle doit se résoudre dans `$HOME`, exister, ne
/// pas être `$HOME` lui-même et ne pas être un lien symbolique.
fn safe_target(path: &Path, home: &Path) -> bool {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return false;
    };
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return false;
    }
    let (Ok(real), Ok(real_home)) = (path.canonicalize(), home.canonicalize()) else {
        return false;
    };
    real != real_home && real.starts_with(&real_home)
}

/// Taille cumulée d'une arborescence, sans suivre les liens symboliques.
/// Les erreurs d'accès sont ignorées (un cache partiel reste mesurable).
pub fn dir_size(path: &Path) -> u64 {
    let mut total = 0u64;
    let mut stack = vec![path.to_path_buf()];
    let mut guard = 0usize;
    while let Some(dir) = stack.pop() {
        guard += 1;
        // Garde-fou : arborescence anormalement profonde ou cyclique.
        if guard > 200_000 {
            break;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            // `symlink_metadata` : un lien est compté pour sa propre taille et
            // n'est jamais suivi (mesure strictement limitée à la cible).
            let Ok(meta) = std::fs::symlink_metadata(entry.path()) else {
                continue;
            };
            if meta.is_dir() {
                stack.push(entry.path());
            } else {
                total = total.saturating_add(meta.len());
            }
        }
    }
    total
}

/// Mesure la corbeille et les caches. Ne modifie rien.
pub fn measure(paths: &LocalPaths, home: &Path) -> LocalSizes {
    let trash = paths
        .trash_targets()
        .iter()
        .filter(|p| safe_target(p, home))
        .map(|p| dir_size(p))
        .sum();
    let caches = paths
        .cache_targets()
        .iter()
        .filter(|p| safe_target(p, home))
        .map(|p| dir_size(p))
        .sum();
    LocalSizes {
        trash_bytes: trash,
        cache_bytes: caches,
    }
}

/// Retire une entrée sans jamais suivre un lien symbolique.
fn remove_entry(path: &Path) -> io::Result<()> {
    let meta = std::fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() || meta.is_file() {
        std::fs::remove_file(path)
    } else if meta.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        Ok(())
    }
}

/// Nettoie le contenu des cibles d'une tâche locale.
///
/// Les cibles sont filtrées par [`safe_target`] : toute cible douteuse est
/// ignorée et signalée. Les dossiers cibles sont conservés.
pub fn clean(paths: &LocalPaths, home: &Path, task: LocalTask) -> LocalReport {
    let mut report = LocalReport::default();
    let mut skipped = 0usize;
    for target in paths.targets(task) {
        if !safe_target(&target, home) {
            // Absent : rien à faire (cas normal). Présent mais douteux :
            // signalé, rien n'est touché.
            if target.exists() {
                skipped += 1;
                report
                    .errors
                    .push(format!("cible ignorée (hors session) : {}", target.display()));
            }
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&target) else {
            report
                .errors
                .push(format!("lecture impossible : {}", target.display()));
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let bytes = match std::fs::symlink_metadata(&path) {
                Ok(meta) if meta.is_dir() && !meta.file_type().is_symlink() => dir_size(&path),
                Ok(meta) => meta.len(),
                Err(_) => 0,
            };
            match remove_entry(&path) {
                Ok(()) => {
                    report.freed_bytes = report.freed_bytes.saturating_add(bytes);
                    report.removed += 1;
                }
                Err(e) => report
                    .errors
                    .push(format!("{} : {e}", path.display())),
            }
        }
    }
    if skipped > 0 {
        report
            .errors
            .push(format!("{skipped} cible(s) ignorée(s) par sécurité"));
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    struct TempHome(PathBuf);

    impl TempHome {
        fn new(tag: &str) -> TempHome {
            let dir = std::env::temp_dir().join(format!(
                "bastion-maint-{}-{tag}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0)
            ));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            TempHome(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempHome {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Emplacements explicites : les tests ne dépendent pas des variables XDG
    /// du processus (qui peuvent être définies par la session de l'utilisateur).
    fn paths(home: &Path) -> LocalPaths {
        LocalPaths {
            trash_root: home.join(".local/share/Trash"),
            cache_root: home.join(".cache"),
        }
    }

    fn write(path: &Path, bytes: usize) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, vec![b'x'; bytes]).unwrap();
    }

    #[test]
    fn mesure_et_nettoyage_de_la_corbeille() {
        let h = TempHome::new("trash");
        let home = h.path();
        // Corbeille : un fichier de 100 o, un sous-dossier de 2 × 50 o,
        // un fichier de métadonnées.
        write(&home.join(".local/share/Trash/files/a.txt"), 100);
        write(&home.join(".local/share/Trash/files/dir/b.bin"), 50);
        write(&home.join(".local/share/Trash/files/dir/c.bin"), 50);
        write(&home.join(".local/share/Trash/info/a.txt.trashinfo"), 20);

        let sizes = measure(&paths(home), home);
        assert_eq!(sizes.trash_bytes, 220, "mesure de la corbeille");

        let report = clean(&paths(home), home, LocalTask::Trash);
        assert_eq!(report.removed, 3, "trois entrées retirées");
        assert_eq!(report.freed_bytes, 220);
        assert!(report.errors.is_empty(), "erreurs : {:?}", report.errors);
        // Les dossiers de la corbeille subsistent, vides.
        assert!(home.join(".local/share/Trash/files").is_dir());
        assert_eq!(
            std::fs::read_dir(home.join(".local/share/Trash/files"))
                .unwrap()
                .count(),
            0
        );
        // Idempotent : un second passage ne trouve plus rien.
        let again = clean(&paths(home), home, LocalTask::Trash);
        assert_eq!(again.removed, 0);
        assert_eq!(again.freed_bytes, 0);
    }

    #[test]
    fn les_liens_symboliques_ne_sont_pas_suivis() {
        let h = TempHome::new("symlink");
        let home = h.path();
        let outside = home.join("ailleurs");
        write(&outside.join("precieux.txt"), 4096);
        std::fs::create_dir_all(home.join(".cache/thumbnails")).unwrap();
        // Un lien dans le cache vers un dossier hors du cache.
        symlink(&outside, home.join(".cache/thumbnails/lien")).unwrap();
        // Un lien vers un fichier hors du cache.
        symlink(
            outside.join("precieux.txt"),
            home.join(".cache/thumbnails/fichier"),
        )
        .unwrap();

        // La mesure ne suit pas les liens : seuls les liens eux-mêmes sont
        // comptés (quelques dizaines d'octets), pas le fichier externe de
        // 4 Kio ni le dossier externe.
        let measured = measure(&paths(home), home).cache_bytes;
        assert!(
            measured < 512,
            "les cibles des liens ne doivent pas être mesurées : {measured} octets"
        );

        let report = clean(&paths(home), home, LocalTask::Caches);
        assert_eq!(report.removed, 2, "les deux liens sont retirés");
        // La cible reste intacte.
        assert!(outside.join("precieux.txt").is_file());
        assert_eq!(
            std::fs::read(outside.join("precieux.txt")).unwrap().len(),
            4096
        );
        assert!(!home.join(".cache/thumbnails/lien").exists());
    }

    #[test]
    fn cible_elle_meme_lien_symbolique_est_ignoree() {
        let h = TempHome::new("cache-link");
        let home = h.path();
        let outside = home.join("hors-cache");
        write(&outside.join("garde.txt"), 10);
        std::fs::create_dir_all(home.join(".cache")).unwrap();
        // ~/.cache/thumbnails est un lien vers un dossier utilisateur.
        symlink(&outside, home.join(".cache/thumbnails")).unwrap();

        assert_eq!(measure(&paths(home), home).cache_bytes, 0, "aucune mesure d'une cible liée");
        let report = clean(&paths(home), home, LocalTask::Caches);
        assert_eq!(report.removed, 0);
        assert_eq!(report.freed_bytes, 0);
        assert!(outside.join("garde.txt").is_file(), "fichier préservé");
        assert!(!report.errors.is_empty(), "la cible est signalée");
    }

    #[test]
    fn les_caches_ne_touchent_pas_bastion_ni_les_navigateurs() {
        let h = TempHome::new("caches");
        let home = h.path();
        for d in [
            ".cache/thumbnails",
            ".cache/fontconfig",
            ".cache/mesa_shader_cache",
            ".cache/gstreamer-1.0",
            ".cache/pip",
        ] {
            write(&home.join(d).join("x.bin"), 16);
        }
        // Hors liste : doivent survivre.
        write(&home.join(".cache/bastion/helper"), 64);
        write(&home.join(".cache/mozilla/profil/cache2/entry"), 64);
        write(&home.join(".config/app/conf"), 32);

        let sizes = measure(&paths(home), home);
        assert_eq!(sizes.cache_bytes, 5 * 16);
        let report = clean(&paths(home), home, LocalTask::Caches);
        assert_eq!(report.removed, 5);
        assert_eq!(report.freed_bytes, 80);
        assert!(home.join(".cache/bastion/helper").is_file());
        assert!(home.join(".cache/mozilla/profil/cache2/entry").is_file());
        assert!(home.join(".config/app/conf").is_file());
    }

    #[test]
    fn chemins_derives_de_home_et_xdg() {
        let home = Path::new("/home/test");
        let p = LocalPaths {
            trash_root: home.join(".local/share/Trash"),
            cache_root: home.join(".cache"),
        };
        assert!(p.trash_targets()[0].ends_with("Trash/files"));
        assert!(p.cache_targets().iter().all(|c| c.starts_with(&p.cache_root)));
        assert!(!p
            .cache_targets()
            .iter()
            .any(|c| c.to_string_lossy().contains("bastion")));
        // Cinq caches exactement, tous régénérables.
        assert_eq!(p.cache_targets().len(), CACHE_NAMES.len());
    }
}
