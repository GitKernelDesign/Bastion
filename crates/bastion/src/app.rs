//! État global de l'interface et boucle de rendu.

use crate::config::AppConfig;
use crate::i18n::{maint, tr, FormError, Lang, MaintTr, Tr};
use crate::maintenance_local::{LocalSizes, LocalTask};
use crate::toast::{ToastAction, Toasts};
use crate::worker::{Job, LogEntry, WorkerHandle, Event};
use bastion_core::install::{Service, Tool, ToolStatus};
use bastion_core::model::ScanProgress;
use bastion_core::jail::{self, PolicyValues};
use bastion_core::maintenance::{JournalRetention, MaintDiag, MaintTask};
use bastion_core::model::*;
use bastion_core::op::{Op, OpResult, ServiceAction};
use bastion_core::ssh::SshParams;
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

pub const JOURNAL_CAP: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Connect,
    Firewall,
    Fail2Ban,
    Antivirus,
    Maintenance,
    Journal,
    Settings,
}

impl Screen {
    pub fn from_index(i: usize) -> Screen {
        match i {
            1 => Screen::Firewall,
            2 => Screen::Fail2Ban,
            3 => Screen::Antivirus,
            4 => Screen::Maintenance,
            5 => Screen::Journal,
            6 => Screen::Settings,
            _ => Screen::Connect,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnPhase {
    Disconnected,
    Connecting,
    Connected,
}

/// Ce que l'interface attend du résultat d'une opération en vol.
#[derive(Debug, Clone)]
pub enum Pending {
    RefreshStatus,
    RefreshRules,
    RefreshProfiles,
    RefreshF2b,
    RefreshService,
    RefreshJail,
    Enable,
    Disable,
    Reload,
    Reset,
    Policy(Direction),
    Logging,
    AddRule,
    DeleteRule,
    Report,
    Ban { jail: String, ip: String },
    Unban { jail: String, ip: String },
    BannedAll,
    Service(ServiceAction),
    UfwService(ServiceAction),
    RefreshUfwService,
    ClamServices,
    ClamService { unit: String, action: ServiceAction },
    ClamDb,
    ClamUpdate,
    ClamScan,
    ClamLogs,
    ReloadJail,
    Logs,
    /// Diagnostic d'entretien (lecture seule).
    MaintDiag,
    /// Routine de nettoyage en cours.
    MaintRun(MaintItem),
    /// Installation d'un service absent.
    Install(Service),
    /// Sonde de présence d'un outil.
    ProbeTool(Tool),
    /// Valeurs effectives de la politique Fail2Ban (lecture seule).
    PolicyState,
    /// Application de la politique Fail2Ban recommandée.
    F2bPolicy,
}

/// Modales.
pub enum Modal {
    Confirm(ConfirmData),
    ResetFw { typed: String },
    Report(String),
    Logs { title: String, text: String },
    HostKey(HostKeyCtx),
}

pub struct ConfirmData {
    pub title: String,
    pub body: String,
    pub confirm_label: String,
    pub kind: ConfirmKind,
}

#[derive(Debug, Clone)]
pub enum ConfirmKind {
    DisableFw,
    DeleteRule { index: u32 },
    StopF2b,
    RestartF2b,
    StopUfw,
    RestartUfw,
    StopClamav { unit: String },
    ClearJournal,
    /// Nettoyage d'une sélection d'éléments confirmé (la liste cochée de
    /// l'écran Entretien).
    MaintSelection { items: Vec<MaintItem> },
    /// Installation d'un service confirmée.
    Install { service: Service },
    /// Application de la politique Fail2Ban recommandée.
    F2bPolicy,
}

/// Une ligne de l'écran Entretien : routine système (cœur, via la liste
/// blanche) ou nettoyage de la session utilisateur (local, sans privilèges).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaintItem {
    Core(MaintTask),
    Local(LocalTask),
}

impl MaintItem {
    /// Nettoyage de fichiers de l'utilisateur : uniquement en local.
    pub fn is_local(self) -> bool {
        matches!(self, MaintItem::Local(_))
    }

    /// Séquence recommandée : les tâches sûres, dans l'ordre.
    pub fn recommended(local_target: bool) -> Vec<MaintItem> {
        let mut v = vec![
            MaintItem::Core(MaintTask::AptCache),
            MaintItem::Core(MaintTask::AptOrphans),
            MaintItem::Core(MaintTask::Journal),
            MaintItem::Core(MaintTask::TempFiles),
        ];
        if local_target {
            v.push(MaintItem::Local(LocalTask::Trash));
            v.push(MaintItem::Local(LocalTask::Caches));
        }
        v
    }

    /// Toutes les routines proposées, dans l'ordre d'affichage de l'écran :
    /// familles système, journaux, outils universels, session utilisateur.
    /// Sert de liste de référence à la fois pour l'écran et pour la fenêtre
    /// « éléments à nettoyer ».
    pub fn all(local_target: bool) -> Vec<MaintItem> {
        let mut v = vec![
            MaintItem::Core(MaintTask::AptCache),
            MaintItem::Core(MaintTask::AptOrphans),
            MaintItem::Core(MaintTask::Kernels),
            MaintItem::Core(MaintTask::Journal),
            MaintItem::Core(MaintTask::TempFiles),
            MaintItem::Core(MaintTask::Snap),
            MaintItem::Core(MaintTask::Flatpak),
            MaintItem::Core(MaintTask::Docker),
        ];
        if local_target {
            v.push(MaintItem::Local(LocalTask::Trash));
            v.push(MaintItem::Local(LocalTask::Caches));
        }
        v
    }
}

/// Résultat d'une routine, affiché dans la liste des étapes.
pub struct MaintOutcome {
    pub item: MaintItem,
    /// Octets réellement libérés (mesure du cœur ou du nettoyage local).
    pub freed: Option<u64>,
    pub summary: String,
    pub errors: Vec<String>,
}

/// État de l'écran Entretien.
pub struct MaintUi {
    /// Dernier diagnostic reçu.
    pub diag: Option<MaintDiag>,
    pub diag_at: Option<Instant>,
    /// Occupation de la session utilisateur (corbeille, caches).
    pub local: LocalSizes,
    pub local_at: Option<Instant>,
    /// Mesure de référence (avant le nettoyage).
    pub before: Option<(MaintDiag, LocalSizes)>,
    /// Mesure de fin de nettoyage (après).
    pub after: Option<(MaintDiag, LocalSizes)>,
    /// Un nettoyage vient de se terminer : le prochain diagnostic devient
    /// la mesure « après ».
    pub awaiting_after: bool,
    pub retention: JournalRetention,
    /// Routines cochées dans la liste de l'écran. C'est la seule source de
    /// vérité pour lancer un nettoyage : plus de fenêtre intermédiaire.
    /// `MaintItem` n'implémente pas `Ord` : l'ordre est celui de
    /// [`MaintItem::all`], appliqué au lancement.
    pub selected: Vec<MaintItem>,
    /// Cible pour laquelle la sélection a été construite : dès qu'on passe
    /// de la machine locale à une cible SSH (ou l'inverse), les routines
    /// disponibles changent et la sélection repart de la recommandation.
    pub sel_local: Option<bool>,
    /// File des routines restantes (séquence).
    pub queue: VecDeque<MaintItem>,
    /// Routine en cours.
    pub current: Option<MaintItem>,
    pub started: Option<Instant>,
    /// Total de la séquence en cours (pour « étape i/n »).
    pub seq_total: usize,
    pub outcomes: Vec<MaintOutcome>,
    /// Erreurs affichées en place (au-delà des notifications).
    pub errors: Vec<String>,
}

impl Default for MaintUi {
    fn default() -> Self {
        MaintUi {
            diag: None,
            diag_at: None,
            local: LocalSizes::default(),
            local_at: None,
            before: None,
            after: None,
            awaiting_after: false,
            retention: JournalRetention::Days30,
            selected: MaintItem::recommended(true),
            sel_local: None,
            queue: VecDeque::new(),
            current: None,
            started: None,
            seq_total: 0,
            outcomes: Vec::new(),
            errors: Vec::new(),
        }
    }
}

impl MaintUi {
    /// Une routine ou un diagnostic est-il en vol ?
    pub fn busy(&self) -> bool {
        self.current.is_some()
    }

    /// Progression de la séquence : (faites, total).
    pub fn progress(&self) -> (usize, usize) {
        (self.outcomes.len(), self.seq_total.max(self.outcomes.len()))
    }


    /// Durée écoulée de la routine en cours.
    pub fn elapsed(&self) -> Duration {
        self.started.map(|t| t.elapsed()).unwrap_or_default()
    }
}

pub struct HostKeyCtx {
    pub host: String,
    pub fingerprint: String,
    pub old: Option<String>,
    pub params: SshParams,
}

/// Données de l'écran Pare-feu.
pub struct FirewallUi {
    pub status: Option<FirewallStatus>,
    pub status_at: Option<Instant>,
    pub rules: Vec<Rule>,
    pub rules_at: Option<Instant>,
    pub profiles: Vec<String>,
    pub search: String,
    pub show_raw: bool,
    /// État systemd du service ufw (« active », « inactive »…).
    pub ufw_service: Option<String>,
    pub ufw_service_at: Option<Instant>,
}

/// Données de l'écran Fail2Ban.
pub struct F2bUi {
    pub global: Option<F2bGlobal>,
    pub global_at: Option<Instant>,
    pub service: Option<String>,
    pub service_at: Option<Instant>,
    pub jail_infos: HashMap<String, (JailInfo, Instant)>,
    pub selected_jail: Option<String>,
    pub banned_all: Option<Vec<(String, Vec<String>)>>,
    pub ban_input: String,
    /// Filtre de la liste des prisons.
    pub jail_filter: String,
    /// Valeurs effectives de la politique (prison sshd), si connues.
    pub policy: Option<PolicyValues>,
    pub policy_at: Option<Instant>,
}

/// Données de l'écran Antivirus (ClamAV).
pub struct ClamUi {
    pub daemon: Option<String>,
    pub daemon_at: Option<Instant>,
    pub freshclam: Option<String>,
    pub freshclam_at: Option<Instant>,
    pub db: Option<bastion_core::model::ClamDb>,
    pub db_at: Option<Instant>,
    pub scan_path: String,
    /// Un sélecteur de dossier est ouvert (désactive les boutons concernés).
    pub picking: bool,
    /// Dernier résultat d'analyse (fichiers infectés, horodatage).
    pub last_scan: Option<(Vec<(String, String)>, Instant)>,
    /// Le client du démon (`clamdscan`) manque : l'analyse s'est faite en
    /// autonome alors que le démon tourne. Réparable sans réinstaller le
    /// reste (paquet complémentaire de l'installation ClamAV).
    pub client_missing: bool,
    /// Avancement de l'analyse en cours (fichier annoncé, compteurs),
    /// remonté au fil de l'eau par le worker. `None` : aucune analyse.
    pub live: Option<ScanProgress>,
    /// Début de l'analyse en cours (compteur de temps de l'écran).
    pub scan_started: Option<Instant>,
}

impl Default for ClamUi {
    fn default() -> Self {
        ClamUi {
            daemon: None,
            daemon_at: None,
            freshclam: None,
            freshclam_at: None,
            db: None,
            db_at: None,
            scan_path: String::new(),
            picking: false,
            last_scan: None,
            client_missing: false,
            live: None,
            scan_started: None,
        }
    }
}

/// Formulaire de connexion.
pub struct ConnectForm {
    pub mode_ssh: bool,
    pub profile_name: Option<String>,
    pub host: String,
    pub port: String,
    pub user: String,
    pub auth_key: bool,
    pub password: String,
    pub key_path: String,
    pub passphrase: String,
    pub use_sudo: bool,
    pub sudo_password: String,
    pub save_name: String,
    /// Le panneau « Options de connexion » est-il déplié ?
    pub show_options: bool,
}

impl Default for ConnectForm {
    fn default() -> Self {
        ConnectForm {
            mode_ssh: false,
            profile_name: None,
            host: String::new(),
            port: "22".into(),
            user: String::new(),
            auth_key: false,
            password: String::new(),
            key_path: String::new(),
            passphrase: String::new(),
            use_sudo: false,
            sudo_password: String::new(),
            save_name: String::new(),
            show_options: false,
        }
    }
}

/// Formulaire d'ajout de règle.
pub struct AddRuleForm {
    pub action: RuleAction,
    pub dir: NewRuleDir,
    pub port: String,
    pub proto: Proto,
    pub from_addr: String,
    pub to_addr: String,
    pub insert_at: String,
    pub comment: String,
    pub use_profile: bool,
    pub profile: Option<String>,
}

impl Default for AddRuleForm {
    fn default() -> Self {
        AddRuleForm {
            action: RuleAction::Allow,
            dir: NewRuleDir::In,
            port: String::new(),
            proto: Proto::Tcp,
            from_addr: String::new(),
            to_addr: String::new(),
            insert_at: String::new(),
            comment: String::new(),
            use_profile: false,
            profile: None,
        }
    }
}

impl AddRuleForm {
    /// Construit la règle validée, ou l'erreur localisable.
    pub fn to_new_rule(&self) -> Result<NewRule, FormError> {
        if self.use_profile {
            let Some(profile) = &self.profile else {
                return Err(FormError::ChooseProfile);
            };
            return Ok(NewRule {
                action: self.action,
                dir: self.dir,
                port: None,
                proto: Proto::Any,
                from_addr: None,
                to_addr: None,
                app_profile: Some(profile.clone()),
                insert_at: self.parse_insert_at()?,
                comment: self.comment_text(),
            });
        }
        let port = self.port.trim();
        if port.is_empty() {
            return Err(FormError::PortRequired);
        }
        if !bastion_core::ufw::is_valid_port_spec(port) {
            return Err(FormError::InvalidPort);
        }
        let from = self.from_addr.trim();
        if !from.is_empty() && !bastion_core::ufw::is_valid_addr(from) {
            return Err(FormError::InvalidSource);
        }
        let to = self.to_addr.trim();
        if !to.is_empty() && !bastion_core::ufw::is_valid_addr(to) {
            return Err(FormError::InvalidDestination);
        }
        Ok(NewRule {
            action: self.action,
            dir: self.dir,
            port: Some(port.to_string()),
            proto: self.proto,
            from_addr: non_empty(&self.from_addr),
            to_addr: non_empty(&self.to_addr),
            app_profile: None,
            insert_at: self.parse_insert_at()?,
            comment: self.comment_text(),
        })
    }

    fn parse_insert_at(&self) -> Result<Option<u32>, FormError> {
        let s = self.insert_at.trim();
        if s.is_empty() {
            return Ok(None);
        }
        s.parse::<u32>()
            .ok()
            .filter(|n| *n >= 1)
            .map(Some)
            .ok_or(FormError::BadInsert)
    }

    fn comment_text(&self) -> Option<String> {
        let c = self.comment.trim();
        if c.is_empty() {
            None
        } else {
            Some(c.to_string())
        }
    }

    /// Aperçu exact de la commande (police mono), ou de l'erreur.
    pub fn preview(&self, t: &Tr) -> String {
        match self.to_new_rule() {
            Ok(rule) => match bastion_core::ufw::build_rule_args(&rule) {
                Ok(args) => {
                    let mut s = String::from("ufw");
                    for a in args {
                        s.push(' ');
                        s.push_str(&bastion_core::exec::quote_shell(&a));
                    }
                    s
                }
                Err(e) => t.localize_error(&e),
            },
            Err(e) => format!("— {}", t.form_error(e)),
        }
    }
}

fn non_empty(s: &str) -> Option<String> {
    let t = s.trim();
    if t.is_empty() {
        None
    } else {
        Some(t.to_string())
    }
}

/// Présence des outils sur la cible connectée, telle que la sonde
/// `--version` la rapporte (lecture seule, valable en local comme en SSH).
#[derive(Debug, Clone, Default)]
pub struct ToolsUi {
    pub ufw: ToolStatus,
    pub f2b: ToolStatus,
    pub clam: ToolStatus,
}

impl ToolsUi {
    pub fn get(&self, service: Service) -> &ToolStatus {
        match service {
            Service::Ufw => &self.ufw,
            Service::Fail2ban => &self.f2b,
            Service::Clamav => &self.clam,
        }
    }

    pub fn set(&mut self, service: Service, status: ToolStatus) {
        match service {
            Service::Ufw => self.ufw = status,
            Service::Fail2ban => self.f2b = status,
            Service::Clamav => self.clam = status,
        }
    }

    /// Le service est-il absent de la cible ?
    pub fn missing(&self, service: Service) -> bool {
        self.get(service).is_missing()
    }

    /// Version mesurée, si l'outil est présent.
    pub fn version(&self, service: Service) -> Option<&str> {
        self.get(service).version()
    }
}

/// Part de processeur laissée à une analyse plafonnée, en pour cent.
/// `clamscan` n'utilise qu'un flux : 70 % d'un cœur, c'est 70 % de ce qu'il
/// peut prendre, et 11 cœurs restent libres sur une machine à 12.
pub const SCAN_CPU_CAP: u8 = 70;

/// Nom d'affichage d'un service (marques : non traduites).
pub fn service_label(service: Service) -> &'static str {
    match service {
        Service::Ufw => "UFW",
        Service::Fail2ban => "Fail2Ban",
        Service::Clamav => "ClamAV",
    }
}

pub struct GuiApp {
    pub worker: WorkerHandle,
    pub cfg: AppConfig,
    pub lang: Lang,
    pub tr: &'static Tr,
    pub screen: Screen,
    pub phase: ConnPhase,
    pub conn_desc: String,
    pub expect_disconnect: bool,
    pub last_refresh_sent: Option<Instant>,
    /// Thème effectivement appliqué (résolution de « Système »).
    pub resolved_theme: crate::config::ThemeKind,
    /// Dernier choix de thème vu (pour détecter un changement manuel).
    pub last_cfg_theme: crate::config::ThemeKind,
    pub last_theme_check: Instant,
    pub pending: HashMap<u64, Pending>,
    pub next_id: u64,
    pub journal: VecDeque<LogEntry>,
    pub filter: crate::app::LogFilter,
    pub toasts: Toasts,
    pub modal: Option<Modal>,
    pub firewall: FirewallUi,
    pub f2b: F2bUi,
    pub clam: ClamUi,
    /// Écran Entretien (diagnostic et routines de nettoyage).
    pub maint: MaintUi,
    pub maint_tr: &'static MaintTr,
    pub form: ConnectForm,
    pub add_form: AddRuleForm,
    /// Le composeur de règle est-il ouvert ?
    pub add_form_open: bool,
    /// Le champ « port » doit prendre le focus à la prochaine frame.
    pub focus_port: bool,
    pub probe: (Option<String>, Option<String>),
    /// Présence des outils sur la cible *connectée* (sonde `--version`).
    pub tools: ToolsUi,
    /// Port SSH à préserver lors de l'installation d'UFW (22 en local).
    pub ssh_port: u16,
    /// Installation en cours (service, début) : roue et verrouillage.
    pub install: Option<(Service, Instant)>,
    /// Logo Bastion (rasterisé, sans loader d'image externe).
    pub logo: egui::TextureHandle,
    pub status_msg: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFilter {
    All,
    Errors,
    Fw,
    F2b,
}

impl GuiApp {
    pub fn new(cc: &eframe::CreationContext) -> GuiApp {
        crate::fonts::install(&cc.egui_ctx);
        let cfg = AppConfig::load();
        let worker = WorkerHandle::spawn();
        let app = GuiApp::build(&cc.egui_ctx, cfg, worker);
        app.worker.send(Job::ProbeLocalTools);
        app
    }

    /// Construit l'état à partir d'un contexte egui et d'un worker déjà créés.
    /// Séparé de [`GuiApp::new`] pour permettre le rendu hors écran
    /// (`src/snapshots.rs`, tests uniquement).
    pub(crate) fn build(ctx: &egui::Context, cfg: AppConfig, worker: WorkerHandle) -> GuiApp {
        let lang = cfg.language;
        let t = tr(lang);
        crate::theme::apply(ctx, cfg.theme, cfg.font_scale);
        let resolved_theme = crate::theme::resolve(cfg.theme);
        let last_cfg_theme = cfg.theme;
        let logo = ctx.load_texture(
            "bastion-logo",
            egui::ColorImage::from_rgba_unmultiplied(
                [64, 64],
                include_bytes!("../../../assets/icon64.rgba"),
            ),
            egui::TextureOptions::LINEAR,
        );

        GuiApp {
            worker,
            cfg,
            lang,
            tr: t,
            screen: Screen::Connect,
            phase: ConnPhase::Disconnected,
            conn_desc: String::new(),
            expect_disconnect: false,
            last_refresh_sent: None,
            resolved_theme,
            last_cfg_theme,
            last_theme_check: Instant::now(),
            logo,
            pending: HashMap::new(),
            next_id: 1,
            journal: VecDeque::with_capacity(JOURNAL_CAP),
            filter: LogFilter::All,
            toasts: Toasts::default(),
            modal: None,
            firewall: FirewallUi {
                status: None,
                status_at: None,
                rules: Vec::new(),
                rules_at: None,
                profiles: Vec::new(),
                search: String::new(),
                show_raw: false,
                ufw_service: None,
                ufw_service_at: None,
            },
            maint: MaintUi::default(),
            maint_tr: maint(lang),
            clam: ClamUi::default(),
            f2b: F2bUi {
                global: None,
                global_at: None,
                service: None,
                service_at: None,
                jail_infos: HashMap::new(),
                selected_jail: None,
                banned_all: None,
                ban_input: String::new(),
                jail_filter: String::new(),
                policy: None,
                policy_at: None,
            },
            form: ConnectForm::default(),
            add_form: AddRuleForm::default(),
            add_form_open: false,
            focus_port: false,
            probe: (None, None),
            tools: ToolsUi::default(),
            ssh_port: 22,
            install: None,
            status_msg: String::new(),
        }
    }

    /// Changement de langue : traductions + titre de fenêtre.
    pub fn set_language(&mut self, ctx: &egui::Context, lang: Lang) {
        self.lang = lang;
        self.cfg.language = lang;
        self.cfg.save();
        self.tr = tr(lang);
        self.maint_tr = maint(lang);
        // Les messages mémorisés appartiennent à l'ancienne langue : on
        // réarme, sinon une erreur traduite passerait sous silence.
        self.toasts.unmute_all();
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(self.tr.window_title.to_string()));
    }

    // ── Envoi d'opérations ────────────────────────────────────────────────
    pub fn next_op_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn send_op(&mut self, pending: Pending, op: Op) {
        let id = self.next_op_id();
        self.pending.insert(id, pending);
        self.worker.send(Job::Op { id, op });
    }

    /// Actualisation demandée par l'utilisateur (bouton, Ctrl+R) : elle
    /// réarme les notifications d'erreur qu'il avait fermées, car il demande
    /// explicitement à réexaminer l'état.
    pub fn refresh_all_manual(&mut self) {
        self.toasts.unmute_all();
        self.refresh_all();
        self.probe_tools();
        self.f2b_policy_probe();
    }

    pub fn refresh_all(&mut self) {
        self.last_refresh_sent = Some(Instant::now());
        self.send_op(Pending::RefreshStatus, Op::UfwStatus);
        self.send_op(Pending::RefreshRules, Op::UfwRules);
        self.send_op(Pending::RefreshF2b, Op::F2bStatus);
        self.send_op(Pending::RefreshService, Op::ServiceState);
        self.send_op(Pending::RefreshUfwService, Op::UfwServiceState);
        self.send_op(Pending::ClamServices, Op::ClamServicesState);
        if let Some(jail) = self.f2b.selected_jail.clone() {
            self.send_op(Pending::RefreshJail, Op::F2bJail { jail });
        }
    }

    /// Port SSH à laisser ouvert pour ne pas couper l'administration.
    pub fn ssh_port_or_22(&self) -> u16 {
        if self.ssh_port == 0 {
            22
        } else {
            self.ssh_port
        }
    }

    // ── Présence des services et installation ─────────────────────────────
    /// Sonde les trois outils sur la cible (3 commandes `--version`).
    pub fn probe_tools(&mut self) {
        if self.phase != ConnPhase::Connected {
            return;
        }
        for service in [Service::Ufw, Service::Fail2ban, Service::Clamav] {
            self.probe_tool(service.tool());
        }
    }

    fn probe_tool(&mut self, tool: Tool) {
        self.send_op(Pending::ProbeTool(tool), Op::ProbeTool { tool });
    }

    /// Ouvre la confirmation d'installation d'un service absent.
    pub fn install_request(&mut self, service: Service) {
        if self.phase != ConnPhase::Connected || self.installing() {
            return;
        }
        let label = service_label(service);
        // Tous les paquets annoncés, complémentaires compris (`clamdscan`).
        let packages = service.all_packages().join(", ");
        let body = self
            .tr
            .svc_confirm_body(service, &packages, self.ssh_port_or_22());
        self.modal = Some(Modal::Confirm(ConfirmData {
            title: self.tr.svc_confirm_title(label),
            body,
            confirm_label: self.tr.svc_install_btn.to_string(),
            kind: ConfirmKind::Install { service },
        }));
    }

    /// Lance l'installation confirmée.
    pub fn install_start(&mut self, service: Service) {
        if self.phase != ConnPhase::Connected || self.installing() {
            return;
        }
        let ssh_port = self.ssh_port_or_22();
        self.install = Some((service, Instant::now()));
        self.send_op(
            Pending::Install(service),
            Op::InstallService { service, ssh_port },
        );
    }

    /// Y a-t-il une installation en cours ?
    pub fn installing(&self) -> bool {
        self.install.is_some()
    }

    // ── Politique Fail2Ban recommandée ────────────────────────────────────
    /// La politique recommandée s'applique-t-elle réellement ? (`None` :
    /// valeurs inconnues, par exemple prison sshd absente.)
    pub fn f2b_policy_applied(&self) -> Option<bool> {
        self.f2b
            .policy
            .as_ref()
            .filter(|p| p.complete())
            .map(|p| p.conforms())
    }

    /// Relit les valeurs effectives de la prison sshd (lecture seule).
    pub fn f2b_policy_probe(&mut self) {
        if self.phase != ConnPhase::Connected {
            return;
        }
        self.send_op(
            Pending::PolicyState,
            Op::F2bJail {
                jail: jail::JAIL_SSHD.to_string(),
            },
        );
    }

    /// Ouvre la confirmation d'application de la politique.
    ///
    /// Réservée à la machine locale : le fichier de configuration système ne
    /// s'écrit jamais à travers le réseau.
    pub fn f2b_policy_request(&mut self) {
        if self.phase != ConnPhase::Connected || !self.is_local_target() {
            return;
        }
        self.modal = Some(Modal::Confirm(ConfirmData {
            title: self.tr.f2b_policy_confirm_title.to_string(),
            body: self.tr.f2b_policy_confirm_body(jail::JAIL_PATH),
            confirm_label: self.tr.f2b_policy_apply_btn.to_string(),
            kind: ConfirmKind::F2bPolicy,
        }));
    }

    /// Dépose la politique recommandée puis redémarre Fail2Ban.
    pub fn f2b_policy_apply(&mut self) {
        if self.phase != ConnPhase::Connected {
            return;
        }
        self.send_op(Pending::F2bPolicy, Op::F2bPolicy);
    }

    /// Après installation : re-sonde l'outil et recharge les données de
    /// l'écran concerné.
    fn post_install_refresh(&mut self, service: Service) {
        match service {
            Service::Ufw => {
                self.send_op(Pending::RefreshStatus, Op::UfwStatus);
                self.send_op(Pending::RefreshRules, Op::UfwRules);
                self.send_op(Pending::RefreshUfwService, Op::UfwServiceState);
            }
            Service::Fail2ban => {
                self.send_op(Pending::RefreshF2b, Op::F2bStatus);
                self.send_op(Pending::RefreshService, Op::ServiceState);

            }
            Service::Clamav => {
                self.send_op(Pending::ClamServices, Op::ClamServicesState);
                self.send_op(Pending::ClamDb, Op::ClamDbInfo);
            }
        }
        self.probe_tool(service.tool());
    }

    pub fn is_refreshing(&self) -> bool {
        self.pending
            .values()
            .any(|p| matches!(p, Pending::RefreshStatus | Pending::RefreshRules | Pending::RefreshF2b | Pending::RefreshService | Pending::RefreshUfwService | Pending::RefreshJail | Pending::ClamServices))
    }

    // ── Entretien ─────────────────────────────────────────────────────────
    /// La cible est-elle cette machine ? (corbeille et caches locaux)
    pub fn is_local_target(&self) -> bool {
        self.phase == ConnPhase::Connected && !self.conn_desc.starts_with("SSH")
    }

    /// Mesure l'occupation de la cible (lecture seule). Ne bloque pas : le
    /// résultat arrive par le worker.
    pub fn maint_diag_now(&mut self) {
        if self.phase != ConnPhase::Connected || self.maint.current.is_some() {
            return;
        }
        self.send_op(Pending::MaintDiag, Op::MaintDiag);
        self.maint_refresh_local();
    }

    /// (Re)mesure la corbeille et les caches — seulement en local.
    pub fn maint_refresh_local(&mut self) {
        if self.is_local_target() {
            self.worker.send(Job::MaintLocalSizes);
        }
    }

    /// Lance une sélection d'éléments.
    ///
    /// La sélection est réordonnée selon [`MaintItem::all`] : l'ordre des
    /// commandes ne dépend jamais de l'ordre des clics, et un élément
    /// inconnu de la cible (nettoyage utilisateur hors session locale) est
    /// simplement ignoré.
    pub fn maint_start_items(&mut self, items: Vec<MaintItem>) {
        if self.phase != ConnPhase::Connected || self.maint.current.is_some() {
            return;
        }
        let list: Vec<MaintItem> = MaintItem::all(self.is_local_target())
            .into_iter()
            .filter(|i| items.contains(i))
            .collect();
        if list.is_empty() {
            return;
        }
        self.maint_prepare();
        self.maint.seq_total = list.len();
        self.maint.queue = list.into();
        self.maint_advance();
    }

    /// Prépare une nouvelle passe : la mesure courante devient la référence
    /// « avant », l'historique d'étapes est vidé.
    fn maint_prepare(&mut self) {
        self.maint.before = self
            .maint
            .diag
            .clone()
            .map(|d| (d, self.maint.local));
        self.maint.after = None;
        self.maint.outcomes.clear();
        self.maint.errors.clear();
        self.maint.queue.clear();
        self.maint.awaiting_after = false;
    }

    fn maint_run_item(&mut self, item: MaintItem) {
        self.maint.current = Some(item);
        self.maint.started = Some(Instant::now());
        match item {
            MaintItem::Core(task) => self.send_op(
                Pending::MaintRun(item),
                Op::MaintRun {
                    task,
                    retention: self.maint.retention,
                },
            ),
            MaintItem::Local(task) => {
                self.worker.send(Job::MaintLocalClean { task });
            }
        }
    }

    /// Passe à la routine suivante, ou termine la passe.
    fn maint_advance(&mut self) {
        if self.maint.current.is_some() {
            return;
        }
        match self.maint.queue.pop_front() {
            Some(item) => self.maint_run_item(item),
            None => self.maint_finish_pass(),
        }
    }

    /// Fin de passe : mesure « après » et bilan.
    fn maint_finish_pass(&mut self) {
        if self.maint.outcomes.is_empty() {
            return;
        }
        let freed: u64 = self.maint.outcomes.iter().filter_map(|o| o.freed).sum();
        let n = self.maint.outcomes.len();
        let errors = self
            .maint
            .outcomes
            .iter()
            .map(|o| o.errors.len())
            .sum::<usize>();
        if freed > 0 {
            let size = self.maint_tr.size(freed);
            let msg = self.maint_tr.toast_done(&size);
            if errors == 0 {
                self.success(&msg);
            } else {
                self.status_msg = msg;
            }
        }
        self.maint.awaiting_after = true;
        self.maint.seq_total = n;
        self.maint_diag_now();
    }

    /// Enregistre la fin d'une routine, puis enchaîne.
    fn maint_complete(
        &mut self,
        item: MaintItem,
        freed: Option<u64>,
        summary: String,
        errors: Vec<String>,
    ) {
        self.maint.current = None;
        self.maint.started = None;
        for e in &errors {
            self.maint.errors.push(e.clone());
        }
        if !errors.is_empty() {
            self.toasts.error(errors[0].clone());
            self.status_msg = errors[0].clone();
        }
        self.maint.outcomes.push(MaintOutcome {
            item,
            freed,
            summary,
            errors,
        });
        self.maint_advance();
    }

    /// Libellé localisé d'une routine.
    pub fn maint_label(&self, item: MaintItem) -> &'static str {
        maint_label(self.maint_tr, item)
    }

    pub fn maint_desc(&self, item: MaintItem) -> &'static str {
        maint_desc(self.maint_tr, item)
    }

    // ── Journal / messages ────────────────────────────────────────────────
    pub fn push_journal(&mut self, entry: LogEntry) {
        while self.journal.len() >= JOURNAL_CAP {
            self.journal.pop_front();
        }
        self.journal.push_back(entry);
    }

    /// Erreur issue d'une actualisation en arrière-plan : notifiée une seule
    /// fois. Si l'utilisateur ferme le toast, la même erreur n'est plus
    /// réaffichée tant qu'il n'a pas réexaminé l'état (actualisation demandée,
    /// reconnexion) — sinon elle reviendrait à chaque cycle de 5 s.
    fn toast_error_background(&mut self, msg: String) {
        self.toasts.error_refresh(msg.clone());
        self.status_msg = msg;
    }

    // ── Événements du worker ──────────────────────────────────────────────
    pub fn apply_event(&mut self, ev: Event) {
        match ev {
            Event::Connected { desc } => {
                self.phase = ConnPhase::Connected;
                self.conn_desc = desc;
                self.form.password.clear();
                self.form.passphrase.clear();
                self.form.sudo_password.clear();
                self.modal = None;
                self.add_form_open = false;
                self.focus_port = false;
                self.screen = Screen::Firewall;
                self.toasts.unmute_all();
                self.toasts.success(self.tr.toast_connected.to_string());
                self.tools = ToolsUi::default();
                self.refresh_all();
                self.probe_tools();
                self.f2b_policy_probe();
            }
            Event::ConnectFailed { reason } => {
                self.phase = ConnPhase::Disconnected;
                if let Some(Modal::HostKey(ctx)) = &self.modal {
                    if ctx.fingerprint.is_empty() {
                        self.modal = None;
                    }
                }
                self.toasts.error(self.tr.conn_failed(&reason));
            }
            Event::HostKeyUnknown { fingerprint, .. } => {
                self.phase = ConnPhase::Disconnected;
                if let Some(Modal::HostKey(ctx)) = &mut self.modal {
                    ctx.fingerprint = fingerprint;
                }
            }
            Event::HostKeyChanged { new, old, .. } => {
                self.phase = ConnPhase::Disconnected;
                if let Some(Modal::HostKey(ctx)) = &mut self.modal {
                    ctx.fingerprint = new;
                    ctx.old = Some(old);
                }
            }
            Event::Disconnected { reason } => {
                let initiated = self.expect_disconnect;
                self.expect_disconnect = false;
                self.phase = ConnPhase::Disconnected;
                self.conn_desc.clear();
                // Une routine en vol ne recevra plus de résultat : on remet
                // l'écran Entretien dans un état cohérent.
                self.maint.current = None;
                self.maint.started = None;
                self.maint.queue.clear();
                self.maint.awaiting_after = false;
                self.install = None;
                self.tools = ToolsUi::default();
                self.f2b.policy = None;
                self.f2b.policy_at = None;
                // Aucune opération en vol ne rendra plus de résultat : garder
                // ses entrées figerait les indicateurs « en cours » et
                // l'avancement d'analyse pour toujours.
                self.pending.clear();
                self.clam.live = None;
                if initiated {
                    self.toasts.info(self.tr.toast_disconnected.to_string());
                } else {
                    self.toasts.error(self.tr.conn_lost(&reason));
                }
            }
            Event::OpDone { id, result } => {
                if let Some(pending) = self.pending.remove(&id) {
                    self.apply_op_result(pending, result);
                }
            }
            Event::ScanProgress { id, progress } => {
                // Seules les analyses en cours sont suivies : une trame
                // retardataire ne doit pas repeindre un écran au repos.
                if matches!(self.pending.get(&id), Some(Pending::ClamScan)) {
                    self.clam.live = Some(progress);
                }
            }
            Event::Log(entry) => self.push_journal(entry),
            Event::ProbeLocalTools { ufw, fail2ban } => self.probe = (ufw, fail2ban),
            Event::MaintLocalSizes(sizes) => {
                self.maint.local = sizes;
                self.maint.local_at = Some(Instant::now());
                if let Some(after) = &mut self.maint.after {
                    after.1 = sizes;
                }
            }
            Event::MaintLocalClean { task, result } => {
                let item = MaintItem::Local(task);
                match result {
                    Ok(report) => {
                        // Transparence : une action locale n'exécute aucune
                        // commande, mais elle est journalisée comme les autres.
                        let entry = LogEntry {
                            at: std::time::SystemTime::now(),
                            command: task.describe().to_string(),
                            ok: report.errors.is_empty(),
                            code: if report.errors.is_empty() { 0 } else { 1 },
                            detail: format!(
                                "{} élément(s), {} libérés",
                                report.removed,
                                self.maint_tr.size(report.freed_bytes)
                            ),
                        };
                        crate::worker::journal_persist(&entry);
                        self.push_journal(entry);
                        let summary = self.maint_label(item).to_string();
                        self.maint_complete(
                            item,
                            Some(report.freed_bytes),
                            format!(
                                "{} — {} élément(s)",
                                summary,
                                report.removed
                            ),
                            report.errors,
                        );
                    }
                    Err(e) => self.maint_complete(item, None, self.maint_label(item).to_string(), vec![e]),
                }
            }
            Event::FolderPicked(Some(path)) => {
                self.clam.picking = false;
                self.clam.scan_path = path;
            }
            Event::FolderPicked(None) => {
                self.clam.picking = false;
            }
        }
    }

    fn apply_op_result(&mut self, pending: Pending, result: Result<OpResult, bastion_core::CoreError>) {
        match result {
            Ok(res) => self.apply_op_ok(pending, res),
            Err(e) => self.apply_op_err(pending, e),
        }
    }

    fn apply_op_ok(&mut self, pending: Pending, res: OpResult) {
        match pending {
            Pending::RefreshStatus => {
                if let OpResult::FirewallStatus(s) = res {
                    self.firewall.status = Some(*s);
                    self.firewall.status_at = Some(Instant::now());
                }
            }
            Pending::RefreshRules => {
                if let OpResult::Rules(r) = res {
                    self.firewall.rules = r;
                    self.firewall.rules_at = Some(Instant::now());
                }
            }
            Pending::RefreshProfiles => {
                if let OpResult::AppProfiles(p) = res {
                    self.firewall.profiles = p;
                }
            }
            Pending::RefreshF2b => {
                if let OpResult::F2bGlobal(g) = res {
                    if let Some(sel) = &self.f2b.selected_jail {
                        if !g.jails.contains(sel) {
                            self.f2b.selected_jail = None;
                        }
                    }
                    self.f2b.global = Some(*g);
                    self.f2b.global_at = Some(Instant::now());
                }
            }
            Pending::RefreshService => {
                if let OpResult::Text(t) = res {
                    self.f2b.service = Some(t);
                    self.f2b.service_at = Some(Instant::now());
                }
            }
            Pending::RefreshUfwService => {
                if let OpResult::Text(s) = res {
                    self.firewall.ufw_service = Some(s);
                    self.firewall.ufw_service_at = Some(Instant::now());
                }
            }
            Pending::RefreshJail => {
                if let OpResult::F2bJail(j) = res {
                    self.f2b.jail_infos.insert(j.name.clone(), (*j, Instant::now()));
                }
            }
            Pending::Enable => {
                self.success(self.tr.toast_fw_enabled);
                self.send_op(Pending::RefreshStatus, Op::UfwStatus);
                self.send_op(Pending::RefreshRules, Op::UfwRules);
            }
            Pending::Disable => {
                self.success(self.tr.toast_fw_disabled);
                self.send_op(Pending::RefreshStatus, Op::UfwStatus);
            }
            Pending::Reload => {
                self.success(self.tr.toast_fw_reloaded);
                self.send_op(Pending::RefreshStatus, Op::UfwStatus);
                self.send_op(Pending::RefreshRules, Op::UfwRules);
            }
            Pending::Reset => {
                self.success(self.tr.toast_fw_reset);
                self.refresh_all();
            }
            Pending::Policy(dir) => {
                let msg = self.tr.policy_applied(dir);
                self.success(&msg);
                self.send_op(Pending::RefreshStatus, Op::UfwStatus);
                self.send_op(Pending::RefreshRules, Op::UfwRules);
            }
            Pending::Logging => {
                self.success(self.tr.toast_logging_applied);
                self.send_op(Pending::RefreshStatus, Op::UfwStatus);
            }
            Pending::AddRule => {
                self.add_form_open = false;
                self.focus_port = false;
                self.success(self.tr.toast_rule_added);
                self.send_op(Pending::RefreshStatus, Op::UfwStatus);
                self.send_op(Pending::RefreshRules, Op::UfwRules);
            }
            Pending::DeleteRule => {
                self.success(self.tr.toast_rule_deleted);
                self.send_op(Pending::RefreshStatus, Op::UfwStatus);
                self.send_op(Pending::RefreshRules, Op::UfwRules);
            }
            Pending::Report => {
                if let OpResult::Report(text) = res {
                    self.modal = Some(Modal::Report(text));
                }
            }
            Pending::Ban { jail, ip } => {
                self.toasts.success_undo(
                    self.tr.ip_banned_toast(&ip, &jail),
                    ToastAction::Reunban { jail: jail.clone(), ip },
                );
                self.send_op(Pending::RefreshJail, Op::F2bJail { jail });
                self.send_op(Pending::RefreshF2b, Op::F2bStatus);
            }
            Pending::Unban { jail, ip } => {
                self.toasts.success_undo(
                    self.tr.ip_unbanned_toast(&ip, &jail),
                    ToastAction::Reban { jail: jail.clone(), ip },
                );
                self.send_op(Pending::RefreshJail, Op::F2bJail { jail });
                self.send_op(Pending::RefreshF2b, Op::F2bStatus);
            }
            Pending::BannedAll => {
                if let OpResult::BannedAll(b) = res {
                    let total: usize = b.iter().map(|(_, ips)| ips.len()).sum();
                    let mut text = format!("{}\n", self.tr.banned_list_title);
                    for (jail, ips) in &b {
                        if ips.is_empty() {
                            continue;
                        }
                        text.push_str(&format!("\n{} ({}):\n", jail, ips.len()));
                        for ip in ips {
                            text.push_str(&format!("  {ip}\n"));
                        }
                    }
                    if total == 0 {
                        text.push_str(&format!("\n{}", self.tr.no_banned));
                    }
                    self.f2b.banned_all = Some(b);
                    self.modal = Some(Modal::Logs {
                        title: self.tr.all_ips_btn.to_string(),
                        text,
                    });
                }
            }
            Pending::Service(action) => {
                let msg = match action {
                    ServiceAction::Start => self.tr.toast_service_started,
                    ServiceAction::Stop => self.tr.toast_service_stopped,
                    ServiceAction::Restart => self.tr.toast_service_restarted,
                    ServiceAction::ReloadOrRestart => self.tr.toast_service_reloaded,
                };
                self.success(msg);
                self.send_op(Pending::RefreshService, Op::ServiceState);
                self.send_op(Pending::RefreshF2b, Op::F2bStatus);
                if let Some(jail) = self.f2b.selected_jail.clone() {
                    self.send_op(Pending::RefreshJail, Op::F2bJail { jail });
                }
            }
            Pending::UfwService(action) => {
                let msg = match action {
                    ServiceAction::Start => self.tr.toast_ufw_service_started,
                    ServiceAction::Stop => self.tr.toast_ufw_service_stopped,
                    ServiceAction::Restart => self.tr.toast_ufw_service_restarted,
                    ServiceAction::ReloadOrRestart => self.tr.toast_ufw_service_restarted,
                };
                self.success(msg);
                self.send_op(Pending::RefreshUfwService, Op::UfwServiceState);
                self.send_op(Pending::RefreshStatus, Op::UfwStatus);
                self.send_op(Pending::RefreshRules, Op::UfwRules);
            }
            Pending::ReloadJail => {
                self.success(self.tr.toast_jail_reloaded);
                self.send_op(Pending::RefreshService, Op::ServiceState);
                self.send_op(Pending::RefreshF2b, Op::F2bStatus);
                if let Some(jail) = self.f2b.selected_jail.clone() {
                    self.send_op(Pending::RefreshJail, Op::F2bJail { jail });
                }
            }
            Pending::Logs => {
                if let OpResult::Text(text) = res {
                    self.modal = Some(Modal::Logs {
                        title: self.tr.service_log_btn.to_string(),
                        text,
                    });
                }
            }
            Pending::ClamServices => {
                if let OpResult::ClamServices(daemon, freshclam) = res {
                    self.clam.daemon = Some(daemon);
                    self.clam.freshclam = Some(freshclam);
                    self.clam.daemon_at = Some(Instant::now());
                    self.clam.freshclam_at = Some(Instant::now());
                }
            }
            Pending::ClamService { unit, action } => {
                let msg = match action {
                    ServiceAction::Start => self.tr.clam_service_started,
                    ServiceAction::Stop => self.tr.clam_service_stopped,
                    _ => self.tr.clam_service_restarted,
                };
                self.success(msg);
                self.send_op(Pending::ClamServices, Op::ClamServicesState);
                let _ = unit;
            }
            Pending::ClamDb => {
                if let OpResult::ClamDb(db) = res {
                    self.clam.db = Some(*db);
                    self.clam.db_at = Some(Instant::now());
                }
            }
            Pending::ClamUpdate => {
                self.success(self.tr.clam_update_toast);
                self.send_op(Pending::ClamServices, Op::ClamServicesState);
                self.send_op(Pending::ClamDb, Op::ClamDbInfo);
            }
            Pending::ClamScan => {
                self.clam.scan_started = None;
                self.clam.live = None;
                if let OpResult::ClamScanResult(r) = res {
                    self.clam.last_scan = Some((r.infected.clone(), Instant::now()));
                    // Analyse demandée au démon mais faite en autonome : son
                    // client manque (paquet `clamdscan`). On le signale à
                    // l'écran Antivirus, qui propose de l'installer.
                    self.clam.client_missing =
                        !r.via_daemon && self.clam.daemon.as_deref() == Some("active");
                    if r.infected.is_empty() {
                        self.success(self.tr.clam_scan_clean_toast);
                    } else {
                        let n = r.infected.len();
                        self.toasts.success(self.tr.clam_scan_infected_toast(n));
                        self.status_msg = self.tr.clam_scan_infected_toast(n);
                        let mut text = String::new();
                        for (path, virus) in &r.infected {
                            text.push_str(&format!("{path} — {virus}\n"));
                        }
                        self.modal = Some(Modal::Logs {
                            title: self.tr.clam_scan_found_title.to_string(),
                            text,
                        });
                    }
                }
            }
            Pending::ClamLogs => {
                if let OpResult::Text(text) = res {
                    self.modal = Some(Modal::Logs {
                        title: self.tr.nav_clamav.to_string(),
                        text,
                    });
                }
            }
            Pending::MaintDiag => {
                if let OpResult::MaintDiag(d) = res {
                    let diag = *d;
                    if self.maint.awaiting_after {
                        self.maint.after = Some((diag.clone(), self.maint.local));
                        self.maint.awaiting_after = false;
                    } else if self.maint.before.is_none() {
                        // Premier diagnostic : il devient la référence « avant ».
                        self.maint.before = Some((diag.clone(), self.maint.local));
                    }
                    self.maint.diag = Some(diag);
                    self.maint.diag_at = Some(Instant::now());
                }
            }
            Pending::MaintRun(item) => {
                if let OpResult::MaintReport(r) = res {
                    let summary = match r.freed_bytes {
                        Some(b) => format!(
                            "{} — {}",
                            self.maint_label(item),
                            self.maint_tr.freed(&bastion_core::maintenance::human_bytes(b))
                        ),
                        None => self.maint_label(item).to_string(),
                    };
                    self.maint_complete(item, r.freed_bytes, summary, r.errors);
                } else {
                    self.maint_complete(item, None, self.maint_label(item).to_string(), Vec::new());
                }
            }
            Pending::PolicyState => {
                if let OpResult::F2bJail(j) = res {
                    let jail = *j;
                    self.f2b.policy = Some(PolicyValues {
                        bantime: jail.bantime.as_deref().and_then(jail::parse_seconds),
                        findtime: jail.findtime.as_deref().and_then(jail::parse_seconds),
                        maxretry: jail.maxretry.as_deref().and_then(jail::parse_seconds),
                    });
                    self.f2b.policy_at = Some(Instant::now());
                    self.f2b
                        .jail_infos
                        .entry(jail.name.clone())
                        .or_insert((jail, Instant::now()));
                }
            }
            Pending::F2bPolicy => {
                self.success(self.tr.f2b_policy_done);
                self.send_op(Pending::RefreshF2b, Op::F2bStatus);
                self.send_op(Pending::RefreshService, Op::ServiceState);
                self.f2b_policy_probe();
            }
            Pending::ProbeTool(tool) => {
                if let OpResult::ToolStatus(st) = res {
                    self.tools.set(tool.service(), st);
                    // En local, la pastille de version de la connexion suit
                    // la sonde (utile juste après une installation).
                    if self.is_local_target() {
                        if let Some(v) = self.tools.version(tool.service()).map(str::to_string) {
                            match tool {
                                Tool::Ufw => self.probe.0 = Some(v),
                                Tool::Fail2ban => self.probe.1 = Some(v),
                                Tool::Clamav => {}
                            }
                        }
                    }
                }
            }
            Pending::Install(_) => {
                self.install = None;
                if let OpResult::InstallReport(r) = res {
                    let label = service_label(r.service);
                    match r.error() {
                        Some(detail) if !r.complete() => {
                            let msg = self.tr.svc_install_failed(&detail);
                            self.toasts.error(msg.clone());
                            self.status_msg = msg;
                        }
                        _ => {
                            let msg = self.tr.svc_install_done(label);
                            self.success(&msg);
                        }
                    }
                    let complete = r.complete();
                    self.post_install_refresh(r.service);
                    if r.service == Service::Clamav && r.extra_installed() {
                        // Le client du démon vient d'être ajouté : le bandeau
                        // de réparation n'a plus lieu d'être. S'il n'a pas pu
                        // l'être (distribution sans ce paquet), il reste, car
                        // l'analyse continuerait en autonome.
                        self.clam.client_missing = false;
                    }
                    if complete
                        && r.service == Service::Fail2ban
                        && self.is_local_target()
                    {
                        // Déposer la politique fait partie de l'installation :
                        // un Fail2Ban nu laisse passer 5 essais en 10 minutes
                        // et ne bannit que 10 minutes.
                        self.f2b_policy_apply();
                    }
                }
            }
        }
    }

    fn success(&mut self, msg: &str) {
        if self.cfg.success_toasts {
            self.toasts.success(msg.to_string());
        }
        self.status_msg = msg.to_string();
    }

    fn apply_op_err(&mut self, pending: Pending, e: bastion_core::CoreError) {
        if matches!(&pending, Pending::ClamScan) {
            self.clam.scan_started = None;
            self.clam.live = None;
        }
        let msg = self.tr.localize_error(&e);
        if let Pending::Install(service) = &pending {
            let service = *service;
            self.install = None;
            // Un échec d'installation n'est pas une erreur d'actualisation :
            // il est toujours notifié, avec la piste de résolution.
            let msg = self.tr.svc_install_failed(&msg);
            self.toasts.error(msg.clone());
            self.status_msg = msg;
            self.probe_tool(service.tool());
            return;
        }
        if matches!(&pending, Pending::ProbeTool(_) | Pending::PolicyState) {
            // Sondes silencieuses : leur résultat s'affiche en place
            // (bandeau d'installation, état de la politique).
            return;
        }
        if let Pending::MaintRun(item) = &pending {
            let item = *item;
            self.maint_complete(item, None, self.maint_label(item).to_string(), vec![msg.clone()]);
            return;
        }
        if matches!(&pending, Pending::MaintDiag) {
            self.maint.awaiting_after = false;
        }
        if matches!(&pending, Pending::F2bPolicy) {
            let msg = self.tr.f2b_policy_failed(&msg);
            self.toasts.error(msg.clone());
            self.status_msg = msg;
            self.f2b_policy_probe();
            return;
        }
        let is_refresh = matches!(
            pending,
            Pending::RefreshStatus
                | Pending::RefreshRules
                | Pending::RefreshProfiles
                | Pending::RefreshF2b
                | Pending::RefreshService
                | Pending::RefreshUfwService
                | Pending::RefreshJail
                | Pending::ClamServices
        );
        if is_refresh {
            self.toast_error_background(msg);
        } else {
            self.toasts.error(msg.clone());
            self.status_msg = msg;
        }
    }
}

impl eframe::App for GuiApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.frame(ui);
    }
}

impl GuiApp {
    /// Corps d'une frame, indépendant d'eframe (partagé avec les captures
    /// hors écran des tests).
    pub(crate) fn frame(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();

        for ev in self.worker.poll() {
            self.apply_event(ev);
        }

        // Actualisation automatique. Suspendue pendant l'entretien : une
        // routine peut durer plusieurs minutes (APT, Docker) et les lectures
        // d'état feraient la queue derrière elle sur la même connexion.
        // Une installation (apt-get) dure de longues minutes : les lectures
        // d'état feraient la queue derrière elle sur la même connexion.
        let maint_busy = self.maint.current.is_some()
            || self.install.is_some()
            || self
                .pending
                .values()
                .any(|p| matches!(p, Pending::MaintDiag));
        if self.phase == ConnPhase::Connected && self.cfg.auto_refresh && !maint_busy {
            let due = self
                .last_refresh_sent
                .map(|t| t.elapsed().as_secs() >= self.cfg.refresh_secs)
                .unwrap_or(true);
            if due && !self.is_refreshing() {
                self.refresh_all();
            }
        }

        self.handle_shortcuts(&ctx);

        // Changement de thème (manuel) : on résout et on réapplique.
        if self.cfg.theme != self.last_cfg_theme {
            self.last_cfg_theme = self.cfg.theme;
            self.resolved_theme = crate::theme::resolve(self.cfg.theme);
            crate::theme::apply(&ctx, self.resolved_theme, self.cfg.font_scale);
        }

        // Thème « Système » : on suit le réglage de l'OS en direct.
        if self.cfg.theme == crate::config::ThemeKind::System {
            if self.last_theme_check.elapsed() >= Duration::from_secs(2) {
                self.last_theme_check = Instant::now();
                let resolved = crate::theme::resolve(self.cfg.theme);
                if resolved != self.resolved_theme {
                    self.resolved_theme = resolved;
                    crate::theme::apply(&ctx, resolved, self.cfg.font_scale);
                }
            }
            ctx.request_repaint_after(Duration::from_secs(2));
        }

        let p = crate::theme::Palette::new(self.resolved_theme);
        crate::ui::render(self, ui, &p);

        if let Some(modal) = self.modal.take() {
            let _rect = crate::modal::render(self, &ctx, &p, modal);
        }
        let compact = crate::components::is_compact(ctx.input(|i| i.viewport_rect().width()));
        let actions = self
            .toasts
            .show(&ctx, &p, self.tr, crate::ui::toast_inset(compact));
        for action in actions {
            match action {
                ToastAction::Reban { jail, ip } => {
                    self.send_op(
                        Pending::Ban { jail: jail.clone(), ip: ip.clone() },
                        Op::F2bBanIp { jail, ip },
                    );
                }
                ToastAction::Reunban { jail, ip } => {
                    self.send_op(
                        Pending::Unban { jail: jail.clone(), ip: ip.clone() },
                        Op::F2bUnbanIp { jail, ip },
                    );
                }
            }
        }

        if self.phase == ConnPhase::Connected && self.cfg.auto_refresh {
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }
    }

}

impl GuiApp {
    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        // Échap ferme la modale, même pendant la saisie.
        let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        if escape && self.modal.is_some() {
            self.modal = None;
            return;
        }
        // Sans modale, Échap ferme les notifications — et les fait taire,
        // comme un clic sur la croix.
        if escape && self.toasts.dismiss_all() {
            return;
        }
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let (ctrl, refresh, new_rule, num) = ctx.input(|i| {
            let num = [
                egui::Key::Num1,
                egui::Key::Num2,
                egui::Key::Num3,
                egui::Key::Num4,
                egui::Key::Num5,
                egui::Key::Num6,
                egui::Key::Num7,
            ]
            .iter()
            .position(|k| i.key_pressed(*k));
            (
                i.modifiers.command || i.modifiers.ctrl,
                i.key_pressed(egui::Key::R),
                i.key_pressed(egui::Key::N),
                num,
            )
        });
        if !ctrl {
            return;
        }
        if refresh && self.phase == ConnPhase::Connected {
            self.refresh_all_manual();
        }
        if new_rule && self.phase == ConnPhase::Connected {
            // Ouvre le composeur de règle (écran Pare-feu) et place le focus
            // sur le champ « port ».
            self.screen = Screen::Firewall;
            self.add_form = AddRuleForm::default();
            self.add_form_open = true;
            self.focus_port = true;
            if self.firewall.profiles.is_empty() {
                self.send_op(Pending::RefreshProfiles, Op::UfwAppProfiles);
            }
        }
        if let Some(n) = num {
            self.screen = Screen::from_index(n);
        }
    }
}
// ── Entretien : libellés et icônes partagés avec l'écran ────────────────────
/// Libellé localisé d'une routine d'entretien.
pub fn maint_label(t: &MaintTr, item: MaintItem) -> &'static str {
    match item {
        MaintItem::Core(MaintTask::AptCache) => t.task_apt_cache,
        MaintItem::Core(MaintTask::AptOrphans) => t.task_apt_orphans,
        MaintItem::Core(MaintTask::Kernels) => t.task_kernels,
        MaintItem::Core(MaintTask::Journal) => t.task_journal,
        MaintItem::Core(MaintTask::TempFiles) => t.task_tmp,
        MaintItem::Core(MaintTask::Snap) => t.task_snap,
        MaintItem::Core(MaintTask::Flatpak) => t.task_flatpak,
        MaintItem::Core(MaintTask::Docker) => t.task_docker,
        MaintItem::Local(LocalTask::Trash) => t.task_trash,
        MaintItem::Local(LocalTask::Caches) => t.task_caches,
    }
}

/// Explication courte de ce que fait la routine (et de ce qu'elle ne touche
/// pas).
pub fn maint_desc(t: &MaintTr, item: MaintItem) -> &'static str {
    match item {
        MaintItem::Core(MaintTask::AptCache) => t.task_apt_cache_desc,
        MaintItem::Core(MaintTask::AptOrphans) => t.task_apt_orphans_desc,
        MaintItem::Core(MaintTask::Kernels) => t.task_kernels_desc,
        MaintItem::Core(MaintTask::Journal) => t.task_journal_desc,
        MaintItem::Core(MaintTask::TempFiles) => t.task_tmp_desc,
        MaintItem::Core(MaintTask::Snap) => t.task_snap_desc,
        MaintItem::Core(MaintTask::Flatpak) => t.task_flatpak_desc,
        MaintItem::Core(MaintTask::Docker) => t.task_docker_desc,
        MaintItem::Local(LocalTask::Trash) => t.task_trash_desc,
        MaintItem::Local(LocalTask::Caches) => t.task_caches_desc,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_des_ecrans_suit_la_navigation() {
        // Ctrl+1…7 et `from_index` doivent couvrir les sept écrans.
        let all = [
            Screen::Connect,
            Screen::Firewall,
            Screen::Fail2Ban,
            Screen::Antivirus,
            Screen::Maintenance,
            Screen::Journal,
            Screen::Settings,
        ];
        for (i, s) in all.iter().enumerate() {
            assert_eq!(Screen::from_index(i), *s, "index {i}");
        }
        assert_eq!(Screen::from_index(9), Screen::Connect);
    }

    #[test]
    fn sequence_recommandee_exclut_les_taches_risquees() {
        let local = MaintItem::recommended(true);
        let remote = MaintItem::recommended(false);
        assert!(local.iter().any(|i| i.is_local()));
        assert!(!remote.iter().any(|i| i.is_local()));
        // Docker, Snap et Flatpak ne font pas partie de la séquence : ils
        // dépendent d'usages particuliers et restent des actions explicites.
        for i in &local {
            if let MaintItem::Core(t) = i {
                assert!(!matches!(
                    t,
                    MaintTask::Docker | MaintTask::Snap | MaintTask::Flatpak | MaintTask::Kernels
                ));
            }
        }
        // L'ordre est celui de la sécurité : cache, orphelins, journaux,
        // temporaires, puis session utilisateur.
        assert_eq!(local.first().copied(), Some(MaintItem::Core(MaintTask::AptCache)));
        assert_eq!(local.last().copied(), Some(MaintItem::Local(LocalTask::Caches)));
    }

    /// La sélection de la fenêtre « éléments à nettoyer » est réordonnée
    /// selon l'ordre de l'écran, dédoublonnée, et les éléments inconnus de la
    /// cible sont ignorés : l'ordre des commandes ne dépend pas des clics.
    #[test]
    fn selection_reordonnee_et_filtree() {
        // Sélection dans le désordre, avec un doublon et une routine
        // utilisateur qui n'existe pas sur une cible distante.
        let mut app = test_app();
        app.conn_desc = "SSH vps.exemple.org".into();
        app.maint_start_items(vec![
            MaintItem::Core(MaintTask::Journal),
            MaintItem::Local(LocalTask::Caches),
            MaintItem::Core(MaintTask::AptCache),
            MaintItem::Core(MaintTask::Journal),
        ]);
        // La première routine part immédiatement, les suivantes attendent.
        assert_eq!(app.maint.current, Some(MaintItem::Core(MaintTask::AptCache)));
        let queue: Vec<MaintItem> = app.maint.queue.iter().copied().collect();
        assert_eq!(
            queue,
            vec![MaintItem::Core(MaintTask::Journal)],
            "ordre de l'écran, doublon et tâche locale écartés"
        );
        assert_eq!(app.maint.seq_total, 2);

        // Une sélection vide ne lance rien.
        let mut app = test_app();
        app.maint_start_items(Vec::new());
        assert!(app.maint.queue.is_empty());
        assert!(app.maint.current.is_none());
    }

    /// L'avancement d'une analyse n'est affiché que pour l'analyse en cours,
    /// et disparaît dès qu'elle se termine : aucune trame périmée ne doit
    /// repeindre un écran au repos.
    #[test]
    fn avancement_seulement_pour_l_analyse_en_cours() {
        let mut app = test_app();
        app.phase = ConnPhase::Connected;
        app.pending.insert(7, Pending::ClamScan);

        let mut progress = ScanProgress::default();
        assert!(progress.push_line("Scanning /tmp/a.txt"));
        app.apply_event(crate::worker::Event::ScanProgress {
            id: 7,
            progress: progress.clone(),
        });
        assert_eq!(app.clam.live, Some(progress.clone()));

        // Trame retardataire, l'analyse n'est plus en cours : ignorée.
        app.pending.clear();
        let mut autre = ScanProgress::default();
        assert!(autre.push_line("Scanning /tmp/b.txt"));
        app.apply_event(crate::worker::Event::ScanProgress {
            id: 7,
            progress: autre,
        });
        assert_eq!(app.clam.live, Some(progress), "état inchangé");

        // Fin d'analyse : plus d'avancement affiché.
        app.pending.insert(8, Pending::ClamScan);
        app.clam.live = Some(ScanProgress::default());
        app.apply_op_ok(
            Pending::ClamScan,
            bastion_core::op::OpResult::ClamScanResult(Box::default()),
        );
        assert_eq!(app.clam.live, None);
    }

    /// Une déconnexion ne laisse derrière elle ni opération « en cours » ni
    /// avancement d'analyse : plus rien ne viendra les clore.
    #[test]
    fn deconnexion_vide_les_operations_en_cours() {
        let mut app = test_app();
        app.pending.insert(3, Pending::ClamScan);
        app.pending.insert(4, Pending::Report);
        let mut progress = ScanProgress::default();
        assert!(progress.push_line("Scanning /tmp/a.txt"));
        app.clam.live = Some(progress);
        app.expect_disconnect = true;

        app.apply_event(crate::worker::Event::Disconnected {
            reason: "test".into(),
        });

        assert!(app.pending.is_empty(), "opérations en vol oubliées");
        assert_eq!(app.clam.live, None, "avancement figé");
        assert_eq!(app.phase, ConnPhase::Disconnected);
    }

    fn test_app() -> GuiApp {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx);
        let cfg = AppConfig {
            theme: crate::config::ThemeKind::Light,
            auto_refresh: false,
            ..Default::default()
        };
        let mut app = GuiApp::build(&ctx, cfg, WorkerHandle::inert());
        app.phase = ConnPhase::Connected;
        app.conn_desc = "Local (root)".into();
        app.maint.diag = Some(MaintDiag::default());
        app
    }

    /// Le scénario signalé : une erreur relancée par l'actualisation
    /// automatique ne doit pas revenir une fois le toast fermé.
    #[test]
    fn notification_d_erreur_fermee_ne_revient_pas() {
        let mut app = test_app();
        let msg = "programme « fail2ban-client » introuvable".to_string();

        // Six cycles d'actualisation échouent de la même façon (5 s chacun).
        for _ in 0..6 {
            app.toast_error_background(msg.clone());
        }
        assert_eq!(app.toasts.len(), 1, "un seul toast malgré six cycles");

        // L'utilisateur ferme la notification.
        app.toasts.dismiss_all();

        for _ in 0..12 {
            app.toast_error_background(msg.clone());
        }
        assert!(app.toasts.is_empty(), "le toast ne doit pas revenir");
        // La barre d'état continue d'informer, sans popup.
        assert_eq!(app.status_msg, msg);

        // Une actualisation demandée réarme les notifications.
        app.refresh_all_manual();
        app.toast_error_background(msg.clone());
        assert_eq!(app.toasts.len(), 1);
    }

    /// La confirmation d'installation annonce exactement ce qui sera fait,
    /// port SSH compris.
    #[test]
    fn confirmation_d_installation_chiffree() {
        let mut app = test_app();
        app.ssh_port = 2222;
        app.install_request(Service::Ufw);
        match &app.modal {
            Some(Modal::Confirm(d)) => {
                assert!(matches!(d.kind, ConfirmKind::Install { service: Service::Ufw }));
                assert!(d.body.contains("ufw"), "corps : {}", d.body);
                assert!(
                    d.body.contains("2222/tcp"),
                    "le port SSH doit être annoncé : {}",
                    d.body
                );
                assert!(d.body.to_lowercase().contains("refus"), "{}", d.body);
                assert_eq!(d.confirm_label, app.tr.svc_install_btn);
            }
            _ => panic!("aucune modale de confirmation"),
        }
    }

    /// Une installation confirmée pose l'état « en cours » et une seule
    /// opération, avec le port SSH de la connexion.
    #[test]
    fn installation_en_cours_verrouille_l_ecran() {
        let mut app = test_app();
        app.ssh_port = 2200;
        app.install_start(Service::Clamav);
        assert!(app.installing());
        assert_eq!(app.install.map(|(s, _)| s), Some(Service::Clamav));

        // Deuxième demande ignorée tant que la première n'est pas terminée.
        app.install_start(Service::Ufw);
        assert_eq!(app.install.map(|(s, _)| s), Some(Service::Clamav));
    }

    /// Le bilan d'installation met à jour la sonde, notifie et recharge
    /// l'écran concerné.
    #[test]
    fn bilan_d_installation_met_a_jour_l_outil() {
        use bastion_core::install::{InstallReport, StepKind, StepOutcome};

        let mut app = test_app();
        app.install = Some((Service::Ufw, Instant::now()));
        let report = InstallReport {
            service: Service::Ufw,
            outcomes: vec![
                StepOutcome {
                    kind: StepKind::InstallPackages,
                    ok: true,
                    detail: String::new(),
                },
                StepOutcome {
                    kind: StepKind::UfwEnable,
                    ok: true,
                    detail: String::new(),
                },
            ],
            aborted: None,
        };
        app.apply_op_ok(
            Pending::Install(Service::Ufw),
            OpResult::InstallReport(Box::new(report)),
        );
        assert!(!app.installing());
        assert!(app.status_msg.contains("UFW"), "statut : {}", app.status_msg);
        // Les sondes et lectures d'état sont relancées.
        assert!(app
            .pending
            .values()
            .any(|p| matches!(p, Pending::ProbeTool(_))));
        assert!(app
            .pending
            .values()
            .any(|p| matches!(p, Pending::RefreshStatus)));
    }

    /// Une installation interrompue est notifiée en rouge, jamais présentée
    /// comme un succès.
    #[test]
    fn installation_interrompue_notifiee() {
        use bastion_core::install::{InstallReport, StepKind, StepOutcome};

        let mut app = test_app();
        app.install = Some((Service::Fail2ban, Instant::now()));
        let report = InstallReport {
            service: Service::Fail2ban,
            outcomes: vec![StepOutcome {
                kind: StepKind::InstallPackages,
                ok: false,
                detail: "E: Unable to locate package fail2ban".into(),
            }],
            aborted: Some((
                StepKind::InstallPackages,
                "E: Unable to locate package fail2ban".into(),
            )),
        };
        app.apply_op_ok(
            Pending::Install(Service::Fail2ban),
            OpResult::InstallReport(Box::new(report)),
        );
        assert!(!app.installing());
        assert!(app.status_msg.contains("Unable to locate"), "{}", app.status_msg);
        assert_eq!(app.toasts.len(), 1);
        assert_eq!(app.toasts.last_text(), Some(app.status_msg.as_str()));
    }

    /// La politique recommandée est réservée à la machine locale, et sa
    /// confirmation nomme le fichier déposé.
    #[test]
    fn politique_fail2ban_reservee_au_local() {
        let mut app = test_app();
        app.f2b_policy_request();
        match &app.modal {
            Some(Modal::Confirm(d)) => {
                assert!(matches!(d.kind, ConfirmKind::F2bPolicy));
                assert!(
                    d.body.contains("50-bastion.conf"),
                    "le fichier doit être nommé : {}",
                    d.body
                );
                assert!(d.body.contains("jail.local"), "précédence annoncée");
            }
            _ => panic!("aucune confirmation"),
        }

        // Cible distante : aucune confirmation, aucun envoi.
        app.conn_desc = "SSH vps.exemple.org".into();
        app.modal = None;
        app.f2b_policy_request();
        assert!(app.modal.is_none(), "pas de politique à distance");
        let before = app.pending.len();
        app.f2b_policy_apply();
        assert!(app.pending.len() > before, "l'application reste possible");
    }

    /// Application confirmée : une seule opération, puis relecture de l'état.
    #[test]
    fn politique_appliquee_puis_relue() {
        let mut app = test_app();
        app.f2b_policy_apply();
        assert!(app
            .pending
            .values()
            .any(|p| matches!(p, Pending::F2bPolicy)));

        app.apply_op_ok(Pending::F2bPolicy, OpResult::Ack);
        assert!(app.status_msg.contains("Politique"), "{}", app.status_msg);
        assert!(app
            .pending
            .values()
            .any(|p| matches!(p, Pending::PolicyState)));
    }

    /// L'état est lu depuis la prison sshd : conforme ou non, sans mensonge.
    #[test]
    fn etat_de_la_politique() {
        let mut app = test_app();
        assert_eq!(app.f2b_policy_applied(), None, "inconnu au départ");

        let mut info = bastion_core::model::JailInfo {
            name: jail::JAIL_SSHD.into(),
            currently_failed: None,
            total_failed: None,
            currently_banned: None,
            total_banned: None,
            file_list: None,
            banned_ips: Vec::new(),
            bantime: Some("3600".into()),
            findtime: Some("600".into()),
            maxretry: Some("4".into()),
        };
        app.apply_op_ok(
            Pending::PolicyState,
            OpResult::F2bJail(Box::new(info.clone())),
        );
        assert_eq!(app.f2b_policy_applied(), Some(true));

        // Réglages d'origine Debian : 10 min / 10 min / 5 essais.
        info.bantime = Some("600".into());
        info.maxretry = Some("5".into());
        app.apply_op_ok(Pending::PolicyState, OpResult::F2bJail(Box::new(info)));
        assert_eq!(app.f2b_policy_applied(), Some(false));
    }

    /// Une erreur d'application est notifiée (jamais silencieuse), l'état
    /// restant relu.
    #[test]
    fn politique_en_echec_notifiee() {
        let mut app = test_app();
        app.apply_op_err(
            Pending::F2bPolicy,
            bastion_core::CoreError::Other(
                "Fail2Ban n'est pas installé sur cette machine (/etc/fail2ban absent)".into(),
            ),
        );
        assert_eq!(app.toasts.len(), 1);
        assert!(app.status_msg.contains("n'est pas installé"), "{}", app.status_msg);
    }

    /// Sentinelle : la présence d'un outil est mémorisée par service.
    #[test]
    fn sonde_par_service() {
        let mut app = test_app();
        app.apply_op_ok(
            Pending::ProbeTool(Tool::Clamav),
            OpResult::ToolStatus(ToolStatus::Missing),
        );
        assert!(app.tools.missing(Service::Clamav));
        assert!(!app.tools.missing(Service::Ufw));
        app.apply_op_ok(
            Pending::ProbeTool(Tool::Ufw),
            OpResult::ToolStatus(ToolStatus::Installed("ufw 0.36.2".into())),
        );
        assert_eq!(app.tools.version(Service::Ufw), Some("ufw 0.36.2"));
    }

    /// Une erreur déclenchée par une action de l'utilisateur reste notifiée
    /// même si un message identique a été fermé auparavant.
    #[test]
    fn erreur_d_action_toujours_notifiee() {
        let mut app = test_app();
        let msg = "port déjà utilisé".to_string();
        app.toasts.error(msg.clone());
        app.toasts.dismiss_all();
        app.toasts.error(msg.clone());
        assert_eq!(app.toasts.len(), 1);
    }

    /// Une séquence enchaîne les étapes toute seule, capture la mesure
    /// « avant » et s'arrête proprement à la fin.
    #[test]
    fn sequence_enchaine_les_etapes() {
        let mut app = test_app();
        app.maint_start_items(MaintItem::recommended(true));
        assert!(app.maint.before.is_some(), "mesure avant capturée");
        assert!(app.maint.after.is_none());
        assert!(app.maint.current.is_some());
        let planned = app.maint.seq_total;
        assert_eq!(planned, MaintItem::recommended(true).len());

        let mut steps = 0;
        while let Some(item) = app.maint.current {
            app.maint_complete(item, Some(1024), "ok".into(), Vec::new());
            steps += 1;
            assert!(steps <= 10, "boucle infinie");
        }
        assert_eq!(steps, planned);
        assert_eq!(app.maint.outcomes.len(), planned);
        assert!(app.maint.queue.is_empty());
        // Fin de passe : le diagnostic « après » est demandé.
        assert!(app.maint.awaiting_after);
        assert!(app.maint.current.is_none());
    }

    /// Une routine isolée remplace la passe précédente ; elle est refusée
    /// tant qu'une autre routine tourne (une opération à la fois).
    #[test]
    fn selection_isolee_reinitialise_la_passe() {
        let mut app = test_app();
        app.maint_start_items(MaintItem::recommended(true));
        let first = app.maint.current.unwrap();

        // Occupé : un second lancement est ignoré, la séquence continue.
        app.maint_start_items(vec![MaintItem::Core(MaintTask::Docker)]);
        assert_eq!(app.maint.current, Some(first));

        // On termine la séquence…
        while let Some(item) = app.maint.current {
            app.maint_complete(item, None, "ok".into(), Vec::new());
        }
        assert_eq!(app.maint.outcomes.len(), MaintItem::recommended(true).len());

        // … puis une sélection d'un seul élément repart d'une passe vierge.
        app.maint_start_items(vec![MaintItem::Core(MaintTask::Docker)]);
        assert_eq!(app.maint.current, Some(MaintItem::Core(MaintTask::Docker)));
        assert!(app.maint.outcomes.is_empty(), "nouvelle passe : bilan vidé");
        assert!(app.maint.queue.is_empty());
        assert_eq!(app.maint.seq_total, 1);
    }

    /// Les tâches locales ne sont proposées que sur cette machine.
    #[test]
    fn taches_locales_reservees_a_la_session_locale() {
        let mut app = test_app();
        app.conn_desc = "SSH serveur".into();
        assert!(!app.is_local_target());
        assert!(!MaintItem::recommended(app.is_local_target())
            .iter()
            .any(|i| i.is_local()));
        app.conn_desc = "Local (root)".into();
        assert!(app.is_local_target());
        assert!(MaintItem::recommended(true).iter().any(|i| i.is_local()));
    }

    /// Déconnecté, l'écran ne peut lancer ni diagnostic ni routine.
    #[test]
    fn aucune_action_hors_connexion() {
        let mut app = test_app();
        app.phase = ConnPhase::Disconnected;
        app.maint.current = None;
        app.maint_start_items(vec![MaintItem::Core(MaintTask::AptCache)]);
        assert!(app.maint.current.is_none());
        app.maint_start_items(MaintItem::recommended(true));
        assert!(app.maint.current.is_none());
        assert!(app.maint.queue.is_empty());
    }

    #[test]
    fn libelles_et_descriptions_uniques() {
        let t = crate::i18n::maint(crate::i18n::Lang::Fr);
        let mut labels = std::collections::HashSet::new();
        let mut descs = std::collections::HashSet::new();
        for item in [
            MaintItem::Core(MaintTask::AptCache),
            MaintItem::Core(MaintTask::AptOrphans),
            MaintItem::Core(MaintTask::Kernels),
            MaintItem::Core(MaintTask::Journal),
            MaintItem::Core(MaintTask::TempFiles),
            MaintItem::Core(MaintTask::Snap),
            MaintItem::Core(MaintTask::Flatpak),
            MaintItem::Core(MaintTask::Docker),
            MaintItem::Local(LocalTask::Trash),
            MaintItem::Local(LocalTask::Caches),
        ] {
            assert!(!maint_label(t, item).is_empty());
            assert!(!maint_desc(t, item).is_empty());
            labels.insert(maint_label(t, item));
            descs.insert(maint_desc(t, item));
        }
        assert_eq!(labels.len(), 10, "libellés dupliqués");
        assert_eq!(descs.len(), 10, "descriptions dupliquées");
    }
}
