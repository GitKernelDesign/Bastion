//! Traductions de l'écran **Entretien**.
//!
//! Bloc séparé de [`super::Tr`] : l'écran d'entretien est arrivé après les six
//! écrans d'origine, et garder ses chaînes ensemble rend les huit langues
//! vérifiables d'un seul coup d'œil (les tests contrôlent qu'aucune n'est
//! vide).

/// Toutes les chaînes de l'écran Entretien.
#[derive(Debug)]
pub struct MaintTr {
    // Navigation / titre
    pub nav_maint: &'static str,
    pub subtitle: &'static str,

    // Diagnostic
    pub diag_title: &'static str,
    pub diag_run: &'static str,
    pub diag_hint: &'static str,
    pub diag_empty: &'static str,
    pub diag_partial: &'static str,
    pub tile_free: &'static str,
    pub tile_apt: &'static str,
    pub tile_journal: &'static str,
    pub tile_tmp: &'static str,
    pub tile_trash: &'static str,
    pub tile_caches: &'static str,
    /// Total des mesures en octets, réuni sous la jauge du disque.
    pub tile_reclaimable: &'static str,
    pub disk_title: &'static str,
    pub disk_free_of_t: &'static str,
    pub before: &'static str,
    pub after: &'static str,
    pub delta: &'static str,
    pub compare_title: &'static str,
    pub compare_help: &'static str,
    pub unavailable: &'static str,

    // Catégories
    pub cat_system: &'static str,
    pub cat_logs: &'static str,
    pub cat_universal: &'static str,
    pub cat_user: &'static str,

    // Tâches
    pub task_apt_cache: &'static str,
    pub task_apt_cache_desc: &'static str,
    pub task_apt_orphans: &'static str,
    pub task_apt_orphans_desc: &'static str,
    pub task_kernels: &'static str,
    pub task_kernels_desc: &'static str,
    pub task_journal: &'static str,
    pub task_journal_desc: &'static str,
    pub task_tmp: &'static str,
    pub task_tmp_desc: &'static str,
    pub task_snap: &'static str,
    pub task_snap_desc: &'static str,
    pub task_flatpak: &'static str,
    pub task_flatpak_desc: &'static str,
    pub task_docker: &'static str,
    pub task_docker_desc: &'static str,
    pub task_trash: &'static str,
    pub task_trash_desc: &'static str,
    pub task_caches: &'static str,
    pub task_caches_desc: &'static str,

    // Compteurs et contexte
    pub n_packages: &'static str,
    pub n_kernels: &'static str,
    pub n_revisions: &'static str,
    pub running_kernel_t: &'static str,

    // Actions / états
    pub done: &'static str,
    pub retention: &'static str,
    pub days_t: &'static str,
    pub seq_step_t: &'static str,
    pub seq_done: &'static str,

    // Fenêtre « éléments à nettoyer »
    pub items_title: &'static str,
    pub items_hint: &'static str,
    pub items_all_btn: &'static str,
    pub items_rec_btn: &'static str,
    pub items_clean_btn: &'static str,
    pub items_empty: &'static str,
    /// « 4 sur 9 sélectionnés ».
    pub items_count_t: &'static str,
    pub freed_t: &'static str,
    pub reclaimed: &'static str,
    pub local_only: &'static str,
    pub absent: &'static str,
    pub present: &'static str,

    // Confirmation / notifications
    pub confirm_title: &'static str,
    pub confirm_protected: &'static str,
    pub will_free_t: &'static str,
    pub will_items_t: &'static str,
    pub will_packages_t: &'static str,
    pub toast_done_t: &'static str,

    // Unités de taille et séparateur décimal
    pub unit_b: &'static str,
    pub unit_kb: &'static str,
    pub unit_mb: &'static str,
    pub unit_gb: &'static str,
    /// Les nombres à virgule s'écrivent-ils avec une virgule ?
    pub decimal_comma: bool,
}

pub const FR: MaintTr = MaintTr {
    nav_maint: "Entretien",
    subtitle: "Nettoyage de routine d'un Linux Debian : mesurer, nettoyer, mesurer.",
    diag_title: "Diagnostic de la cible",
    diag_run: "Diagnostic",
    diag_hint: "Mesures en lecture seule : cache APT, journaux, fichiers temporaires, espace disque.",
    diag_empty: "Lancez un diagnostic pour mesurer l'occupation avant tout nettoyage.",
    diag_partial: "Mesures partielles : un outil est absent ou les droits sont insuffisants sur la cible.",
    tile_free: "Espace libre",
    tile_apt: "Cache APT",
    tile_journal: "Journaux",
    tile_tmp: "Temporaires",
    tile_trash: "Corbeille",
    tile_caches: "Caches",
    tile_reclaimable: "Récupérable",
    disk_title: "Occupation du disque",
    disk_free_of_t: "{free} libres sur {total}",
    before: "Avant",
    after: "Après",
    delta: "Écart",
    compare_title: "Effet du nettoyage",
    compare_help: "Comparaison de deux diagnostics : ce qui a réellement été libéré.",
    unavailable: "indisponible",
    cat_system: "Système et paquets",
    cat_logs: "Journaux et fichiers temporaires",
    cat_universal: "Paquets universels et conteneurs",
    cat_user: "Session utilisateur",
    task_apt_cache: "Cache des paquets",
    task_apt_cache_desc: "Supprime les .deb téléchargés (autoclean puis clean).",
    task_apt_orphans: "Paquets orphelins",
    task_apt_orphans_desc: "Retire les dépendances inutiles et leurs configurations résiduelles.",
    task_kernels: "Anciens noyaux",
    task_kernels_desc: "Conserve le noyau en cours et le plus récent, retire les précédents.",
    task_journal: "Journaux systemd",
    task_journal_desc: "Purge les journaux au-delà de la durée choisie.",
    task_tmp: "Fichiers temporaires",
    task_tmp_desc: "Applique /etc/tmpfiles.d : seuls les fichiers expirés partent.",
    task_snap: "Révisions Snap",
    task_snap_desc: "Retire les anciennes révisions désactivées.",
    task_flatpak: "Flatpak",
    task_flatpak_desc: "Désinstalle les runtimes et applications inutilisés.",
    task_docker: "Docker",
    task_docker_desc: "Supprime conteneurs arrêtés, images orphelines et cache de build.",
    task_trash: "Corbeille",
    task_trash_desc: "Vide la corbeille de votre session, sans toucher au reste.",
    task_caches: "Caches utilisateur",
    task_caches_desc: "Vignettes, polices, shaders et cache pip : régénérés au besoin.",
    n_packages: "{n} paquet(s)",
    n_kernels: "{n} noyau(x)",
    n_revisions: "{n} révision(s)",
    running_kernel_t: "noyau en cours : {v}",
    done: "Terminé",
    retention: "Conserver",
    days_t: "{n} j",
    seq_step_t: "Étape {i}/{n}",
    seq_done: "Séquence terminée",
    items_title: "Éléments à nettoyer",
    items_hint: "Chaque routine, sa mesure et ce qu'elle supprime. Décochez ce que vous voulez garder : les protections restent appliquées.",
    items_all_btn: "Tout cocher",
    items_rec_btn: "Recommandée",
    items_clean_btn: "Nettoyer la sélection",
    items_empty: "Aucun élément sélectionné",
    items_count_t: "{n} sur {total} sélectionnés",
    freed_t: "{size} libérés",
    reclaimed: "Espace récupéré",
    local_only: "Corbeille et caches : session locale uniquement.",
    absent: "absent",
    present: "présent",
    confirm_title: "Confirmer le nettoyage",
    confirm_protected: "Rien d'autre n'est touché : ni vos fichiers personnels, ni la configuration du système.",
    will_free_t: "{size} seront supprimés.",
    will_items_t: "{n} élément(s) seront supprimés.",
    will_packages_t: "{n} paquet(s) seront supprimés.",
    toast_done_t: "Entretien : {size} libérés",
    unit_b: "o",
    unit_kb: "Ko",
    unit_mb: "Mo",
    unit_gb: "Go",
    decimal_comma: true,
};

pub const EN: MaintTr = MaintTr {
    nav_maint: "Maintenance",
    subtitle: "Routine cleanup for a Debian Linux: measure, clean, measure.",
    diag_title: "Target diagnostic",
    diag_run: "Diagnose",
    diag_hint: "Read-only measurements: APT cache, logs, temporary files, disk space.",
    diag_empty: "Run a diagnostic to measure usage before cleaning anything.",
    diag_partial: "Partial measurements: a tool is missing or permissions are insufficient on the target.",
    tile_free: "Free space",
    tile_apt: "APT cache",
    tile_journal: "Logs",
    tile_tmp: "Temporary",
    tile_trash: "Trash",
    tile_caches: "Caches",
    tile_reclaimable: "Reclaimable",
    disk_title: "Disk usage",
    disk_free_of_t: "{free} free of {total}",
    before: "Before",
    after: "After",
    delta: "Change",
    compare_title: "Cleanup effect",
    compare_help: "Two diagnostics compared: what was actually reclaimed.",
    unavailable: "unavailable",
    cat_system: "System and packages",
    cat_logs: "Logs and temporary files",
    cat_universal: "Universal packages and containers",
    cat_user: "User session",
    task_apt_cache: "Package cache",
    task_apt_cache_desc: "Deletes downloaded .deb files (autoclean then clean).",
    task_apt_orphans: "Orphan packages",
    task_apt_orphans_desc: "Removes unused dependencies and their leftover configuration.",
    task_kernels: "Old kernels",
    task_kernels_desc: "Keeps the running kernel and the newest one, removes the rest.",
    task_journal: "systemd journal",
    task_journal_desc: "Purges journal entries older than the chosen retention.",
    task_tmp: "Temporary files",
    task_tmp_desc: "Applies /etc/tmpfiles.d: only expired files are removed.",
    task_snap: "Snap revisions",
    task_snap_desc: "Removes old disabled revisions.",
    task_flatpak: "Flatpak",
    task_flatpak_desc: "Uninstalls unused runtimes and applications.",
    task_docker: "Docker",
    task_docker_desc: "Removes stopped containers, dangling images and build cache.",
    task_trash: "Trash",
    task_trash_desc: "Empties your session trash, and nothing else.",
    task_caches: "User caches",
    task_caches_desc: "Thumbnails, fonts, shaders and pip cache: rebuilt when needed.",
    n_packages: "{n} package(s)",
    n_kernels: "{n} kernel(s)",
    n_revisions: "{n} revision(s)",
    running_kernel_t: "running kernel: {v}",
    done: "Done",
    retention: "Keep",
    days_t: "{n} d",
    seq_step_t: "Step {i}/{n}",
    seq_done: "Sequence complete",
    items_title: "Items to clean",
    items_hint: "Each routine, its size and what it removes. Untick what you want to keep: safeguards still apply.",
    items_all_btn: "Select all",
    items_rec_btn: "Recommended",
    items_clean_btn: "Clean selection",
    items_empty: "No item selected",
    items_count_t: "{n} of {total} selected",
    freed_t: "{size} freed",
    reclaimed: "Space reclaimed",
    local_only: "Trash and caches: local session only.",
    absent: "absent",
    present: "present",
    confirm_title: "Confirm cleanup",
    confirm_protected: "Nothing else is touched: not your personal files, not the system configuration.",
    will_free_t: "{size} will be removed.",
    will_items_t: "{n} item(s) will be removed.",
    will_packages_t: "{n} package(s) will be removed.",
    toast_done_t: "Maintenance: {size} freed",
    unit_b: "B",
    unit_kb: "KB",
    unit_mb: "MB",
    unit_gb: "GB",
    decimal_comma: false,
};

pub const ES: MaintTr = MaintTr {
    nav_maint: "Mantenimiento",
    subtitle: "Limpieza rutinaria de un Linux Debian: medir, limpiar, medir.",
    diag_title: "Diagnóstico del destino",
    diag_run: "Diagnóstico",
    diag_hint: "Mediciones de solo lectura: caché APT, registros, temporales, espacio en disco.",
    diag_empty: "Ejecute un diagnóstico para medir el uso antes de limpiar.",
    diag_partial: "Mediciones parciales: falta una herramienta o los permisos son insuficientes.",
    tile_free: "Espacio libre",
    tile_apt: "Caché APT",
    tile_journal: "Registros",
    tile_tmp: "Temporales",
    tile_trash: "Papelera",
    tile_caches: "Cachés",
    tile_reclaimable: "Recuperable",
    disk_title: "Uso del disco",
    disk_free_of_t: "{free} libres de {total}",
    before: "Antes",
    after: "Después",
    delta: "Diferencia",
    compare_title: "Efecto de la limpieza",
    compare_help: "Comparación de dos diagnósticos: lo que realmente se liberó.",
    unavailable: "no disponible",
    cat_system: "Sistema y paquetes",
    cat_logs: "Registros y archivos temporales",
    cat_universal: "Paquetes universales y contenedores",
    cat_user: "Sesión del usuario",
    task_apt_cache: "Caché de paquetes",
    task_apt_cache_desc: "Elimina los .deb descargados (autoclean y clean).",
    task_apt_orphans: "Paquetes huérfanos",
    task_apt_orphans_desc: "Elimina dependencias inútiles y su configuración residual.",
    task_kernels: "Núcleos antiguos",
    task_kernels_desc: "Conserva el núcleo en uso y el más reciente, elimina los demás.",
    task_journal: "Registros systemd",
    task_journal_desc: "Purga los registros anteriores a la retención elegida.",
    task_tmp: "Archivos temporales",
    task_tmp_desc: "Aplica /etc/tmpfiles.d: solo se eliminan los archivos caducados.",
    task_snap: "Revisiones Snap",
    task_snap_desc: "Elimina las revisiones antiguas deshabilitadas.",
    task_flatpak: "Flatpak",
    task_flatpak_desc: "Desinstala runtimes y aplicaciones no utilizados.",
    task_docker: "Docker",
    task_docker_desc: "Elimina contenedores detenidos, imágenes huérfanas y caché de compilación.",
    task_trash: "Papelera",
    task_trash_desc: "Vacía la papelera de su sesión, sin tocar nada más.",
    task_caches: "Cachés del usuario",
    task_caches_desc: "Miniaturas, fuentes, shaders y caché de pip: se regeneran.",
    n_packages: "{n} paquete(s)",
    n_kernels: "{n} núcleo(s)",
    n_revisions: "{n} revisión(es)",
    running_kernel_t: "núcleo en uso: {v}",
    done: "Terminado",
    retention: "Conservar",
    days_t: "{n} d",
    seq_step_t: "Paso {i}/{n}",
    seq_done: "Secuencia terminada",
    items_title: "Elementos a limpiar",
    items_hint: "Cada rutina, su tamaño y lo que elimina. Desmarque lo que quiera conservar: las protecciones siguen aplicándose.",
    items_all_btn: "Marcar todo",
    items_rec_btn: "Recomendada",
    items_clean_btn: "Limpiar selección",
    items_empty: "Ningún elemento seleccionado",
    items_count_t: "{n} de {total} seleccionados",
    freed_t: "{size} liberados",
    reclaimed: "Espacio recuperado",
    local_only: "Papelera y cachés: solo sesión local.",
    absent: "ausente",
    present: "presente",
    confirm_title: "Confirmar la limpieza",
    confirm_protected: "No se toca nada más: ni sus archivos personales ni la configuración del sistema.",
    will_free_t: "Se eliminarán {size}.",
    will_items_t: "Se eliminarán {n} elemento(s).",
    will_packages_t: "Se eliminarán {n} paquete(s).",
    toast_done_t: "Mantenimiento: {size} liberados",
    unit_b: "B",
    unit_kb: "KB",
    unit_mb: "MB",
    unit_gb: "GB",
    decimal_comma: true,
};

pub const DE: MaintTr = MaintTr {
    nav_maint: "Wartung",
    subtitle: "Routinemäßige Bereinigung eines Debian-Linux: messen, bereinigen, messen.",
    diag_title: "Diagnose des Ziels",
    diag_run: "Diagnose",
    diag_hint: "Nur lesende Messungen: APT-Cache, Protokolle, temporäre Dateien, Speicherplatz.",
    diag_empty: "Starten Sie eine Diagnose, um die Belegung vor der Bereinigung zu messen.",
    diag_partial: "Teilweise Messungen: ein Werkzeug fehlt oder die Rechte reichen nicht aus.",
    tile_free: "Freier Platz",
    tile_apt: "APT-Cache",
    tile_journal: "Protokolle",
    tile_tmp: "Temporär",
    tile_trash: "Papierkorb",
    tile_caches: "Caches",
    tile_reclaimable: "Zurückgewinnbar",
    disk_title: "Datenträgerbelegung",
    disk_free_of_t: "{free} frei von {total}",
    before: "Vorher",
    after: "Nachher",
    delta: "Differenz",
    compare_title: "Wirkung der Bereinigung",
    compare_help: "Zwei Diagnosen im Vergleich: was tatsächlich freigegeben wurde.",
    unavailable: "nicht verfügbar",
    cat_system: "System und Pakete",
    cat_logs: "Protokolle und temporäre Dateien",
    cat_universal: "Universelle Pakete und Container",
    cat_user: "Benutzersitzung",
    task_apt_cache: "Paket-Cache",
    task_apt_cache_desc: "Löscht heruntergeladene .deb-Dateien (autoclean, dann clean).",
    task_apt_orphans: "Verwaiste Pakete",
    task_apt_orphans_desc: "Entfernt unnötige Abhängigkeiten und ihre Restkonfiguration.",
    task_kernels: "Alte Kernel",
    task_kernels_desc: "Behält den laufenden und den neuesten Kernel, entfernt die übrigen.",
    task_journal: "systemd-Protokolle",
    task_journal_desc: "Löscht Protokolle, die älter als die gewählte Aufbewahrung sind.",
    task_tmp: "Temporäre Dateien",
    task_tmp_desc: "Wendet /etc/tmpfiles.d an: nur abgelaufene Dateien werden entfernt.",
    task_snap: "Snap-Revisionen",
    task_snap_desc: "Entfernt alte deaktivierte Revisionen.",
    task_flatpak: "Flatpak",
    task_flatpak_desc: "Deinstalliert ungenutzte Runtimes und Anwendungen.",
    task_docker: "Docker",
    task_docker_desc: "Entfernt gestoppte Container, verwaiste Images und den Build-Cache.",
    task_trash: "Papierkorb",
    task_trash_desc: "Leert den Papierkorb Ihrer Sitzung und nichts anderes.",
    task_caches: "Benutzer-Caches",
    task_caches_desc: "Vorschaubilder, Schriften, Shader und pip-Cache: werden neu erzeugt.",
    n_packages: "{n} Paket(e)",
    n_kernels: "{n} Kernel",
    n_revisions: "{n} Revision(en)",
    running_kernel_t: "laufender Kernel: {v}",
    done: "Fertig",
    retention: "Behalten",
    days_t: "{n} T",
    seq_step_t: "Schritt {i}/{n}",
    seq_done: "Ablauf beendet",
    items_title: "Zu bereinigende Elemente",
    items_hint: "Jede Routine mit Größe und dem, was sie entfernt. Abwählen, was bleiben soll: Die Schutzregeln gelten weiter.",
    items_all_btn: "Alle auswählen",
    items_rec_btn: "Empfohlen",
    items_clean_btn: "Auswahl bereinigen",
    items_empty: "Kein Element ausgewählt",
    items_count_t: "{n} von {total} ausgewählt",
    freed_t: "{size} freigegeben",
    reclaimed: "Freigegebener Platz",
    local_only: "Papierkorb und Caches: nur lokale Sitzung.",
    absent: "fehlt",
    present: "vorhanden",
    confirm_title: "Bereinigung bestätigen",
    confirm_protected: "Nichts anderes wird berührt: weder Ihre persönlichen Dateien noch die Systemkonfiguration.",
    will_free_t: "{size} werden gelöscht.",
    will_items_t: "{n} Element(e) werden gelöscht.",
    will_packages_t: "{n} Paket(e) werden gelöscht.",
    toast_done_t: "Wartung: {size} freigegeben",
    unit_b: "B",
    unit_kb: "KB",
    unit_mb: "MB",
    unit_gb: "GB",
    decimal_comma: true,
};

pub const PT: MaintTr = MaintTr {
    nav_maint: "Manutenção",
    subtitle: "Limpeza de rotina de um Linux Debian: medir, limpar, medir.",
    diag_title: "Diagnóstico do destino",
    diag_run: "Diagnóstico",
    diag_hint: "Medições apenas de leitura: cache APT, registos, ficheiros temporários, espaço em disco.",
    diag_empty: "Execute um diagnóstico para medir a ocupação antes de limpar.",
    diag_partial: "Medições parciais: falta uma ferramenta ou as permissões são insuficientes.",
    tile_free: "Espaço livre",
    tile_apt: "Cache APT",
    tile_journal: "Registos",
    tile_tmp: "Temporários",
    tile_trash: "Reciclagem",
    tile_caches: "Caches",
    tile_reclaimable: "Recuperável",
    disk_title: "Ocupação do disco",
    disk_free_of_t: "{free} livres de {total}",
    before: "Antes",
    after: "Depois",
    delta: "Diferença",
    compare_title: "Efeito da limpeza",
    compare_help: "Comparação de dois diagnósticos: o que foi realmente libertado.",
    unavailable: "indisponível",
    cat_system: "Sistema e pacotes",
    cat_logs: "Registos e ficheiros temporários",
    cat_universal: "Pacotes universais e contentores",
    cat_user: "Sessão do utilizador",
    task_apt_cache: "Cache de pacotes",
    task_apt_cache_desc: "Elimina os .deb descarregados (autoclean e clean).",
    task_apt_orphans: "Pacotes órfãos",
    task_apt_orphans_desc: "Remove dependências inúteis e a respetiva configuração residual.",
    task_kernels: "Kernels antigos",
    task_kernels_desc: "Mantém o kernel em uso e o mais recente, remove os restantes.",
    task_journal: "Registos systemd",
    task_journal_desc: "Purga os registos anteriores à retenção escolhida.",
    task_tmp: "Ficheiros temporários",
    task_tmp_desc: "Aplica /etc/tmpfiles.d: só os ficheiros expirados são removidos.",
    task_snap: "Revisões Snap",
    task_snap_desc: "Remove as revisões antigas desativadas.",
    task_flatpak: "Flatpak",
    task_flatpak_desc: "Desinstala runtimes e aplicações não utilizados.",
    task_docker: "Docker",
    task_docker_desc: "Remove contentores parados, imagens órfãs e cache de compilação.",
    task_trash: "Reciclagem",
    task_trash_desc: "Esvazia a reciclagem da sua sessão, sem tocar no resto.",
    task_caches: "Caches do utilizador",
    task_caches_desc: "Miniaturas, tipos de letra, shaders e cache pip: regenerados.",
    n_packages: "{n} pacote(s)",
    n_kernels: "{n} kernel(s)",
    n_revisions: "{n} revisão(ões)",
    running_kernel_t: "kernel em uso: {v}",
    done: "Concluído",
    retention: "Manter",
    days_t: "{n} d",
    seq_step_t: "Passo {i}/{n}",
    seq_done: "Sequência concluída",
    items_title: "Itens a limpar",
    items_hint: "Cada rotina, o seu tamanho e o que remove. Desmarque o que quer manter: as proteções continuam a aplicar-se.",
    items_all_btn: "Marcar tudo",
    items_rec_btn: "Recomendada",
    items_clean_btn: "Limpar seleção",
    items_empty: "Nenhum item selecionado",
    items_count_t: "{n} de {total} selecionados",
    freed_t: "{size} libertados",
    reclaimed: "Espaço recuperado",
    local_only: "Reciclagem e caches: apenas sessão local.",
    absent: "ausente",
    present: "presente",
    confirm_title: "Confirmar a limpeza",
    confirm_protected: "Nada mais é tocado: nem os seus ficheiros pessoais, nem a configuração do sistema.",
    will_free_t: "{size} serão removidos.",
    will_items_t: "{n} elemento(s) serão removidos.",
    will_packages_t: "{n} pacote(s) serão removidos.",
    toast_done_t: "Manutenção: {size} libertados",
    unit_b: "B",
    unit_kb: "KB",
    unit_mb: "MB",
    unit_gb: "GB",
    decimal_comma: true,
};

pub const IT: MaintTr = MaintTr {
    nav_maint: "Manutenzione",
    subtitle: "Pulizia di routine di un Linux Debian: misurare, pulire, misurare.",
    diag_title: "Diagnostica del sistema",
    diag_run: "Diagnostica",
    diag_hint: "Misure in sola lettura: cache APT, log, file temporanei, spazio su disco.",
    diag_empty: "Avvia una diagnostica per misurare l'occupazione prima di pulire.",
    diag_partial: "Misure parziali: manca uno strumento o i permessi sono insufficienti.",
    tile_free: "Spazio libero",
    tile_apt: "Cache APT",
    tile_journal: "Log",
    tile_tmp: "Temporanei",
    tile_trash: "Cestino",
    tile_caches: "Cache",
    tile_reclaimable: "Recuperabile",
    disk_title: "Uso del disco",
    disk_free_of_t: "{free} liberi su {total}",
    before: "Prima",
    after: "Dopo",
    delta: "Differenza",
    compare_title: "Effetto della pulizia",
    compare_help: "Confronto di due diagnostiche: ciò che è stato davvero liberato.",
    unavailable: "non disponibile",
    cat_system: "Sistema e pacchetti",
    cat_logs: "Log e file temporanei",
    cat_universal: "Pacchetti universali e container",
    cat_user: "Sessione utente",
    task_apt_cache: "Cache dei pacchetti",
    task_apt_cache_desc: "Elimina i .deb scaricati (autoclean poi clean).",
    task_apt_orphans: "Pacchetti orfani",
    task_apt_orphans_desc: "Rimuove dipendenze inutili e la loro configurazione residua.",
    task_kernels: "Kernel vecchi",
    task_kernels_desc: "Conserva il kernel in uso e il più recente, rimuove gli altri.",
    task_journal: "Log systemd",
    task_journal_desc: "Elimina i log più vecchi della conservazione scelta.",
    task_tmp: "File temporanei",
    task_tmp_desc: "Applica /etc/tmpfiles.d: solo i file scaduti vengono rimossi.",
    task_snap: "Revisioni Snap",
    task_snap_desc: "Rimuove le vecchie revisioni disattivate.",
    task_flatpak: "Flatpak",
    task_flatpak_desc: "Disinstalla runtime e applicazioni inutilizzati.",
    task_docker: "Docker",
    task_docker_desc: "Rimuove container fermi, immagini orfane e cache di build.",
    task_trash: "Cestino",
    task_trash_desc: "Svuota il cestino della sessione, senza toccare altro.",
    task_caches: "Cache utente",
    task_caches_desc: "Miniature, font, shader e cache pip: rigenerati se serve.",
    n_packages: "{n} pacchetto/i",
    n_kernels: "{n} kernel",
    n_revisions: "{n} revisione/i",
    running_kernel_t: "kernel in uso: {v}",
    done: "Fatto",
    retention: "Conserva",
    days_t: "{n} g",
    seq_step_t: "Passo {i}/{n}",
    seq_done: "Sequenza completata",
    items_title: "Elementi da pulire",
    items_hint: "Ogni routine, la sua dimensione e cosa rimuove. Deseleziona ciò che vuoi tenere: le protezioni restano attive.",
    items_all_btn: "Seleziona tutto",
    items_rec_btn: "Consigliata",
    items_clean_btn: "Pulisci selezione",
    items_empty: "Nessun elemento selezionato",
    items_count_t: "{n} di {total} selezionati",
    freed_t: "{size} liberati",
    reclaimed: "Spazio recuperato",
    local_only: "Cestino e cache: solo sessione locale.",
    absent: "assente",
    present: "presente",
    confirm_title: "Conferma la pulizia",
    confirm_protected: "Nient'altro viene toccato: né i tuoi file personali né la configurazione del sistema.",
    will_free_t: "Verranno rimossi {size}.",
    will_items_t: "Verranno rimossi {n} elemento/i.",
    will_packages_t: "Verranno rimossi {n} pacchetto/i.",
    toast_done_t: "Manutenzione: {size} liberati",
    unit_b: "B",
    unit_kb: "KB",
    unit_mb: "MB",
    unit_gb: "GB",
    decimal_comma: true,
};

pub const UK: MaintTr = MaintTr {
    nav_maint: "Обслуговування",
    subtitle: "Регулярне очищення Linux Debian: виміряти, очистити, виміряти.",
    diag_title: "Діагностика цілі",
    diag_run: "Діагностика",
    diag_hint: "Вимірювання лише для читання: кеш APT, журнали, тимчасові файли, місце на диску.",
    diag_empty: "Запустіть діагностику, щоб виміряти зайняте місце перед очищенням.",
    diag_partial: "Часткові вимірювання: інструмент відсутній або недостатньо прав.",
    tile_free: "Вільне місце",
    tile_apt: "Кеш APT",
    tile_journal: "Журнали",
    tile_tmp: "Тимчасові",
    tile_trash: "Кошик",
    tile_caches: "Кеші",
    tile_reclaimable: "Можно освободить",
    disk_title: "Заповнення диска",
    disk_free_of_t: "{free} вільно з {total}",
    before: "До",
    after: "Після",
    delta: "Різниця",
    compare_title: "Ефект очищення",
    compare_help: "Порівняння двох діагностик: що справді звільнено.",
    unavailable: "недоступно",
    cat_system: "Система та пакунки",
    cat_logs: "Журнали та тимчасові файли",
    cat_universal: "Універсальні пакунки та контейнери",
    cat_user: "Сеанс користувача",
    task_apt_cache: "Кеш пакунків",
    task_apt_cache_desc: "Видаляє завантажені .deb (autoclean, потім clean).",
    task_apt_orphans: "Застарілі пакунки",
    task_apt_orphans_desc: "Вилучає непотрібні залежності та їхні залишки конфігурації.",
    task_kernels: "Старі ядра",
    task_kernels_desc: "Зберігає поточне та найновіше ядро, решту вилучає.",
    task_journal: "Журнали systemd",
    task_journal_desc: "Очищає журнали, старші за вибраний термін.",
    task_tmp: "Тимчасові файли",
    task_tmp_desc: "Застосовує /etc/tmpfiles.d: видаляються лише прострочені файли.",
    task_snap: "Редакції Snap",
    task_snap_desc: "Вилучає старі вимкнені редакції.",
    task_flatpak: "Flatpak",
    task_flatpak_desc: "Видаляє невикористані середовища та програми.",
    task_docker: "Docker",
    task_docker_desc: "Вилучає зупинені контейнери, зайві образи та кеш збирання.",
    task_trash: "Кошик",
    task_trash_desc: "Спрощує кошик вашого сеансу, не торкаючись іншого.",
    task_caches: "Кеші користувача",
    task_caches_desc: "Мініатюри, шрифти, шейдери та кеш pip: відновлюються за потреби.",
    n_packages: "{n} пакунок(ів)",
    n_kernels: "{n} ядер",
    n_revisions: "{n} редакцій",
    running_kernel_t: "поточне ядро: {v}",
    done: "Готово",
    retention: "Зберігати",
    days_t: "{n} д",
    seq_step_t: "Крок {i}/{n}",
    seq_done: "Послідовність завершено",
    items_title: "Елементи до очищення",
    items_hint: "Кожна процедура, її розмір і те, що вона видаляє. Зніміть позначку з того, що хочете зберегти: захист лишається чинним.",
    items_all_btn: "Позначити все",
    items_rec_btn: "Рекомендовані",
    items_clean_btn: "Очистити вибране",
    items_empty: "Нічого не вибрано",
    items_count_t: "{n} з {total} вибрано",
    freed_t: "Звільнено {size}",
    reclaimed: "Звільнене місце",
    local_only: "Кошик і кеші: лише локальний сеанс.",
    absent: "відсутній",
    present: "наявний",
    confirm_title: "Підтвердити очищення",
    confirm_protected: "Більше нічого не змінюється: ні ваші особисті файли, ні конфігурація системи.",
    will_free_t: "Буде вилучено {size}.",
    will_items_t: "Буде вилучено {n} елемент(ів).",
    will_packages_t: "Буде вилучено {n} пакунок(ів).",
    toast_done_t: "Обслуговування: звільнено {size}",
    unit_b: "Б",
    unit_kb: "КБ",
    unit_mb: "МБ",
    unit_gb: "ГБ",
    decimal_comma: true,
};

pub const RU: MaintTr = MaintTr {
    nav_maint: "Обслуживание",
    subtitle: "Регулярная очистка Linux Debian: измерить, очистить, измерить.",
    diag_title: "Диагностика цели",
    diag_run: "Диагностика",
    diag_hint: "Измерения только для чтения: кеш APT, журналы, временные файлы, место на диске.",
    diag_empty: "Запустите диагностику, чтобы измерить занятое место перед очисткой.",
    diag_partial: "Частичные измерения: инструмент отсутствует или недостаточно прав.",
    tile_free: "Свободно",
    tile_apt: "Кеш APT",
    tile_journal: "Журналы",
    tile_tmp: "Временные",
    tile_trash: "Корзина",
    tile_caches: "Кеши",
    tile_reclaimable: "Можно звільнити",
    disk_title: "Заполнение диска",
    disk_free_of_t: "{free} свободно из {total}",
    before: "До",
    after: "После",
    delta: "Разница",
    compare_title: "Эффект очистки",
    compare_help: "Сравнение двух диагностик: что действительно освобождено.",
    unavailable: "недоступно",
    cat_system: "Система и пакеты",
    cat_logs: "Журналы и временные файлы",
    cat_universal: "Универсальные пакеты и контейнеры",
    cat_user: "Сеанс пользователя",
    task_apt_cache: "Кеш пакетов",
    task_apt_cache_desc: "Удаляет загруженные .deb (autoclean, затем clean).",
    task_apt_orphans: "Лишние пакеты",
    task_apt_orphans_desc: "Удаляет ненужные зависимости и остатки их конфигурации.",
    task_kernels: "Старые ядра",
    task_kernels_desc: "Сохраняет текущее и новейшее ядро, остальные удаляет.",
    task_journal: "Журналы systemd",
    task_journal_desc: "Очищает журналы старше выбранного срока хранения.",
    task_tmp: "Временные файлы",
    task_tmp_desc: "Применяет /etc/tmpfiles.d: удаляются только просроченные файлы.",
    task_snap: "Ревизии Snap",
    task_snap_desc: "Удаляет старые отключённые ревизии.",
    task_flatpak: "Flatpak",
    task_flatpak_desc: "Удаляет неиспользуемые среды и приложения.",
    task_docker: "Docker",
    task_docker_desc: "Удаляет остановленные контейнеры, лишние образы и кеш сборки.",
    task_trash: "Корзина",
    task_trash_desc: "Очищает корзину вашего сеанса, не трогая остальное.",
    task_caches: "Кеши пользователя",
    task_caches_desc: "Миниатюры, шрифты, шейдеры и кеш pip: восстанавливаются по необходимости.",
    n_packages: "{n} пакет(ов)",
    n_kernels: "{n} ядер",
    n_revisions: "{n} ревизий",
    running_kernel_t: "текущее ядро: {v}",
    done: "Готово",
    retention: "Хранить",
    days_t: "{n} д",
    seq_step_t: "Шаг {i}/{n}",
    seq_done: "Последовательность завершена",
    items_title: "Элементы для очистки",
    items_hint: "Каждая процедура, её размер и что она удаляет. Снимите отметку с того, что хотите сохранить: защита продолжает действовать.",
    items_all_btn: "Отметить всё",
    items_rec_btn: "Рекомендуемые",
    items_clean_btn: "Очистить выбранное",
    items_empty: "Ничего не выбрано",
    items_count_t: "{n} из {total} выбрано",
    freed_t: "Освобождено {size}",
    reclaimed: "Освобождённое место",
    local_only: "Корзина и кеши: только локальный сеанс.",
    absent: "отсутствует",
    present: "есть",
    confirm_title: "Подтвердить очистку",
    confirm_protected: "Больше ничего не затрагивается: ни ваши личные файлы, ни конфигурация системы.",
    will_free_t: "Будет удалено {size}.",
    will_items_t: "Будет удалено {n} элемент(ов).",
    will_packages_t: "Будет удалено {n} пакет(ов).",
    toast_done_t: "Обслуживание: освобождено {size}",
    unit_b: "Б",
    unit_kb: "КБ",
    unit_mb: "МБ",
    unit_gb: "ГБ",
    decimal_comma: true,
};

impl MaintTr {
    /// « 412 Mo libérés ».
    pub fn freed(&self, size: &str) -> String {
        super::rep(self.freed_t, &[("{size}", size)])
    }

    /// « 1,2 Go libres sur 460 Go ».
    pub fn disk_free_of(&self, free: &str, total: &str) -> String {
        super::rep(self.disk_free_of_t, &[("{free}", free), ("{total}", total)])
    }

    /// « 14 j ».
    pub fn days(&self, n: u32) -> String {
        super::rep(self.days_t, &[("{n}", &n.to_string())])
    }

    /// « Étape 2/5 ».
    pub fn step(&self, i: usize, n: usize) -> String {
        super::rep(
            self.seq_step_t,
            &[("{i}", &i.to_string()), ("{n}", &n.to_string())],
        )
    }

    pub fn will_free(&self, size: &str) -> String {
        super::rep(self.will_free_t, &[("{size}", size)])
    }

    /// « 4 sur 9 sélectionnés ».
    pub fn items_count(&self, n: usize, total: usize) -> String {
        super::rep(
            self.items_count_t,
            &[("{n}", &n.to_string()), ("{total}", &total.to_string())],
        )
    }

    pub fn will_items(&self, n: usize) -> String {
        super::rep(self.will_items_t, &[("{n}", &n.to_string())])
    }

    pub fn will_packages(&self, n: usize) -> String {
        super::rep(self.will_packages_t, &[("{n}", &n.to_string())])
    }

    pub fn toast_done(&self, size: &str) -> String {
        super::rep(self.toast_done_t, &[("{size}", size)])
    }

    pub fn n_packages(&self, n: usize) -> String {
        super::rep(self.n_packages, &[("{n}", &n.to_string())])
    }

    pub fn n_kernels(&self, n: usize) -> String {
        super::rep(self.n_kernels, &[("{n}", &n.to_string())])
    }

    pub fn n_revisions(&self, n: usize) -> String {
        super::rep(self.n_revisions, &[("{n}", &n.to_string())])
    }

    pub fn running_kernel(&self, v: &str) -> String {
        super::rep(self.running_kernel_t, &[("{v}", v)])
    }

    /// Taille lisible dans la langue courante : « 1,2 Go », « 1.2 GB »,
    /// « 906 Mo ». Une seule décimale, séparateur selon la langue.
    pub fn size(&self, bytes: u64) -> String {
        const KB: f64 = 1024.0;
        let b = bytes as f64;
        let (value, unit) = if b >= KB * KB * KB {
            (b / (KB * KB * KB), self.unit_gb)
        } else if b >= KB * KB {
            (b / (KB * KB), self.unit_mb)
        } else if b >= KB {
            (b / KB, self.unit_kb)
        } else {
            return format!("{bytes} {}", self.unit_b);
        };
        let mut num = format!("{value:.1}");
        if self.decimal_comma {
            num = num.replace('.', ",");
        }
        format!("{num} {unit}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Toutes les langues doivent fournir chaque chaîne : un champ vide
    /// afficherait un écran muet dans une langue.
    fn all_strings(t: &MaintTr) -> Vec<(&'static str, &'static str)> {
        vec![
            ("nav_maint", t.nav_maint),
            ("subtitle", t.subtitle),
            ("diag_title", t.diag_title),
            ("diag_run", t.diag_run),
            ("diag_hint", t.diag_hint),
            ("diag_empty", t.diag_empty),
            ("diag_partial", t.diag_partial),
            ("tile_free", t.tile_free),
            ("tile_apt", t.tile_apt),
            ("tile_journal", t.tile_journal),
            ("tile_tmp", t.tile_tmp),
            ("tile_trash", t.tile_trash),
            ("tile_caches", t.tile_caches),
            ("tile_reclaimable", t.tile_reclaimable),
            ("items_title", t.items_title),
            ("items_hint", t.items_hint),
            ("items_all_btn", t.items_all_btn),
            ("items_rec_btn", t.items_rec_btn),
            ("items_clean_btn", t.items_clean_btn),
            ("items_empty", t.items_empty),
            ("items_count_t", t.items_count_t),
            ("disk_title", t.disk_title),
            ("disk_free_of_t", t.disk_free_of_t),
            ("before", t.before),
            ("after", t.after),
            ("delta", t.delta),
            ("compare_title", t.compare_title),
            ("compare_help", t.compare_help),
            ("unavailable", t.unavailable),
            ("cat_system", t.cat_system),
            ("cat_logs", t.cat_logs),
            ("cat_universal", t.cat_universal),
            ("cat_user", t.cat_user),
            ("task_apt_cache", t.task_apt_cache),
            ("task_apt_cache_desc", t.task_apt_cache_desc),
            ("task_apt_orphans", t.task_apt_orphans),
            ("task_apt_orphans_desc", t.task_apt_orphans_desc),
            ("task_kernels", t.task_kernels),
            ("task_kernels_desc", t.task_kernels_desc),
            ("task_journal", t.task_journal),
            ("task_journal_desc", t.task_journal_desc),
            ("task_tmp", t.task_tmp),
            ("task_tmp_desc", t.task_tmp_desc),
            ("task_snap", t.task_snap),
            ("task_snap_desc", t.task_snap_desc),
            ("task_flatpak", t.task_flatpak),
            ("task_flatpak_desc", t.task_flatpak_desc),
            ("task_docker", t.task_docker),
            ("task_docker_desc", t.task_docker_desc),
            ("task_trash", t.task_trash),
            ("task_trash_desc", t.task_trash_desc),
            ("task_caches", t.task_caches),
            ("task_caches_desc", t.task_caches_desc),
            ("n_packages", t.n_packages),
            ("n_kernels", t.n_kernels),
            ("n_revisions", t.n_revisions),
            ("running_kernel_t", t.running_kernel_t),
            ("done", t.done),
            ("retention", t.retention),
            ("days_t", t.days_t),
            ("seq_step_t", t.seq_step_t),
            ("seq_done", t.seq_done),
            ("freed_t", t.freed_t),
            ("reclaimed", t.reclaimed),
            ("local_only", t.local_only),
            ("absent", t.absent),
            ("present", t.present),
            ("confirm_title", t.confirm_title),
            ("confirm_protected", t.confirm_protected),
            ("will_free_t", t.will_free_t),
            ("will_items_t", t.will_items_t),
            ("will_packages_t", t.will_packages_t),
            ("toast_done_t", t.toast_done_t),
            ("unit_b", t.unit_b),
            ("unit_kb", t.unit_kb),
            ("unit_mb", t.unit_mb),
            ("unit_gb", t.unit_gb),
        ]
    }

    #[test]
    fn aucune_chaine_vide_dans_les_huit_langues() {
        for (name, t) in [
            ("fr", &FR),
            ("en", &EN),
            ("es", &ES),
            ("de", &DE),
            ("pt", &PT),
            ("it", &IT),
            ("uk", &UK),
            ("ru", &RU),
        ] {
            for (field, value) in all_strings(t) {
                assert!(
                    !value.trim().is_empty(),
                    "{name} : chaîne vide pour {field}"
                );
            }
        }
    }

    /// Les gabarits utilisés avec `rep()` doivent contenir leurs jetons.
    /// Les tailles suivent la langue : virgule et unités françaises d'un
    /// côté, point et unités anglaises de l'autre.
    #[test]
    fn tailles_localisees() {
        assert_eq!(FR.size(0), "0 o");
        assert_eq!(FR.size(512), "512 o");
        assert_eq!(FR.size(1024), "1,0 Ko");
        assert_eq!(FR.size(906 * 1024 * 1024), "906,0 Mo");
        assert_eq!(FR.size(3 * 1024 * 1024 * 1024 / 2), "1,5 Go");
        assert_eq!(EN.size(1536 * 1024 * 1024), "1.5 GB");
        assert_eq!(EN.size(2048), "2.0 KB");
        assert_eq!(RU.size(1024 * 1024), "1,0 МБ");
        assert_eq!(DE.size(1024), "1,0 KB");
        // Aucune unité vide, même en repli.
        for t in [&FR, &EN, &ES, &DE, &PT, &IT, &UK, &RU] {
            assert!(!t.size(4096).is_empty());
        }
    }

    #[test]
    fn gabarits_coherents() {
        for t in [&FR, &EN, &ES, &DE, &PT, &IT, &UK, &RU] {
            assert!(t.disk_free_of_t.contains("{free}") && t.disk_free_of_t.contains("{total}"));
            assert!(t.days_t.contains("{n}"));
            assert!(t.seq_step_t.contains("{i}") && t.seq_step_t.contains("{n}"));
            assert!(t.freed_t.contains("{size}"));
            assert!(t.will_free_t.contains("{size}"));
            assert!(t.will_items_t.contains("{n}"));
            assert!(t.will_packages_t.contains("{n}"));
            assert!(t.toast_done_t.contains("{size}"));
            assert!(t.n_packages.contains("{n}"));
            assert!(t.n_kernels.contains("{n}"));
            assert!(t.n_revisions.contains("{n}"));
            assert!(t.running_kernel_t.contains("{v}"));
        }
    }
}
