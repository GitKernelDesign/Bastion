//! Worker : thread dédié au runtime asynchrone et à la connexion courante.
//! L'interface ne bloque jamais — elle envoie des jobs et collecte des
//! événements. Chaque commande exécutée est journalisée (transparence totale).

use async_trait::async_trait;
use bastion_core::model::ScanProgress;
use bastion_core::op::{run_op, run_op_with, Op, OpResult};
use bastion_core::local::LocalRoot;
use bastion_core::ssh::{ConnectOutcome, SshParams, SshTransport};
use crate::maintenance_local::{self, LocalPaths, LocalReport, LocalSizes, LocalTask};
use bastion_core::{
    CoreError, ExecOutput, Transport,
    helper::{HelperTransport, socket_path_for, spawn_and_connect},
};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// Travail demandé par l'interface.
pub enum Job {
    ConnectLocal { app_exe: PathBuf },
    ConnectSsh { params: SshParams },
    Disconnect,
    Op { id: u64, op: Op },
    /// Détection locale (sans droits) des outils : versions ufw/fail2ban.
    ProbeLocalTools,
    /// Sélecteur de dossier natif (portail xdg) pour l'analyse ClamAV.
    PickFolder,
    /// Mesure de la corbeille et des caches de la session (sans privilèges).
    MaintLocalSizes,
    /// Nettoyage de la corbeille ou des caches de la session.
    MaintLocalClean { task: LocalTask },
}

/// Entrée de journal (une commande exécutée).
#[derive(Debug, Clone)]
pub struct LogEntry {
    pub at: SystemTime,
    pub command: String,
    pub ok: bool,
    pub code: i32,
    /// Extrait d'erreur (queue de stderr) pour l'affichage.
    pub detail: String,
}

/// Événements remontés à l'interface.
#[derive(Debug)]
pub enum Event {
    Connected { desc: String },
    ConnectFailed { reason: String },
    HostKeyUnknown { fingerprint: String },
    HostKeyChanged { old: String, new: String },
    Disconnected { reason: String },
    OpDone { id: u64, result: Result<OpResult, CoreError> },
    /// Avancement d'une analyse ClamAV (fichier en cours, compteurs).
    ScanProgress { id: u64, progress: ScanProgress },
    Log(LogEntry),
    ProbeLocalTools { ufw: Option<String>, fail2ban: Option<String> },
    /// Dossier choisi via le sélecteur natif (None si annulé).
    FolderPicked(Option<String>),
    /// Occupation mesurée de la corbeille et des caches.
    MaintLocalSizes(LocalSizes),
    /// Fin d'un nettoyage de session (`Err` : échec global, par exemple
    /// dossier personnel introuvable).
    MaintLocalClean {
        task: LocalTask,
        result: Result<LocalReport, String>,
    },
}

/// Handle côté interface : envoi non bloquant, réception par sondage.
pub struct WorkerHandle {
    tx: std::sync::mpsc::Sender<Job>,
    rx: std::sync::mpsc::Receiver<Event>,
}

impl WorkerHandle {
    pub fn spawn() -> WorkerHandle {
        let (tx_jobs, rx_jobs) = std::sync::mpsc::channel::<Job>();
        let (tx_ev, rx_ev) = std::sync::mpsc::channel::<Event>();
        std::thread::Builder::new()
            .name("bastion-worker".into())
            .spawn(move || worker_main(rx_jobs, tx_ev))
            .expect("thread worker");
        WorkerHandle { tx: tx_jobs, rx: rx_ev }
    }

    /// Worker sans thread : les jobs sont ignorés et aucun événement n'arrive.
    /// Utilisé par les captures hors écran (tests), pour ne lancer aucune
    /// commande système.
    #[cfg(test)]
    pub fn inert() -> WorkerHandle {
        let (tx_jobs, rx_jobs) = std::sync::mpsc::channel::<Job>();
        std::mem::forget(rx_jobs);
        let (_tx_ev, rx_ev) = std::sync::mpsc::channel::<Event>();
        WorkerHandle { tx: tx_jobs, rx: rx_ev }
    }

    pub fn send(&self, job: Job) {
        let _ = self.tx.send(job);
    }

    /// Vide la file d'événements (appelé à chaque frame).
    pub fn poll(&self) -> Vec<Event> {
        let mut out = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            out.push(ev);
        }
        out
    }
}

/// Transport décorateur : journalise chaque commande.
struct LoggingTransport {
    inner: Arc<dyn Transport>,
    tx: std::sync::mpsc::Sender<Event>,
}

/// Persiste chaque commande exécutée dans ~/.config/bastion/journal.log
/// (rotation à ~2 Mo) : le journal reste consultable après fermeture,
/// ce qui rend les erreurs diagnostiquables a posteriori.
pub(crate) fn journal_persist(entry: &LogEntry) {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    static PATH: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    let path = PATH.get_or_init(|| {
        use std::os::unix::fs::PermissionsExt;
        let dir = crate::config::AppConfig::config_dir();
        std::fs::create_dir_all(&dir).ok()?;
        // Le journal garde l'historique des commandes (IP bannies, commentaires
        // de règles) : dossier et fichier fermés à tout autre compte, même si
        // la configuration n'a pas encore été enregistrée.
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
        Some(dir.join("journal.log"))
    });
    let Some(path) = path else { return };
    // Rotation simple.
    if let Ok(meta) = std::fs::metadata(path) {
        if meta.len() > 2 * 1024 * 1024 {
            let _ = std::fs::rename(path, path.with_extension("log.1"));
        }
    }
    let ts = entry
        .at
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let line = format!(
        "{}\t{}\tcode={}\t{}\t{}\n",
        ts,
        if entry.ok { "OK" } else { "ERR" },
        entry.code,
        entry.command,
        entry.detail.replace(['\n', '\t'], " "),
    );
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path)
    {
        let _ = f.write_all(line.as_bytes());
    }
}

#[async_trait]
impl Transport for LoggingTransport {
    async fn exec(&self, spec: &bastion_core::exec::CommandSpec) -> Result<ExecOutput, CoreError> {
        let res = self.inner.exec(spec).await;
        journal(&self.tx, spec, &res);
        res
    }

    async fn exec_stream(
        &self,
        spec: &bastion_core::exec::CommandSpec,
        sink: bastion_core::transport::LineSink<'_>,
    ) -> Result<ExecOutput, CoreError> {
        let res = self.inner.exec_stream(spec, sink).await;
        journal(&self.tx, spec, &res);
        res
    }

    async fn shutdown(&self) {
        self.inner.shutdown().await;
    }

    fn describe(&self) -> String {
        self.inner.describe()
    }
}

/// Journalise une commande exécutée : une entrée par commande, quel que
/// soit le canal (direct ou en flux).
fn journal(
    tx: &std::sync::mpsc::Sender<Event>,
    spec: &bastion_core::exec::CommandSpec,
    res: &Result<ExecOutput, CoreError>,
) {
    let entry = match res {
        Ok(o) => LogEntry {
            at: SystemTime::now(),
            command: spec.display(),
            ok: o.success(),
            code: o.code,
            detail: tail(&o.stderr, 300),
        },
        Err(e) => LogEntry {
            at: SystemTime::now(),
            command: spec.display(),
            ok: false,
            code: -1,
            detail: tail(&e.to_string(), 300),
        },
    };
    journal_persist(&entry);
    let _ = tx.send(Event::Log(entry));
}

fn tail(s: &str, max: usize) -> String {
    let t = s.trim();
    if t.chars().count() <= max {
        t.to_string()
    } else {
        let cut: String = t.chars().skip(t.chars().count() - max).collect();
        format!("…{cut}")
    }
}

type SharedTransport = Arc<tokio::sync::RwLock<Option<Arc<LoggingTransport>>>>;

fn worker_main(rx_jobs: std::sync::mpsc::Receiver<Job>, tx_ev: std::sync::mpsc::Sender<Event>) {
    let rt = match tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(_) => return,
    };
    let transport: SharedTransport = Arc::new(tokio::sync::RwLock::new(None));

    // Boucle bloquante sur les jobs ; chaque job tourne dans le runtime.
    while let Ok(job) = rx_jobs.recv() {
        let t = transport.clone();
        let tx = tx_ev.clone();
        rt.spawn(async move {
            handle_job(t, tx, job).await;
        });
    }
}

async fn handle_job(transport: SharedTransport, tx: std::sync::mpsc::Sender<Event>, job: Job) {
    match job {
        Job::ConnectLocal { app_exe } => {
            let res = connect_local(&app_exe).await;
            finish_connect(transport, tx, res.map(|t| ("Local".to_string(), t))).await;
        }
        Job::ConnectSsh { params } => {
            let host = params.host.clone();
            match SshTransport::connect(params).await {
                Ok(ConnectOutcome::Connected(t)) => {
                    finish_connect(
                        transport,
                        tx,
                        Ok((format!("SSH {host}"), t as Box<dyn Transport>)),
                    )
                    .await;
                }
                Ok(ConnectOutcome::HostKeyUnknown { fingerprint }) => {
                    let _ = tx.send(Event::HostKeyUnknown { fingerprint });
                }
                Ok(ConnectOutcome::HostKeyChanged { old, new }) => {
                    let _ = tx.send(Event::HostKeyChanged { old, new });
                }
                Err(e) => {
                    let _ = tx.send(Event::ConnectFailed {
                        reason: e.to_string(),
                    });
                }
            }
        }
        Job::Disconnect => {
            let mut guard = transport.write().await;
            if let Some(t) = guard.take() {
                t.shutdown().await;
            }
            drop(guard);
            let _ = tx.send(Event::Disconnected {
                reason: "Déconnexion demandée".into(),
            });
        }
        Job::Op { id, op } => {
            let current = {
                let guard = transport.read().await;
                guard.clone()
            };
            let Some(t) = current else {
                let _ = tx.send(Event::OpDone {
                    id,
                    result: Err(CoreError::NotConnected),
                });
                return;
            };
            let res = if matches!(op, Op::ClamScan { .. }) {
                let sink = progress_sink(tx.clone(), id);
                run_op_with(t.as_ref() as &dyn Transport, &op, Some(&sink)).await
            } else {
                run_op(t.as_ref() as &dyn Transport, &op).await
            };
            if let Err(e) = &res {
                if e.is_connection_loss() {
                    let mut guard = transport.write().await;
                    let _ = guard.take();
                    drop(guard);
                    let _ = tx.send(Event::Disconnected {
                        reason: e.to_string(),
                    });
                }
            }
            let _ = tx.send(Event::OpDone { id, result: res });
        }
        Job::PickFolder => {
            // Sélecteur natif hors du fil d'interface ; la boîte de dialogue
            // bloque ce fil de travail tant qu'elle est ouverte.
            let picked = tokio::task::spawn_blocking(|| {
                rfd::FileDialog::new()
                    .set_title("ClamAV")
                    .pick_folder()
                    .map(|p| p.to_string_lossy().to_string())
            })
            .await
            .unwrap_or(None);
            let _ = tx.send(Event::FolderPicked(picked));
        }
        Job::MaintLocalSizes => {
            // Hors du fil d'interface : la mesure parcourt des arborescences.
            let sizes = tokio::task::spawn_blocking(|| {
                maintenance_local::home_dir()
                    .map(|home| {
                        maintenance_local::measure(&LocalPaths::detect(&home), &home)
                    })
                    .unwrap_or_default()
            })
            .await
            .unwrap_or_default();
            let _ = tx.send(Event::MaintLocalSizes(sizes));
        }
        Job::MaintLocalClean { task } => {
            let result = tokio::task::spawn_blocking(move || {
                let home = maintenance_local::home_dir()
                    .ok_or_else(|| "dossier personnel introuvable".to_string())?;
                let paths = LocalPaths::detect(&home);
                Ok::<LocalReport, String>(maintenance_local::clean(&paths, &home, task))
            })
            .await
            .map_err(|e| format!("nettoyage interrompu : {e}"))
            .and_then(|r| r);
            let _ = tx.send(Event::MaintLocalClean { task, result });
        }
        Job::ProbeLocalTools => {
            let ufw = probe_version(Path::new("/usr/sbin/ufw")).await;
            let f2b = probe_version(Path::new("/usr/bin/fail2ban-client")).await;
            let _ = tx.send(Event::ProbeLocalTools { ufw, fail2ban: f2b });
        }
    }
}

/// Cadence maximale des nouvelles d'avancement : une analyse peut annoncer
/// des milliers de fichiers par seconde, l'interface n'en montre qu'un.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(120);

/// Rappel d'avancement : agrège les lignes de l'outil et n'émet qu'à
/// cadence raisonnable (ou immédiatement sur une menace).
fn progress_sink(
    tx: std::sync::mpsc::Sender<Event>,
    id: u64,
) -> impl Fn(&str) + Send + Sync {
    let state = std::sync::Mutex::new((ScanProgress::default(), std::time::Instant::now()));
    move |line: &str| {
        let Ok(mut guard) = state.lock() else { return };
        let (progress, last) = &mut *guard;
        if !progress.push_line(line) {
            return;
        }
        let threat = line.trim_end().ends_with("FOUND");
        if threat || last.elapsed() >= PROGRESS_INTERVAL {
            *last = std::time::Instant::now();
            let snapshot = progress.clone();
            let _ = tx.send(Event::ScanProgress { id, progress: snapshot });
        }
    }
}

async fn probe_version(path: &Path) -> Option<String> {
    let out = tokio::time::timeout(
        Duration::from_secs(5),
        tokio::process::Command::new(path)
            .arg("--version")
            .output(),
    )
    .await
    .ok()?
    .ok()?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.lines().next().map(|l| l.trim().to_string())
}

async fn connect_local(app_exe: &Path) -> Result<Box<dyn Transport>, CoreError> {
    let uid = nix_euid();
    if uid == 0 {
        Ok(Box::new(LocalRoot))
    } else {
        let socket = socket_path_for(uid);
        let t = spawn_and_connect(app_exe, &socket, Duration::from_secs(90)).await?;
        Ok(Box::new(t))
    }
}

fn nix_euid() -> u32 {
    // Évite une dépendance directe : lit l'uid effectif via /proc.
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines().find_map(|l| {
                l.strip_prefix("Uid:")
                    .map(|rest| rest.split_whitespace().next().unwrap_or("0").to_string())
            })
        })
        .and_then(|u| u.parse().ok())
        .unwrap_or_else(|| std::env::var("PKEXEC_UID").ok().and_then(|s| s.parse().ok()).unwrap_or(0))
}

async fn finish_connect(
    transport: SharedTransport,
    tx: std::sync::mpsc::Sender<Event>,
    res: Result<(String, Box<dyn Transport>), CoreError>,
) {
    match res {
        Ok((_label, t)) => {
            let logging = LoggingTransport {
                inner: Arc::from(t),
                tx: tx.clone(),
            };
            let desc = logging.describe();
            *transport.write().await = Some(Arc::new(logging));
            let _ = tx.send(Event::Connected { desc });
        }
        Err(e) => {
            let _ = tx.send(Event::ConnectFailed {
                reason: e.to_string(),
            });
        }
    }
}

/// Connexion directe au helper déjà démarré (sans re-pkexec) : utilisée pour
/// les reconnexions rapides après inactivité du helper.
#[allow(dead_code)]
pub async fn reconnect_helper() -> Result<HelperTransport, CoreError> {
    let socket = socket_path_for(nix_euid());
    HelperTransport::connect(&socket).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// Reçoit le prochain événement (sondage, comme l'UI).
    fn recv_with_timeout(h: &WorkerHandle, secs: u64) -> Option<Event> {
        let deadline = Instant::now() + Duration::from_secs(secs);
        while Instant::now() < deadline {
            for ev in h.poll() {
                return Some(ev);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        None
    }

    fn skip_if_no_binary() -> Option<PathBuf> {
        match std::env::var("CARGO_BIN_EXE_bastion") {
            Ok(exe) => Some(PathBuf::from(exe)),
            Err(_) => {
                eprintln!("CARGO_BIN_EXE_bastion absent : test ignoré");
                None
            }
        }
    }

    fn current_uid() -> u32 {
        std::fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|s| {
                s.lines().find_map(|l| {
                    l.strip_prefix("Uid:")
                        .map(|r| r.split_whitespace().next().unwrap_or("0").to_string())
                })
            })
            .and_then(|u| u.parse().ok())
            .unwrap_or(1000)
    }

    #[test]
    fn sonde_outils_locaux() {
        let h = WorkerHandle::spawn();
        h.send(Job::ProbeLocalTools);
        match recv_with_timeout(&h, 15) {
            Some(Event::ProbeLocalTools { ufw, fail2ban }) => {
                // Sonde informative : l'absence d'un outil est une réponse
                // valide. Le test vérifie la cohérence avec le système, ce
                // qui le rend hermétique (machine sans UFW ou Fail2Ban).
                assert_eq!(
                    ufw.is_some(),
                    Path::new("/usr/sbin/ufw").is_file(),
                    "sonde ufw incohérente : {ufw:?}"
                );
                if let Some(v) = ufw {
                    assert!(v.contains("ufw"), "version ufw inattendue : {v}");
                }
                assert_eq!(
                    fail2ban.is_some(),
                    Path::new("/usr/bin/fail2ban-client").is_file(),
                    "sonde fail2ban incohérente : {fail2ban:?}"
                );
                if let Some(v) = fail2ban {
                    assert!(
                        v.to_lowercase().contains("fail2ban"),
                        "version fail2ban inattendue : {v}"
                    );
                }
            }
            other => panic!("aucun événement probe reçu : {other:?}"),
        }
    }

    #[test]
    fn connexion_locale_avec_helper_deja_actif() {
        let Some(exe) = skip_if_no_binary() else { return };

        // Démarre le helper manuellement (rôle joué par pkexec en réel).
        let socket = std::env::temp_dir().join(format!("bastion-wt-{}.sock", std::process::id()));
        let _ = std::fs::remove_file(&socket);
        let mut helper = std::process::Command::new(&exe)
            .arg("--serve")
            .arg("--socket")
            .arg(&socket)
            .arg("--uid")
            .arg(current_uid().to_string())
            .arg("--idle")
            .arg("60")
            .spawn()
            .expect("lancement du helper");
        std::thread::sleep(Duration::from_millis(600));

        let h = WorkerHandle::spawn();
        h.send(Job::ConnectLocal { app_exe: exe.clone() });

        let desc = match recv_with_timeout(&h, 20) {
            Some(Event::Connected { desc }) => desc,
            other => panic!("connexion non établie : {other:?}"),
        };
        assert!(desc.contains("Local"), "description : {desc}");

        // Une opération root en user doit produire une ERREUR propre et
        // visible (propagation du stderr système).
        h.send(Job::Op {
            id: 42,
            op: bastion_core::op::Op::UfwStatus,
        });
        match recv_with_timeout(&h, 15) {
            Some(Event::OpDone { id, result }) => {
                assert_eq!(id, 42);
                let err = result.expect_err("ufw status devrait échouer hors root");
                let msg = err.to_string();
                assert!(
                    msg.contains("root") || msg.contains("code"),
                    "erreur inattendue : {msg}"
                );
            }
            other => panic!("aucun OpDone reçu : {other:?}"),
        }

        // Journal : la commande exécutée doit avoir été enregistrée.
        match recv_with_timeout(&h, 5) {
            Some(Event::Log(entry)) => {
                assert!(entry.command.contains("status"));
            }
            other => panic!("journalisation absente : {other:?}"),
        }

        h.send(Job::Disconnect);
        match recv_with_timeout(&h, 10) {
            Some(Event::Disconnected { .. }) => {}
            other => panic!("déconnexion non confirmée : {other:?}"),
        }

        helper.kill().ok();
        let _ = std::fs::remove_file(&socket);
    }
}
