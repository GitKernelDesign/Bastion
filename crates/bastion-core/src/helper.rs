//! Helper privilégié : escalade root **unique** par session.
//!
//! Principe ergonomique et de sécurité :
//! 1. L'interface (utilisateur) lance une seule fois `pkexec <app> --serve …`
//!    au premier besoin de droits ; polkit demande le mot de passe **une fois**.
//! 2. Le helper tourne en root, écoute sur une socket UNIX dédiée, dans un
//!    répertoire appartenant à l'utilisateur, et n'exécute que les commandes
//!    de la liste blanche [`crate::exec::validate`].
//! 3. La socket n'accepte que l'utilisateur qui a lancé l'application
//!    (permissions 0600 + vérification `SO_PEERCRED`).
//! 4. Le helper s'arrête tout seul après une période d'inactivité.
//!
//! Le protocole est du JSON ligne par ligne, ce qui le rend trivial à auditer.

use crate::error::CoreError;
use crate::exec::{self, CommandSpec, Program};
use crate::transport::{ExecOutput, Transport};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

const PROTOCOL_VERSION: u32 = 1;

/// Requête envoyée par l'interface au helper.
#[derive(Debug, Serialize, Deserialize)]
pub struct HelperRequest {
    pub id: u64,
    /// Nom du programme (résolu via la liste blanche) ou « ping ».
    pub program: String,
    pub args: Vec<String>,
    /// Suivre la sortie standard ligne par ligne (analyses ClamAV). Les
    /// lignes arrivent en [`HelperChunk`] avant la réponse finale ; la
    /// sortie complète reste dans celle-ci.
    #[serde(default)]
    pub stream: bool,
}

/// Ligne de sortie envoyée au fil de l'eau, pendant une requête `stream`.
#[derive(Debug, Serialize, Deserialize)]
pub struct HelperChunk {
    pub id: u64,
    pub chunk: String,
}

/// Réponse du helper.
#[derive(Debug, Serialize, Deserialize)]
pub struct HelperResponse {
    pub id: u64,
    pub ok: bool,
    pub error: Option<String>,
    #[serde(default)]
    pub code: i32,
    #[serde(default)]
    pub stdout: String,
    #[serde(default)]
    pub stderr: String,
}

/// Calcule le chemin de la socket pour un utilisateur donné.
///
/// Hors session systemd (`/run/user/<uid>` absent), le repli se fait dans un
/// **sous-dossier privé** de `/tmp` (0700, créé par le helper) et non
/// directement dans le `/tmp` partagé : n'importe quel compte pourrait sinon
/// y préempter la socket et répondre à la place de l'assistant.
pub fn socket_path_for(uid: u32) -> PathBuf {
    let run_user = PathBuf::from("/run/user").join(uid.to_string());
    if run_user.is_dir() {
        run_user.join("bastion.sock")
    } else {
        std::env::temp_dir()
            .join(format!("bastion-{uid}"))
            .join("bastion.sock")
    }
}

// ---------------------------------------------------------------------------
// Serveur (exécuté en root via pkexec par `bastion --serve`)
// ---------------------------------------------------------------------------

/// Point d'entrée du mode `--serve` (bloquant).
///
/// * `allowed_uid` : utilisateur autorisé à se connecter (l'invoker pkexec).
/// * `idle_timeout` : arrêt automatique après cette durée sans activité.
pub fn run_helper_server(socket: &Path, allowed_uid: u32, idle_timeout: std::time::Duration) -> Result<(), String> {
    // Le chemin vient de la ligne de commande d'un processus **root** :
    // sans contrôle, `pkexec bastion --serve --socket /etc/passwd` ferait
    // supprimer le fichier par root. Seul l'emplacement que le client utilise
    // réellement est donc admis.
    if socket != socket_path_for(allowed_uid) {
        return Err(format!(
            "{} : emplacement de socket non autorisé (attendu : {})",
            socket.display(),
            socket_path_for(allowed_uid).display()
        ));
    }
    let parent = socket
        .parent()
        .ok_or_else(|| format!("{} : chemin de socket invalide", socket.display()))?;
    prepare_socket_dir(parent, allowed_uid)?;

    // Nettoie une socket périmée — jamais autre chose qu'une socket.
    match std::fs::symlink_metadata(socket) {
        Ok(meta) if meta.file_type().is_socket() => {
            if UnixStream::connect(socket).is_ok() {
                // Une instance vit déjà : ne rien faire (l'autre helper sert la socket).
                return Ok(());
            }
            let _ = std::fs::remove_file(socket);
        }
        Ok(_) => {
            return Err(format!(
                "{} existe et n'est pas une socket : refusé",
                socket.display()
            ))
        }
        Err(_) => {}
    }

    let listener = UnixListener::bind(socket).map_err(|e| format!("bind {} : {e}", socket.display()))?;
    // Accept non bloquant : la boucle surveille aussi l'inactivité
    // (un accept bloquant empêcherait tout arrêt automatique).
    listener
        .set_nonblocking(true)
        .map_err(|e| format!("nonblocking : {e}"))?;

    // Permissions strictes : utilisateur seul + root.
    let _ = std::fs::set_permissions(socket, std::fs::Permissions::from_mode(0o600));
    // Groupe primaire de l'utilisateur, et non « gid = uid » : le second n'a
    // aucun sens si l'utilisateur n'a pas de groupe homonyme.
    let gid = nix::unistd::User::from_uid(nix::unistd::Uid::from_raw(allowed_uid))
        .ok()
        .flatten()
        .map(|u| u.gid)
        .unwrap_or_else(|| nix::unistd::Gid::from_raw(allowed_uid));
    let _ = nix::unistd::chown(
        socket,
        Some(nix::unistd::Uid::from_raw(allowed_uid)),
        Some(gid),
    );

    let deadline = Arc::new(std::sync::Mutex::new(std::time::Instant::now() + idle_timeout));
    // Requêtes en cours : une commande longue (analyse ClamAV, `apt-get
    // install`) ne doit pas être tuée par le délai d'inactivité.
    let active = Arc::new(std::sync::atomic::AtomicUsize::new(0));

    loop {
        // Arrêt après inactivité prolongée, jamais pendant une requête.
        let expired = std::time::Instant::now() > *deadline.lock().unwrap();
        if should_stop(expired, active.load(std::sync::atomic::Ordering::SeqCst)) {
            break;
        }
        match listener.accept() {
            Ok((stream, _)) => {
                let deadline = deadline.clone();
                let active = active.clone();
                // Vérifie l'identité du pair (SO_PEERCRED).
                let cred = nix::sys::socket::getsockopt(
                    &stream,
                    nix::sys::socket::sockopt::PeerCredentials,
                );
                let allowed = matches!(&cred, Ok(c) if c.uid() == allowed_uid);
                if !allowed {
                    continue; // connexion silencieusement ignorée
                }
                *deadline.lock().unwrap() = std::time::Instant::now() + idle_timeout;
                std::thread::spawn(move || {
                    let _ = serve_connection(stream, &deadline, &active, idle_timeout);
                });
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
            Err(_) => {
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
        }
    }

    let _ = std::fs::remove_file(socket);
    Ok(())
}

/// Prépare le dossier qui accueillera la socket, en refusant tout chemin
/// douteux.
///
/// Règles : un vrai dossier (jamais un lien symbolique), appartenant à
/// l'utilisateur autorisé ou à root, et fermé au groupe et aux autres. C'est
/// ce qui empêche un chemin fourni en ligne de commande de faire écrire ou
/// supprimer root ailleurs.
fn prepare_socket_dir(dir: &Path, allowed_uid: u32) -> Result<(), String> {
    use std::os::unix::fs::MetadataExt;
    if std::fs::symlink_metadata(dir).is_err() {
        std::fs::create_dir(dir)
            .map_err(|e| format!("création de {} : {e}", dir.display()))?;
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    }
    let meta = std::fs::symlink_metadata(dir)
        .map_err(|e| format!("{} : {e}", dir.display()))?;
    if !meta.file_type().is_dir() {
        return Err(format!(
            "{} n'est pas un dossier : refusé",
            dir.display()
        ));
    }
    if meta.uid() != allowed_uid && meta.uid() != 0 {
        return Err(format!(
            "{} appartient à l'utilisateur {} : refusé",
            dir.display(),
            meta.uid()
        ));
    }
    if meta.mode() & 0o022 != 0 {
        return Err(format!(
            "{} est accessible en écriture au groupe ou aux autres : refusé",
            dir.display()
        ));
    }
    Ok(())
}

/// Faut-il arrêter le serveur ? Seulement quand le délai est dépassé **et**
/// qu'aucune requête n'est en cours (une installation dure des minutes).
fn should_stop(expired: bool, active: usize) -> bool {
    expired && active == 0
}

/// Suspension du décompte d'inactivité pendant une requête, relâchée au
/// retour — y compris par déroulement d'une panique.
struct ActiveGuard<'a>(&'a std::sync::atomic::AtomicUsize);

impl<'a> ActiveGuard<'a> {
    fn new(active: &'a std::sync::atomic::AtomicUsize) -> Self {
        active.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        ActiveGuard(active)
    }
}

impl Drop for ActiveGuard<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

fn serve_connection(
    stream: UnixStream,
    deadline: &std::sync::Mutex<std::time::Instant>,
    active: &std::sync::atomic::AtomicUsize,
    idle_timeout: std::time::Duration,
) -> std::io::Result<()> {
    let mut writer = stream.try_clone()?;
    let reader = BufReader::new(stream);
    for line in reader.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        // La commande peut durer : le décompte d'inactivité est suspendu.
        // Le garde remet le compteur à zéro même si le traitement panique —
        // sinon le helper ne s'arrêterait plus jamais (compteur bloqué > 0).
        let _garde = ActiveGuard::new(active);
        let resp = match serde_json::from_str::<HelperRequest>(&line) {
            Ok(req) => handle_request(&req, &mut writer),
            Err(e) => HelperResponse {
                id: 0,
                ok: false,
                error: Some(format!("requête invalide : {e}")),
                code: -1,
                stdout: String::new(),
                stderr: String::new(),
            },
        };
        drop(_garde);
        *deadline.lock().unwrap() = std::time::Instant::now() + idle_timeout;
        let mut out = serde_json::to_string(&resp).map_err(std::io::Error::other)?;
        out.push('\n');
        writer.write_all(out.as_bytes())?;
        writer.flush()?;
    }
    Ok(())
}

fn handle_request(req: &HelperRequest, writer: &mut UnixStream) -> HelperResponse {
    // Ping : sonde de vie, sans exécution.
    if req.program == "ping" {
        return HelperResponse {
            id: req.id,
            ok: true,
            error: None,
            code: 0,
            stdout: format!("pong {PROTOCOL_VERSION}"),
            stderr: String::new(),
        };
    }

    let Some(program) = Program::from_name(&req.program) else {
        return HelperResponse {
            id: req.id,
            ok: false,
            error: Some(format!("programme « {} » non autorisé", req.program)),
            code: -1,
            stdout: String::new(),
            stderr: String::new(),
        };
    };

    let spec = CommandSpec {
        program,
        args: req.args.clone(),
    };
    if let Err(reason) = exec::validate(&spec) {
        return HelperResponse {
            id: req.id,
            ok: false,
            error: Some(format!("refusé par la liste blanche : {reason}")),
            code: -1,
            stdout: String::new(),
            stderr: String::new(),
        };
    }

    // Programme symbolique : dépôt du fichier de politique, sans binaire.
    if program == Program::JailPolicy {
        return match crate::jail::write() {
            Ok(()) => HelperResponse {
                id: req.id,
                ok: true,
                error: None,
                code: 0,
                stdout: format!("{} installé", crate::jail::JAIL_PATH),
                stderr: String::new(),
            },
            Err(msg) => HelperResponse {
                id: req.id,
                ok: true,
                error: None,
                code: 1,
                stdout: String::new(),
                stderr: msg,
            },
        };
    }

    let Some(path) = exec::resolve_local(program) else {
        return HelperResponse {
            id: req.id,
            ok: false,
            error: Some(format!("programme « {} » introuvable", program.name())),
            code: -1,
            stdout: String::new(),
            stderr: String::new(),
        };
    };

    let out = if req.stream {
        run_streaming(&path, &spec, req.id, writer)
    } else {
        std::process::Command::new(&path)
            .args(&spec.args)
            .output()
            .map_err(|e| format!("exécution : {e}"))
    };

    match out {
        Ok(out) => HelperResponse {
            id: req.id,
            ok: true,
            error: None,
            code: out.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        },
        Err(e) => HelperResponse {
            id: req.id,
            ok: false,
            error: Some(e),
            code: -1,
            stdout: String::new(),
            stderr: String::new(),
        },
    }
}

/// Exécute la commande en envoyant chaque ligne de sa sortie standard au
/// client, puis rend la sortie complète (le verdict se calcule dessus).
///
/// Les écritures sont tolérantes : un client parti n'interrompt pas
/// l'analyse, dont le résultat sera simplement perdu.
fn run_streaming(
    path: &Path,
    spec: &CommandSpec,
    id: u64,
    writer: &mut UnixStream,
) -> Result<std::process::Output, String> {
    use std::process::Stdio;
    let mut child = std::process::Command::new(path)
        .args(&spec.args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("exécution : {e}"))?;

    // Erreurs lues à part : un volume important ne doit pas bloquer stdout.
    let mut err_pipe = child.stderr.take();
    let err_reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(pipe) = err_pipe.as_mut() {
            let _ = pipe.read_to_end(&mut buf);
        }
        buf
    });

    // Sortie bornée : l'avancement fichier par fichier n'entre pas dans le
    // verdict et ne doit pas remplir la mémoire du processus root (voir
    // `ScanOutput`).
    let mut acc = crate::transport::ScanOutput::default();
    let mut alive = true;
    if let Some(stdout) = child.stdout.take() {
        for line in BufReader::new(stdout).split(b'\n') {
            let Ok(bytes) = line else { break };
            let text = String::from_utf8_lossy(&bytes);
            acc.push(&text);
            if alive {
                let msg = HelperChunk {
                    id,
                    chunk: text.trim_end_matches(['\r', '\n']).to_string(),
                };
                let mut json = match serde_json::to_string(&msg) {
                    Ok(j) => j,
                    Err(_) => continue,
                };
                json.push('\n');
                alive = writer.write_all(json.as_bytes()).is_ok() && writer.flush().is_ok();
            }
        }
    }

    let status = child
        .wait()
        .map_err(|e| format!("attente de {} : {e}", spec.program))?;
    let stderr = err_reader.join().unwrap_or_default();
    Ok(std::process::Output {
        status,
        stdout: acc.into_string().into_bytes(),
        stderr,
    })
}

// ---------------------------------------------------------------------------
// Client (côté interface)
// ---------------------------------------------------------------------------

/// Transport parlant au helper local.
#[derive(Debug)]
pub struct HelperTransport {
    socket: PathBuf,
    stream: tokio::sync::Mutex<tokio::net::UnixStream>,
    counter: AtomicU64,
}

/// Vrai si le correspondant de la socket est root.
///
/// La socket vit dans un dossier que l'utilisateur peut écrire : sans ce
/// contrôle, un processus de son compte pourrait répondre à la place de
/// l'assistant et fabriquer des résultats (« pare-feu actif », « aucun
/// virus »). Le serveur, lui, vérifie déjà l'identité du client.
fn peer_is_root(stream: &tokio::net::UnixStream) -> bool {
    nix::sys::socket::getsockopt(stream, nix::sys::socket::sockopt::PeerCredentials)
        .map(|cred| cred.uid() == 0)
        .unwrap_or(false)
}

impl HelperTransport {
    pub async fn connect(socket: &Path) -> Result<HelperTransport, CoreError> {
        let stream = tokio::net::UnixStream::connect(socket)
            .await
            .map_err(|e| CoreError::Disconnected(format!("helper injoignable : {e}")))?;
        if !peer_is_root(&stream) {
            return Err(CoreError::Other(
                "la socket de l'assistant n'est pas tenue par root : refusée".into(),
            ));
        }
        Ok(HelperTransport::from_stream(socket, stream))
    }

    fn from_stream(socket: &Path, stream: tokio::net::UnixStream) -> HelperTransport {
        HelperTransport {
            socket: socket.to_path_buf(),
            stream: tokio::sync::Mutex::new(stream),
            counter: AtomicU64::new(1),
        }
    }

    pub fn socket_path(&self) -> &Path {
        &self.socket
    }
}

impl HelperTransport {
    /// Envoie une requête et attend sa réponse finale, en passant les lignes
    /// de sortie à `sink` quand le flux est demandé.
    async fn request(
        &self,
        spec: &CommandSpec,
        streaming: Option<crate::transport::LineSink<'_>>,
    ) -> Result<ExecOutput, CoreError> {
        let id = self.counter.fetch_add(1, Ordering::Relaxed);
        let req = HelperRequest {
            id,
            program: spec.program.name().to_string(),
            args: spec.args.clone(),
            stream: streaming.is_some(),
        };
        let mut line = serde_json::to_string(&req)
            .map_err(|e| CoreError::Other(format!("encodage : {e}")))?;
        line.push('\n');

        let mut stream = self.stream.lock().await;
        use tokio::io::AsyncWriteExt;
        stream
            .write_all(line.as_bytes())
            .await
            .map_err(|e| CoreError::Disconnected(format!("helper : {e}")))?;

        use tokio::io::AsyncBufReadExt;
        let mut reader = tokio::io::BufReader::new(&mut *stream);
        let mut resp_line = String::new();
        let resp: HelperResponse = tokio::time::timeout(
            crate::transport::command_timeout(&spec.program),
            async {
                loop {
                    resp_line.clear();
                    let n = reader
                        .read_line(&mut resp_line)
                        .await
                        .map_err(|e| CoreError::Disconnected(format!("helper : {e}")))?;
                    if n == 0 {
                        return Err(CoreError::Disconnected(
                            "le helper a fermé la connexion".into(),
                        ));
                    }
                    let text = resp_line.trim();
                    // Avancement : une ligne de sortie, puis on continue.
                    if let Ok(chunk) = serde_json::from_str::<HelperChunk>(text) {
                        if chunk.id >= id {
                            if let Some(sink) = streaming {
                                sink(&chunk.chunk);
                            }
                        }
                        continue;
                    }
                    if let Ok(resp) = serde_json::from_str::<HelperResponse>(text) {
                        if resp.id >= id {
                            return Ok(resp);
                        }
                    }
                    // Ligne périmée (reprise après déconnexion) : on continue.
                }
            },
        )
        .await
        .map_err(|_| CoreError::Other("délai dépassé en attente du helper".into()))??;

        if !resp.ok {
            return Err(CoreError::Other(
                resp.error.unwrap_or_else(|| "erreur du helper".into()),
            ));
        }
        Ok(ExecOutput {
            stdout: resp.stdout,
            stderr: resp.stderr,
            code: resp.code,
        })
    }
}

#[async_trait]
impl Transport for HelperTransport {
    async fn exec(&self, spec: &CommandSpec) -> Result<ExecOutput, CoreError> {
        self.request(spec, None).await
    }

    async fn exec_stream(
        &self,
        spec: &CommandSpec,
        sink: crate::transport::LineSink<'_>,
    ) -> Result<ExecOutput, CoreError> {
        self.request(spec, Some(sink)).await
    }

    fn describe(&self) -> String {
        "Local (helper)".to_string()
    }

    fn is_local(&self) -> bool {
        true
    }
}

/// Teste si une socket helper répond au ping.
pub async fn ping_helper(socket: &Path) -> bool {
    let Ok(mut stream) = tokio::net::UnixStream::connect(socket).await else {
        return false;
    };
    // Seul root peut être l'assistant : une socket tenue par un autre compte
    // ne doit pas être prise pour lui.
    if !peer_is_root(&stream) {
        return false;
    }
    let req = HelperRequest {
        id: 1,
        program: "ping".into(),
        args: vec![],
        stream: false,
    };
    let Ok(mut line) = serde_json::to_string(&req) else {
        return false;
    };
    line.push('\n');
    use tokio::io::AsyncWriteExt;
    if stream.write_all(line.as_bytes()).await.is_err() {
        return false;
    }
    let mut buf = String::new();
    use tokio::io::AsyncBufReadExt;
    let mut reader = tokio::io::BufReader::new(stream);
    matches!(
        tokio::time::timeout(
            std::time::Duration::from_secs(3),
            reader.read_line(&mut buf)
        )
        .await,
        Ok(Ok(n)) if n > 0 && buf.contains("pong")
    )
}

/// Lance le helper via pkexec (si nécessaire) et attend qu'il réponde.
///
/// `app_exe` : chemin du binaire de l'application (lui-même sert de helper).
/// Retourne un transport prêt.
///
/// Deux points critiques :
/// 1. Le binaire courant peut vivre dans un montage FUSE volatile
///    (AppImage : /tmp/.mount_*) que root ne peut pas parcourir — pkexec
///    échouerait avec « Permission denied ». On le copie donc dans un
///    emplacement stable appartenant à l'utilisateur ([`stage_helper`]).
/// 2. Un refus polkit (annulation, agent absent…) doit se voir
///    immédiatement : on surveille le code de sortie de pkexec et on
///    remonte son stderr tel quel, au lieu d'attendre bêtement un délai.
pub async fn spawn_and_connect(
    app_exe: &Path,
    socket: &Path,
    wait: std::time::Duration,
) -> Result<HelperTransport, CoreError> {
    if ping_helper(socket).await {
        return HelperTransport::connect(socket).await;
    }

    let pkexec = pkexec_bin().ok_or_else(|| {
        CoreError::Other(
            "pkexec est introuvable : installez policykit-1 \
             (ou lancez l'application en root, ou utilisez une connexion SSH)."
                .into(),
        )
    })?;

    let staged = stage_helper(app_exe);
    let uid = nix::unistd::Uid::effective().as_raw();

    let mut child = tokio::process::Command::new(pkexec)
        .arg(&staged)
        .arg("--serve")
        .arg("--socket")
        .arg(socket)
        .arg("--uid")
        .arg(uid.to_string())
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| CoreError::Other(format!("lancement de pkexec : {e}")))?;

    // pkexec reste vivant tant que le helper tourne : sa sortie prématurée
    // (authentification refusée/annulée, erreur d'accès…) est un échec.
    let start = std::time::Instant::now();
    loop {
        if ping_helper(socket).await {
            return HelperTransport::connect(socket).await;
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                let mut stderr = String::new();
                if let Some(mut out) = child.stderr.take() {
                    use tokio::io::AsyncReadExt;
                    let _ = out.read_to_string(&mut stderr).await;
                }
                let msg = stderr.trim();
                if status.success() {
                    // Sorti « proprement » sans socket : probablement une
                    // instance déjà vivante détectée par le helper.
                    if ping_helper(socket).await {
                        return HelperTransport::connect(socket).await;
                    }
                    return Err(CoreError::Other(
                        "l'assistant root s'est arrêté immédiatement".into(),
                    ));
                }
                return Err(CoreError::Other(format!(
                    "pkexec a refusé (code {status}) : {}",
                    if msg.is_empty() { "aucun message" } else { msg }
                )));
            }
            Ok(None) => {}
            Err(e) => {
                return Err(CoreError::Other(format!("surveillance de pkexec : {e}")));
            }
        }
        if start.elapsed() > wait {
            let _ = child.start_kill();
            return Err(CoreError::Other(format!(
                "l'assistant root n'a pas démarré en {} s — \
                 la fenêtre de mot de passe est-elle apparue ?",
                wait.as_secs()
            )));
        }
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    }
}

/// Copie le binaire hors d'un montage volatile (AppImage) vers
/// `~/.cache/bastion/helper/`, accessible à root pour l'exec pkexec.
/// Hors AppImage (installation classique), le chemin est retourné tel quel.
pub fn stage_helper(app_exe: &Path) -> PathBuf {
    let exe_str = app_exe.to_string_lossy();
    let volatile = exe_str.contains(".mount_") || app_exe.starts_with("/tmp/.mount_");
    if !volatile {
        return app_exe.to_path_buf();
    }

    let Some(dir) = staging_dir() else {
        return app_exe.to_path_buf();
    };
    let staged = dir.join(app_exe.file_name().unwrap_or_else(|| std::ffi::OsStr::new("bastion")));

    // Le binaire recopié est exécuté **en root** : il doit être identique
    // octet pour octet à celui de l'application, et non simplement de la même
    // taille — un fichier de même longueur déposé dans le cache utilisateur
    // ne doit jamais être pris pour l'assistant.
    if !same_file(app_exe, &staged) {
        // Copie atomique : d'abord un fichier temporaire, puis rename.
        let tmp = staged.with_extension("new");
        if std::fs::copy(app_exe, &tmp).is_ok() {
            let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755));
            if std::fs::rename(&tmp, &staged).is_err() {
                let _ = std::fs::remove_file(&tmp);
            }
        }
    }
    // Dernier contrôle après copie : on ne rend un chemin exécutable en root
    // que s'il est bien la copie du binaire courant.
    if same_file(app_exe, &staged) {
        staged
    } else {
        app_exe.to_path_buf()
    }
}

/// Deux fichiers ont-ils exactement le même contenu ?
fn same_file(a: &Path, b: &Path) -> bool {
    use std::io::Read;
    let (Ok(ma), Ok(mb)) = (std::fs::metadata(a), std::fs::metadata(b)) else {
        return false;
    };
    if !ma.is_file() || !mb.is_file() || ma.len() != mb.len() {
        return false;
    }
    let (Ok(mut fa), Ok(mut fb)) = (std::fs::File::open(a), std::fs::File::open(b)) else {
        return false;
    };
    let mut ba = vec![0u8; 64 * 1024];
    let mut bb = vec![0u8; 64 * 1024];
    loop {
        let na = match fa.read(&mut ba) {
            Ok(n) => n,
            Err(_) => return false,
        };
        let nb = match fb.read(&mut bb) {
            Ok(n) => n,
            Err(_) => return false,
        };
        if na != nb || ba[..na] != bb[..nb] {
            return false;
        }
        if na == 0 {
            return true;
        }
    }
}

fn staging_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache"))
        })?;
    let dir = base.join("bastion").join("helper");
    std::fs::create_dir_all(&dir).ok()?;
    let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
    Some(dir)
}

fn pkexec_bin() -> Option<PathBuf> {
    ["/usr/bin/pkexec", "/bin/pkexec"]
        .iter()
        .map(PathBuf::from)
        .find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le chemin de socket vient de la ligne de commande d'un processus root :
    /// un chemin arbitraire ne doit jamais faire supprimer ni créer un fichier
    /// hors de l'emplacement prévu (`pkexec bastion --serve --socket /etc/passwd`).
    #[test]
    fn serveur_refuse_un_chemin_de_socket_hors_emplacement() {
        let uid = nix::unistd::Uid::effective().as_raw();
        let dir = std::env::temp_dir().join(format!("bastion-refus-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dossier");
        let cible = dir.join("cible.txt");
        std::fs::write(&cible, b"a ne pas supprimer").expect("fichier");

        let res = run_helper_server(&cible, uid, std::time::Duration::from_secs(1));
        assert!(res.is_err(), "chemin arbitraire accepté");
        assert!(cible.exists(), "le fichier a été supprimé par le serveur");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Deux fichiers de même taille mais de contenu différent ne sont pas
    /// égaux : c'est ce contrôle qui empêche un binaire substitué dans le
    /// cache utilisateur d'être exécuté en root.
    #[test]
    fn integrite_du_binaire_recopie() {
        let dir = std::env::temp_dir().join(format!("bastion-integrite-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dossier");
        let a = dir.join("a");
        let b = dir.join("b");
        let c = dir.join("c");
        std::fs::write(&a, b"contenu-original").expect("a");
        std::fs::write(&b, b"contenu-original").expect("b");
        std::fs::write(&c, b"contenu-malveill").expect("c");
        assert_eq!(std::fs::metadata(&a).unwrap().len(), std::fs::metadata(&c).unwrap().len());
        assert!(same_file(&a, &b), "copie identique refusée");
        assert!(!same_file(&a, &c), "substitution de même taille acceptée");
        assert!(!same_file(&a, &dir.join("absent")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Le dossier de la socket doit être fermé et appartenir à l'utilisateur
    /// autorisé ; sinon root refuserait d'y écrire (ou pire, y supprimerait un
    /// fichier venu d'ailleurs).
    #[test]
    fn dossier_de_socket_verifie() {
        use std::os::unix::fs::PermissionsExt;
        let uid = nix::unistd::Uid::effective().as_raw();
        let dir = std::env::temp_dir().join(format!("bastion-socket-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dossier");

        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).expect("0700");
        assert!(prepare_socket_dir(&dir, uid).is_ok(), "0700 refusé à tort");

        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o777)).expect("0777");
        assert!(
            prepare_socket_dir(&dir, uid).is_err(),
            "dossier accessible à tous accepté"
        );

        // Un chemin qui n'est pas un dossier est refusé.
        let fichier = dir.join("fichier");
        std::fs::write(&fichier, b"x").expect("fichier");
        assert!(prepare_socket_dir(&fichier, uid).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Extrémité d'écriture d'une paire de sockets : le serveur écrit dans
    /// `writer`, le test lit l'autre bout.
    fn socket_pair() -> UnixStream {
        UnixStream::pair().expect("paire de sockets").0
    }

    /// Le client du helper remonte les lignes de flux avant la réponse
    /// finale, et rend la sortie complète comme d'habitude.
    #[tokio::test]
    async fn client_lit_le_flux() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let dir = std::env::temp_dir().join(format!("bastion-flux-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dossier");
        let socket = dir.join("t.sock");
        let listener = tokio::net::UnixListener::bind(&socket).expect("écoute");

        let server = tokio::spawn(async move {
            let (mut s, _) = listener.accept().await.expect("connexion");
            let mut buf = vec![0u8; 1024];
            let n = s.read(&mut buf).await.expect("requête");
            let req: HelperRequest = serde_json::from_slice(&buf[..n]).expect("requête JSON");
            assert!(req.stream, "le flux doit être demandé");
            for chunk in ["Scanning /tmp/a", "/tmp/a: OK"] {
                let msg = HelperChunk {
                    id: req.id,
                    chunk: chunk.into(),
                };
                let mut line = serde_json::to_string(&msg).expect("chunk");
                line.push('\n');
                s.write_all(line.as_bytes()).await.expect("envoi");
            }
            let resp = HelperResponse {
                id: req.id,
                ok: true,
                error: None,
                code: 0,
                stdout: "ligne accumulée\n".into(),
                stderr: String::new(),
            };
            let mut line = serde_json::to_string(&resp).expect("réponse");
            line.push('\n');
            s.write_all(line.as_bytes()).await.expect("envoi final");
        });

        let stream = tokio::net::UnixStream::connect(&socket)
            .await
            .expect("connexion");
        let t = HelperTransport::from_stream(&socket, stream);
        let spec = CommandSpec::new(Program::Clamscan, &["-i", "/tmp"]);
        let vues = std::sync::Mutex::new(Vec::new());
        let sink = |l: &str| vues.lock().unwrap().push(l.to_string());
        let out = t.exec_stream(&spec, &sink).await.expect("flux");
        assert_eq!(out.stdout, "ligne accumulée\n");
        assert_eq!(
            vues.lock().unwrap().clone(),
            vec!["Scanning /tmp/a".to_string(), "/tmp/a: OK".to_string()]
        );
        server.await.expect("serveur");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Le flux d'une commande arrive ligne par ligne, en [`HelperChunk`],
    /// sans attendre la fin : c'est la matière de l'affichage en direct.
    #[test]
    fn flux_emet_chaque_ligne() {
        let (mut writer, reader) = UnixStream::pair().expect("paire");
        let spec = CommandSpec {
            program: Program::Uname,
            args: vec!["ligne-un\\nligne-deux\\n".into()],
        };
        let out = run_streaming(Path::new("/usr/bin/printf"), &spec, 42, &mut writer)
            .expect("exécution");
        assert_eq!(out.status.code(), Some(0));

        let mut lines = BufReader::new(reader).lines();
        let first: HelperChunk =
            serde_json::from_str(&lines.next().expect("1re ligne").expect("lecture"))
                .expect("chunk");
        let second: HelperChunk =
            serde_json::from_str(&lines.next().expect("2e ligne").expect("lecture"))
                .expect("chunk");
        assert_eq!(first.id, 42);
        assert_eq!(first.chunk, "ligne-un");
        assert_eq!(second.chunk, "ligne-deux");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout).trim(),
            "ligne-un\nligne-deux"
        );
    }

    // Le test du protocole complet (serveur + client) est fait au niveau du
    // binaire : ici on vérifie le protocole en mémoire.
    #[test]
    fn protocole_serveur_refuse_le_hors_liste() {
        let req = HelperRequest {
            id: 7,
            program: "sh".into(),
            args: vec!["-c".into(), "id".into()],
            stream: false,
        };
        let mut writer = socket_pair();
        let resp = handle_request(&req, &mut writer);
        assert!(!resp.ok);
        assert!(resp.error.unwrap().contains("non autorisé"));
    }

    /// Le serveur ne s'arrête jamais pendant une commande en cours : sans
    /// cela, une installation APT de dix minutes serait tuée en plein vol.
    #[test]
    fn arret_seulement_au_repos() {
        assert!(should_stop(true, 0));
        assert!(!should_stop(true, 1));
        assert!(!should_stop(false, 0));
        assert!(!should_stop(false, 3));
    }

    #[test]
    fn protocole_ping() {
        let req = HelperRequest {
            id: 1,
            program: "ping".into(),
            args: vec![],
            stream: false,
        };
        let mut writer = socket_pair();
        let resp = handle_request(&req, &mut writer);
        assert!(resp.ok);
        assert!(resp.stdout.contains("pong"));
    }

    #[test]
    fn protocole_execute_refuse_arguments_bizarres() {
        // « status --nimporte » n'est pas dans la liste blanche.
        let req = HelperRequest {
            id: 2,
            program: "ufw".into(),
            args: vec!["status".into(), "--nimporte".into()],
            stream: false,
        };
        let mut writer = socket_pair();
        let resp = handle_request(&req, &mut writer);
        assert!(!resp.ok);
        assert!(resp.error.unwrap().contains("liste blanche"));
    }
}

#[cfg(test)]
mod spawn_tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// pkexec refuse un chemin inexistant AVANT le dialogue polkit : la
    /// fonction doit échouer vite avec le message réel, sans attendre.
    #[tokio::test]
    async fn spawn_and_connect_echoue_vite_sur_chemin_invalide() {
        let socket = std::env::temp_dir().join(format!(
            "bastion-ff-{}-{}.sock",
            std::process::id(),
            line!()
        ));
        let _ = std::fs::remove_file(&socket);
        let start = Instant::now();
        let res = spawn_and_connect(
            Path::new("/definitivement/inexistant"),
            &socket,
            Duration::from_secs(30),
        )
        .await;
        let elapsed = start.elapsed();
        assert!(res.is_err(), "devrait échouer");
        let msg = res.unwrap_err().to_string();
        assert!(msg.contains("pkexec"), "message : {msg}");
        assert!(
            msg.contains("No such file") || msg.contains("Error accessing"),
            "message pkexec attendu : {msg}"
        );
        assert!(
            elapsed < Duration::from_secs(10),
            "échec trop lent : {elapsed:?}"
        );
        let _ = std::fs::remove_file(&socket);
    }

    /// Un binaire dans un montage AppImage (motif .mount_) doit être copié
    /// vers le répertoire de staging stable, avec son contenu intact.
    #[test]
    fn stage_helper_copie_le_binaire_du_montage() {
        // Chemin « volatile » au nom AppImage, parfaitement créable.
        let mount = std::env::temp_dir()
            .join(format!(".mount_TESTBASTION-{}-{}", std::process::id(), line!()));
        let bin = mount.join("usr/bin/bastion");
        let _ = std::fs::remove_dir_all(&mount);
        std::fs::create_dir_all(bin.parent().unwrap()).unwrap();
        std::fs::write(&bin, b"contenu factice du binaire pour test").unwrap();

        // Hors montage : inchangé.
        assert_eq!(
            stage_helper(Path::new("/usr/bin/bastion")),
            PathBuf::from("/usr/bin/bastion")
        );

        // Montage volatile : copié dans le cache, contenu identique.
        let staged = stage_helper(&bin);
        assert_ne!(staged, bin, "devrait être copié");
        assert!(staged.to_string_lossy().contains("bastion"), "chemin : {staged:?}");
        assert_eq!(
            std::fs::read(&staged).unwrap(),
            b"contenu factice du binaire pour test".to_vec()
        );

        // Idempotent : un second appel reprend le même chemin.
        let again = stage_helper(&bin);
        assert_eq!(again, staged);

        let _ = std::fs::remove_file(&staged);
        let _ = std::fs::remove_dir_all(&mount);
    }
}
