# Bastion

**[Français](#fr)** · **[English](#en)**

---

<a id="fr"></a>

## Français

**Interface graphique simple, sobre et élégante pour gérer intégralement UFW, Fail2Ban et ClamAV — et pour entretenir un Linux Debian (cache APT, journaux, temporaires, corbeille, noyaux, Snap/Flatpak/Docker) — en local ou sur un ordinateur distant via SSH.**

Maquette de l'interface pour la faire évoluer : **[UI/](UI/README.md)** (document FigCraft, aperçus et SVG).

Écrite en Rust pur (interface [egui](https://github.com/emilk/egui), client SSH [russh](https://github.com/Eugeny/russh) embarqué), distribuée en **AppImage** autonome. Interface disponible en **huit langues : français, anglais, espagnol, allemand, portugais, italien, ukrainien et russe** (détection automatique, modifiable dans les réglages).

### Captures d'écran

**Connexion** — fenêtre compacte (360–720 px) : navigation en bas d'écran, cartes empilées.

![Écran de connexion](screenshots/connexion.png)

**Pare-feu** — fenêtre large : bandeau d'état, trois indicateurs, politiques et journalisation réunies, table des règles.

![Écran Pare-feu](screenshots/pare-feu.png)

**Fail2Ban** — maître-détail : la liste des prisons à gauche, le détail et le bannissement à droite (thème sombre).

![Écran Fail2Ban](screenshots/fail2ban.png)

Politique Fail2Ban recommandée : ce qu'elle change, ce qui s'applique réellement, et un bouton pour l'appliquer — ici sur une machine encore réglée aux valeurs d'origine.

![Politique Fail2Ban](screenshots/fail2ban-politique.png)

**Antivirus** — services ClamAV, bases de signatures et analyse à la demande.

![Écran Antivirus](screenshots/antivirus.png)

**Entretien** — un seul bloc : les **éléments à nettoyer**, une case par routine avec sa mesure réelle, et un bouton pour lancer la sélection. En fenêtre large, la liste s'affiche en deux colonnes ; en fenêtre étroite, elle s'empile.

![Écran Entretien](screenshots/entretien.png)

Pendant une passe, l'écran devient le suivi du travail : étape en cours (roue + compteur), étapes faites avec le gain mesuré, étapes à venir, barre de progression.

![Séquence d'entretien](screenshots/entretien-sequence.png)

Après la passe : le bilan, puis la comparaison **avant/après** qui porte le détail chiffré — aucune valeur n'est répétée ailleurs.

![Effet du nettoyage](screenshots/entretien-sombre.png)

En fenêtre étroite (360 px), la liste s'empile et la navigation passe en bas d'écran ; il n'y a **aucune barre supérieure** : la cible courante vit dans le pied de la barre latérale, et l'écran gagne toute sa hauteur.

![Entretien en fenêtre étroite](screenshots/entretien-etroit.png)

**Service absent** — chaque écran dépendant d'un paquet propose de l'installer, avec une confirmation qui annonce exactement les paquets et les règles appliquées.

![Service absent](screenshots/installation.png)

Confirmation d'installation d'UFW sur une cible SSH jointe sur le port 2222 : le port d'administration reste ouvert, aucun autre.

![Confirmation d'installation](screenshots/installation-confirmation.png)

**Journal** — chaque commande exécutée, horodatée, avec son code de retour.

![Écran Journal](screenshots/journal.png)

**Paramètres** — langue (8), thème système/clair/sombre, taille de texte, actualisation automatique, raccourcis et données locales.

![Écran Paramètres](screenshots/reglages.png)

---

### Interface

Une seule grammaire visuelle pour les sept écrans, pensée pour être lue d'un coup d'œil :

- **Aucune barre supérieure** : la cible courante (« Local (assistant root) », « user@hôte » ou « Non connecté ») est affichée une seule fois, en pied de barre latérale, avec la version. Actualisation par carte et `Ctrl+R`, réglages et journal dans la navigation, déconnexion sur l'écran Connexion — rien n'est répété ;
- **Titre et sous-titre d'écran**, puis des **cartes** de 13 px de rayon, sans ombre : la profondeur vient des couches de couleur (chrome plus sombre, fond de travail, cartes) ;
- **Tuiles de chiffres** en haut des écrans de domaine (règles / autorisations / blocages, prisons / bannies / échecs) : un chiffre par tuile, jamais deux fois la même information — l'entretien, lui, se lit comme une liste cochable, avec une jauge de disque et un total « récupérable » ;
- **Liste cochable et chronologie** pour l'entretien : une ligne par routine avec sa mesure, une sélection qui se règle d'un clic, puis, pendant la passe, les étapes (fait / en cours / à venir) et la comparaison avant/après chiffrée ;
- **Accent terracotta unique** (repris de l'icône) ; le vert, l'ambre et le rouge restent réservés aux états — jamais de couleur décorative ;
- **Mode compact** sous 720 px : la barre latérale devient une navigation basse et les colonnes secondaires des tableaux s'effacent ;
- **Thème système / clair / sombre**, taille de texte réglable, contrastes AA vérifiés par des tests.

Le détail des choix (personas, parcours, décisions refusées) est dans **[docs/ERGONOMIE.md](docs/ERGONOMIE.md)**.

---

### Fonctionnalités

#### Pare-feu UFW
- État du pare-feu en un coup d'œil (actif/inactif, service, version), activation/désactivation avec confirmation et interrupteur unique ;
- Politiques par défaut (entrée / sortie / routage : autoriser, refuser, rejeter) et niveau de journalisation réunis dans une seule carte, appliqués immédiatement ;
- Règles : liste numérotée, recherche instantanée, ajout (port, plage, liste, service, profil d'application, adresse source/destination CIDR, position d'insertion, commentaire) avec **aperçu de la commande exacte**, suppression avec confirmation ;
- Rapport UFW, rechargement, réinitialisation (double confirmation par saisie).

#### Fail2Ban
- État du service (démarrer / arrêter / redémarrer / recharger) et trois indicateurs : prisons, IP bannies, échecs ;
- Prisons : liste filtrable à colonnes alignées, détail (échecs, bannies, fichiers surveillés, bantime / findtime / maxretry) ;
- Bannir / débannir une IP (avec annulation par notification), liste globale (« toutes les IP bannies ») ;
- **Politique recommandée pour un ordinateur à usage quotidien** : carte dédiée qui explique les réglages, affiche les **valeurs réellement en vigueur** (lues sur la prison sshd, donc jamais une promesse) et permet de les (ré)appliquer. Quatre essais ratés en 10 minutes suffisent à bannir, le bannissement dure 1 heure et **double à chaque récidive jusqu'à une semaine**, la prison `sshd` est activée et la machine elle-même n'est jamais bannie ;
- Journaux du service (`journalctl -u fail2ban`) et blocages UFW (`journalctl -k --grep UFW`).

#### Antivirus ClamAV
- État des services `clamav-daemon` et `clamav-freshclam` (démarrer / redémarrer / arrêter) ;
- Bases de signatures : moteur, nombre de signatures, date, mise à jour à la demande ;
- Analyse à la demande d'un chemin (via le démon quand il est actif, sinon autonome) — lecture seule, aucun fichier n'est modifié ni supprimé ; pendant l'analyse, roue rouge, compteur de temps et **avancement en direct** (fichier annoncé par ClamAV, nombre de fichiers vus, menaces), puis résultats listés en clair ;
- **Plafond de processeur optionnel (70 %)** : l'analyse passe alors par un scope systemd transitoire (`CPUQuota=70%`, noyau/cgroup v2) — le reste de la machine garde ses cœurs ; le plafond impose le moteur autonome, le démon analysant dans son propre service ;
- Journaux `clamd` et `freshclam`.

#### Entretien
- **Diagnostic** en lecture seule : espace libre, cache APT, journaux systemd, fichiers temporaires, corbeille et caches utilisateur, nombre de noyaux supprimables, révisions Snap, présence de Flatpak/Docker ; jauge d'occupation du disque ;
- **Comparaison avant/après** : chaque mesure est reprise après la passe, l'écart est affiché en clair (vert lorsque la nouvelle est bonne) avec l'**espace récupéré** ;
- **Sélection recommandée** (tâches sûres, dans l'ordre : cache APT, orphelins, journaux 30 j, temporaires, puis corbeille et caches) et **toutes les routines cochables une à une** : cache APT, paquets orphelins, anciens noyaux, journaux (rétention 7/14/30 j), temporaires, révisions Snap désactivées, Flatpak inutilisés, données Docker non utilisées ;
- **Éléments à nettoyer, directement sur l'écran** : une case à cocher par routine, sa mesure réelle (octets, paquets, noyaux, révisions) et son explication en infobulle ; « tout cocher » et « sélection recommandée » en un clic ; le lancement réordonne la sélection dans l'ordre de sécurité, jamais dans l'ordre des clics ; à 0 sélection, le bouton se désactive ;
- **Pendant l'exécution** : roue, compteur de temps, étape courante mise en évidence, gain de chaque étape terminée ; **après** : coche, gain mesuré et notification de bilan ;
- **Garde-fous visibles** : chaque action demande confirmation et rappelle ce qui sera supprimé et ce qui ne le sera pas. Les noyaux conservent toujours le noyau en cours et le plus récent ; les volumes Docker ne sont jamais supprimés ; corbeille et caches ne sont proposés qu'en session locale. Détail complet : **[docs/ENTRETIEN.md](docs/ENTRETIEN.md)**.

#### Installation des services
- Si **UFW**, **Fail2Ban** ou **ClamAV** manque sur la cible, l'écran concerné se réduit à un bandeau qui propose de l'installer — en local comme en SSH, sans terminal ;
- La confirmation annonce les **paquets exacts** et les **réglages appliqués** ; l'opération exige les droits root et se déroule sous les yeux (roue + compteur), chaque commande étant journalisée ;
- **UFW : rien de plus que le strict nécessaire.** Politique entrante « refusé », sortante « autorisée », **seul le port SSH de la connexion** est ouvert (`comment 'SSH (Bastion)'`), puis le pare-feu est activé — dans cet ordre, et jamais activé si la règle SSH a échoué. Aucun autre port (HTTP, SMB, mDNS…) n'est ouvert ;
- Fail2Ban est activé au démarrage et démarré ; ClamAV installe `clamav`, `clamav-daemon`, `clamav-freshclam` et `clamdscan` — le client du démon, paquet distinct depuis Debian 11 et seulement *recommandé* par `clamav-daemon` — activés puis démarrés (un démarrage lent n'invalide pas l'installation) ; si `clamdscan` manque malgré tout, l'analyse se replie sur `clamscan` et l'écran Antivirus propose de l'ajouter ;
- Après coup, la sonde et les données de l'écran sont rechargées automatiquement.

#### Accès
- **Local** : une seule authentification root par session (polkit/`pkexec`), via un assistant minimal à liste blanche stricte ;
- **SSH** : mot de passe ou clé privée (avec phrase secrète), profils enregistrés, préfixe `sudo` optionnel, validation de la clé du serveur à la première connexion (TOFU) et alerte si elle change.

#### Confort
- **Interface responsive mobile-first** : sous 720 px de large (fenêtre réduite, petit écran), la navigation passe en bas d'écran, les tuiles s'empilent en une colonne et les tableaux masquent leurs colonnes secondaires ; plus large, les cartes forment une grille multi-colonnes et la navigation devient une barre latérale (224 px) ;
- Fenêtre par défaut 1040 × 820 (barre latérale + deux colonnes), redimensionnable de 360 × 480 à l'écran entier ;
- Journal intégré : chaque commande exécutée — et chaque nettoyage local — est horodaté et visible (filtres comptés, copie d'une ligne ou de la vue, effacement confirmé) ;
- Actualisation automatique (3–60 s), notifications de succès désactivables, annulation des bannissements/débannissements ;
- Notifications d'erreur non répétitives : un message fermé (`croix` ou `Échap`) ne revient pas à chaque cycle d'actualisation — il reste visible dans la barre d'état ;
- Thème système/clair/sombre, taille de texte réglable (A− / A / A+), raccourcis clavier (`Ctrl+1…7`, `Ctrl+R`, `Ctrl+N`, `Échap`) ;
- Langue : français, anglais, espagnol, allemand, portugais, italien, ukrainien, russe — détectée au premier lancement, persistée.

### Sécurité (en bref)

| Mécanisme | Détail |
|---|---|
| Escalade root unique | Le premier accès aux outils lance `pkexec bastion --serve …` : **une** demande de mot de passe par session. L'assistant root n'exécute qu'une liste close de programmes et de formes d'arguments (`ufw`, `fail2ban-client`, `systemctl`, `journalctl`, `clamscan`, `clamdscan`, et pour l'entretien `apt-get`, `systemd-tmpfiles`, `dpkg-query`, `du`, `df`, `uname`, `snap`, `flatpak`, `docker`), validée par une liste blanche structurelle des deux côtés (interface + assistant). |
| Installation sous contrôle | Le bouton « Installer » ne transporte qu'un service (`ufw`, `fail2ban`, `clamav`) et le port SSH à préserver. Côté cœur, la séquence est figée : `apt-get update` puis `apt-get install -y --no-install-recommends` avec **trois jeux de paquets exacts** (rien d'autre n'est installable), les politiques UFW, la règle SSH et `ufw --force enable`. Une étape obligatoire en échec arrête tout : le pare-feu n'est **jamais** activé sans la règle SSH. |
| Politique Fail2Ban écrite sans surface d'injection | L'assistant root accepte un programme **symbolique** (`bastion-jail-policy`) qui ne prend **aucun argument** : il dépose `/etc/fail2ban/jail.d/50-bastion.conf`, dont le contenu et le chemin sont des constantes du cœur. Écriture atomique (temporaire + `rename`, liens symboliques remplacés sans être suivis), refus si Fail2Ban n'est pas installé, et **réservée à la machine locale** : la configuration système ne traverse jamais le réseau. |
| Entretien sans racine pour l'utilisateur | Corbeille et caches appartiennent à l'utilisateur : nettoyés par l'interface (jamais par l'assistant root), chemins vérifiés dans `$HOME`, liens symboliques non suivis, cibles liées refusées. Le détail des commandes et garde-fous est dans **[docs/ENTRETIEN.md](docs/ENTRETIEN.md)**. |
| Pas de shell | En local, exécution par argv direct. En SSH, chaque argument est échappé POSIX (`quote_shell`, testé unitairement). Aucune injection possible. |
| Socket UNIX privée | Emplacement **imposé** (`/run/user/<uid>/bastion.sock`, ou un sous-dossier 0700 de `/tmp` hors session systemd), permissions 0600, dossier vérifié (vrai dossier, propriétaire, fermé au groupe et aux autres). Le chemin fourni en ligne de commande à l'assistant root ne permet donc ni de créer ni de supprimer un fichier ailleurs — un fichier existant qui n'est pas une socket est **refusé**, jamais supprimé. |
| Identité vérifiée des deux côtés | Le serveur refuse tout client dont l'uid n'est pas l'invocateur (`SO_PEERCRED`) ; le client refuse toute socket qui n'est pas tenue par root : une socket tenue par le compte de l'utilisateur ne peut pas se faire passer pour l'assistant et fabriquer des résultats. Arrêt automatique après inactivité. |
| Assistant intègre | Le binaire recopié hors du montage AppImage est comparé **octet pour octet** à l'application avant d'être lancé en root (et non « de la même taille ») : une substitution dans le cache utilisateur ne passe pas. |
| Mots de passe | Jamais écrits sur le disque, effacés de la mémoire après connexion ; `Debug` masqué (un `{:?}` accidentel ne recopie ni mot de passe ni phrase de clé). |
| Journal et configuration | Dossier `~/.config/bastion` en 0700, `journal.log` en 0600 : l'historique des commandes n'est lisible que par l'utilisateur. |
| Sorties bornées | Une analyse de plusieurs millions de fichiers n'accumule pas sa sortie en mémoire : seul ce qui décide du verdict est conservé, plafonné à 1 Mio, lignes d'avancement écartées. |
| Clés de serveur | Empreinte SHA256 affichée à la 1re connexion, mémorisée, alerte forte si elle change. |

L'ergonomie complète (personas, parcours, système de design, décisions refusées) est étudiée dans **[docs/ERGONOMIE.md](docs/ERGONOMIE.md)**.

### Utilisation

```bash
# Rendre exécutable puis lancer :
chmod +x Bastion-0.4.3-x86_64.AppImage
./Bastion-0.4.3-x86_64.AppImage
```

- **Cet ordinateur** → *Se connecter* → saisissez votre mot de passe une fois (agent polkit de votre bureau) ;
- **SSH** → hôte, port, utilisateur, mot de passe ou clé, *Se connecter* (l'option « via sudo » convient aux connexions non-root).

La langue se choisit dans **Paramètres → Apparence → Langue** (FR / EN / ES / DE / PT / IT / UK / RU) ; la détection initiale suit `LANG`/`LC_MESSAGES`. Le thème suit le système par défaut, ou se fixe en clair/sombre.

> **GLIBC** — l'AppImage **n'exige que glibc ≥ 2.39** (vérifié à chaque empaquetage) : il fonctionne sur Debian 13 (glibc 2.41), Ubuntu 24.04 (2.39) et au-delà. L'AppImage est compilé sur Debian forky/sid (glibc 2.43) : les quelques symboles re-versionnés par cette version (`acosf`, `asinf`, `atan2f`, `acoshf`, `coshf`, `sinhf`, `cosh`, `sinh`) sont fournis localement par `crates/bastion/src/glibc_compat.rs`, sinon le binaire réclamerait `GLIBC_2.43` et échouerait sur Debian 13 avec `version 'GLIBC_2.43' not found`. `packaging/build.sh` refuse désormais un binaire qui dépasserait la cible `TARGET_GLIBC` (2.41 par défaut, surchargeable : `TARGET_GLIBC=2.39 ./packaging/build.sh`) ; compiler sur la distribution cible la plus ancienne reste la meilleure garantie.

### Compilation depuis les sources

```bash
# Prérequis : Rust (rustup), gcc (paquet build-essential)
cargo build --release            # binaire : target/release/bastion
cargo test --offline             # 130 tests : parseurs, liste blanche, entretien, protocole, i18n, mise en page, contrastes
cargo check --offline            # aucun avertissement attendu
# Deux tests sont ignorés par défaut, dont le harnais de captures (ci-dessous).

# AppImage complet :
./packaging/build.sh             # → dist/Bastion-<version>-x86_64.AppImage
```

Les captures d'écran du README sont produites par un test ignoré qui rastérise l'interface hors écran (aucun serveur graphique requis) :

```bash
cargo test --offline --bin bastion captures -- --ignored --nocapture
# → /tmp/bastion-snapshots/*.png
```

### Architecture

```
crates/
├── bastion-core/         # Aucune dépendance graphique — testable isolément
│   ├── exec.rs           # CommandSpec + liste blanche + échappement shell
│   ├── ufw.rs            # Commandes ufw + parseurs (status verbose/numbered…)
│   ├── fail2ban.rs       # Commandes fail2ban-client + parseurs tolérants
│   ├── clamav.rs         # Commandes clamd/freshclam + parseurs
│   ├── maintenance.rs    # Entretien : diagnostic, routines, politique noyaux
│   ├── local.rs          # Transport root direct
│   ├── helper.rs         # Assistant root (serveur socket UNIX + client)
│   ├── ssh.rs            # Transport russh (TOFU, sudo, auth mot de passe/clé)
│   ├── op.rs             # Opérations de haut niveau (Op → OpResult)
│   └── model.rs          # Règles, prisons, états…
└── bastion/              # Interface egui
    ├── app.rs            # État, événements worker, opérations pendantes, raccourcis
    ├── worker.rs         # Thread async ↔ UI (journalisation de chaque commande)
    ├── theme.rs          # Palettes clair/sombre (3 couches), échelles texte/espace/forme
    ├── components.rs     # Design system : cartes, boutons, tuiles, champs, switch, tableaux
    ├── modal.rs          # Confirmations, ajout de règle, clé serveur…
    ├── toast.rs          # Notifications ancrées au-dessus de la barre d'état
    ├── glibc_compat.rs   # Shim GLIBC : l'AppImage n'exige que la 2.39
    ├── i18n/             # Traductions FR / EN / ES / DE / PT / IT / UK / RU, détection
    ├── snapshots.rs      # Harnais de captures (rastériseur + PNG, 26 cas)
    └── ui/               # 7 écrans (connexion, pare-feu, fail2ban, antivirus, entretien, journal, réglages)
```

### Limites connues (v1)

- Pas de réordonnancement glisser-déposer des règles (insertion par position disponible) ;
- Pas d'édition de `jail.local` par formulaire (gestion par les commandes officielles uniquement) ;
- La journalisation système en SSH suppose `systemd` sur la cible ;
- L'AppImage exige glibc ≥ 2.39 ; sur une distribution plus ancienne (Debian 12, glibc 2.36), recompilez avec `packaging/build.sh` sur la cible.

### Licence

GPL-3.0 — voir [LICENSE](LICENSE). Polices [IBM Plex](https://github.com/IBM/plex) (OFL) et [Material Icons](https://github.com/google/material-design-icons) (Apache 2.0) embarquées avec leurs licences respectives.

[Read this page in English ↓](#en)

---

<a id="en"></a>

## English

**A simple, sober and elegant graphical interface to fully manage UFW, Fail2Ban and ClamAV — and to maintain a Debian Linux box (APT cache, logs, temporary files, trash, kernels, Snap/Flatpak/Docker) — locally or on a remote machine over SSH.**

Interface mockup to evolve it: **[UI/](UI/README.md)** (FigCraft document, previews and SVG).

Written in pure Rust (interface [egui](https://github.com/emilk/egui), embedded [russh](https://github.com/Eugeny/russh) SSH client), shipped as a self-contained **AppImage**. The interface speaks **eight languages: French, English, Spanish, German, Portuguese, Italian, Ukrainian and Russian** (automatic detection, changeable in the settings).

### Screenshots

**Connection** — compact window (360–720 px): navigation at the bottom, stacked cards.

![Connection screen](screenshots/connexion.png)

**Firewall** — wide window: status header, three counters, policies and logging in one card, rules table.

![Firewall screen](screenshots/pare-feu.png)

**Fail2Ban** — master/detail: jail list on the left, details and banning on the right (dark theme).

![Fail2Ban screen](screenshots/fail2ban.png)

Recommended Fail2Ban policy: what it changes, what is actually in force, and a button to apply it — here on a machine still using the stock settings.

![Fail2Ban policy](screenshots/fail2ban-politique.png)

**Antivirus** — ClamAV services, signature databases and on-demand scanning.

![Antivirus screen](screenshots/antivirus.png)

**Maintenance** — a single block: the **items to clean**, one checkbox per routine with its real measured size, and a button to run the selection. The list goes two-column in a wide window and stacks in a narrow one.

![Maintenance screen](screenshots/entretien.png)

While a pass runs, the screen becomes the work tracker: current step (spinner + timer), finished steps with the measured gain, upcoming steps, progress bar.

![Maintenance run](screenshots/entretien-sequence.png)

Once the pass is over: a one-line summary, then the **before/after** comparison carrying the figures — no value is repeated elsewhere.

![Cleanup result](screenshots/entretien-sombre.png)

In a narrow window (360 px) the list stacks and navigation moves to the bottom; there is **no top bar**: the current target lives in the sidebar footer, and the screen gets its full height.

![Maintenance in a narrow window](screenshots/entretien-etroit.png)

**Service missing** — every screen that depends on a package offers to install it, with a confirmation that states the exact packages and rules applied.

![Missing service](screenshots/installation.png)

Installing UFW on an SSH target reached on port 2222: the administration port stays open, no other.

![Installation confirmation](screenshots/installation-confirmation.png)

**Journal** — every executed command, timestamped, with its return code.

![Journal screen](screenshots/journal.png)

**Settings** — language (8), system/light/dark theme, text size, auto-refresh, shortcuts and local data.

![Settings screen](screenshots/reglages.png)

---

### Interface

One single visual grammar for the seven screens, designed to be read at a glance:

- **No top bar**: the current target (“Local (root helper)”, “user@host” or “Not connected”) is shown once, in the sidebar footer, next to the version. Refresh per card and `Ctrl+R`, settings and journal in the navigation, disconnect on the Connection screen — nothing is repeated;
- **Screen title and subtitle**, then **cards** with 13 px corners and no shadow: depth comes from colour layers (darker chrome, work background, cards);
- **Number tiles** at the top of domain screens (rules / allows / blocks, jails / banned / failures): one figure per tile, never the same information twice — maintenance reads as a check list instead, with a disk gauge and a “reclaimable” total;
- **Check list and timeline** for maintenance: one line per routine with its measure, a one-click selection, then, during the pass, the steps (done / running / upcoming) and the numeric before/after comparison;
- **Single terracotta accent** (taken from the icon); green, amber and red stay reserved for states — never decorative colour;
- **Compact mode** below 720 px: the sidebar becomes bottom navigation and secondary table columns fade out;
- **System / light / dark theme**, adjustable text size, AA contrast verified by tests.

The rationale behind every choice (personas, journeys, rejected options) is detailed in **[docs/ERGONOMIE.md](docs/ERGONOMIE.md)** (in French).

---

### Features

#### UFW firewall
- Firewall state at a glance (active/inactive, service, version), enable/disable with confirmation and a single switch;
- Default policies (incoming / outgoing / routed: allow, deny, reject) and logging level gathered in one card, applied immediately;
- Rules: numbered list, instant search, add (port, range, list, service, application profile, source/destination CIDR address, insertion position, comment) with a **preview of the exact command**, delete with confirmation;
- UFW report, reload, reset (double confirmation by typing).

#### Fail2Ban
- Service state (start / stop / restart / reload) and three counters: jails, banned IPs, failures;
- Jails: filterable list with aligned columns, details (failures, banned, watched files, bantime / findtime / maxretry);
- Ban / unban an IP (with undo through a notification), global list (“all banned IPs”);
- **Recommended policy for an everyday computer**: a dedicated card explaining the settings, showing the **values actually in force** (read from the `sshd` jail, therefore never a promise) and letting you (re)apply them. Four failed attempts within 10 minutes are enough to ban, the ban lasts 1 hour and **doubles on every repeat offence up to one week**, the `sshd` jail is enabled and the machine itself is never banned;
- Service logs (`journalctl -u fail2ban`) and UFW blocks (`journalctl -k --grep UFW`).

#### ClamAV antivirus
- State of the `clamav-daemon` and `clamav-freshclam` services (start / restart / stop);
- Signature databases: engine, signature count, date, on-demand update;
- On-demand scan of a path (through the daemon when it runs, standalone otherwise) — read-only, no file is modified or deleted; while scanning, a red spinner, a timer and a **live progress view** (the file ClamAV just announced, the number of files seen, threats), then results listed in plain text;
- **Optional CPU cap (70%)**: the scan then runs inside a transient systemd scope (`CPUQuota=70%`, kernel/cgroup v2) — the rest of the machine keeps its cores; the cap forces the standalone engine, since the daemon does its work in its own service;
- `clamd` and `freshclam` logs.

#### Maintenance
- Read-only **diagnosis**: free space, APT cache, systemd logs, temporary files, user trash and caches, number of removable kernels, Snap revisions, Flatpak/Docker presence; disk usage gauge;
- **Before/after comparison**: every measure is taken again after the pass, the difference is shown in plain text (green when the news is good) with the **reclaimed space**;
- **Recommended selection** (safe tasks, in order: APT cache, orphans, 30-day logs, temporary files, then trash and caches) and **every routine checkable one by one**: APT cache, orphan packages, old kernels, logs (7/14/30-day retention), temporary files, disabled Snap revisions, unused Flatpak runtimes, unused Docker data;
- **Items to clean, directly on the screen**: one checkbox per routine, its real measure (bytes, packages, kernels, revisions) and its explanation in a tooltip; “select all” and “recommended” in one click; running the selection reorders it in safety order, never in click order; with 0 selected, the button is disabled;
- **While running**: spinner, timer, current step highlighted, gain of every finished step; **afterwards**: check mark, measured gain and a summary notification;
- **Visible safeguards**: every action asks for confirmation and recalls what will be deleted and what will not. Kernels always keep the running one and the most recent; Docker volumes are never deleted; trash and caches are only offered in a local session. Full detail: **[docs/ENTRETIEN.md](docs/ENTRETIEN.md)** (in French).

#### Installing the services
- If **UFW**, **Fail2Ban** or **ClamAV** is missing on the target, the relevant screen collapses to a banner offering to install it — locally as well as over SSH, without a terminal;
- The confirmation states the **exact packages** and the **settings applied**; the operation requires root and runs in front of you (spinner + timer), every command being journaled;
- **UFW: nothing beyond the strict minimum.** Incoming “deny”, outgoing “allow”, **only the SSH port of the connection** is opened (`comment 'SSH (Bastion)'`), then the firewall is enabled — in that order, and never enabled if the SSH rule failed. No other port (HTTP, SMB, mDNS…) is opened;
- Fail2Ban is enabled at boot and started; ClamAV installs `clamav`, `clamav-daemon`, `clamav-freshclam` and `clamdscan` — the daemon's client, a separate package since Debian 11 and only *recommended* by `clamav-daemon` — enabled then started (a slow start does not invalidate the installation); if `clamdscan` is missing anyway, the scan falls back to `clamscan` and the Antivirus screen offers to add it;
- Afterwards, the probe and the screen data are reloaded automatically.

#### Access
- **Local**: a single root authentication per session (polkit/`pkexec`), through a minimal helper with a strict allow-list;
- **SSH**: password or private key (with passphrase), saved profiles, optional `sudo` prefix, host key validation on first connection (TOFU) and a strong warning if it changes.

#### Comfort
- **Mobile-first responsive interface**: below 720 px wide (small window, small screen), navigation moves to the bottom, tiles stack in one column and tables hide their secondary columns; above, cards form a multi-column grid and navigation becomes a sidebar (224 px);
- Default window 1040 × 820 (sidebar + two columns), resizable from 360 × 480 to the whole screen;
- Built-in journal: every executed command — and every local cleanup — is timestamped and visible (counted filters, copy a line or the whole view, confirmed clearing);
- Auto-refresh (3–60 s), success notifications that can be turned off, undo of bans/unbans;
- Non-repeating error notifications: a dismissed message (`cross` or `Escape`) does not come back on every refresh cycle — it stays visible in the status bar;
- System/light/dark theme, adjustable text size (A− / A / A+), keyboard shortcuts (`Ctrl+1…7`, `Ctrl+R`, `Ctrl+N`, `Escape`);
- Language: French, English, Spanish, German, Portuguese, Italian, Ukrainian, Russian — detected on first launch, persisted.

### Security (in short)

| Mechanism | Detail |
|---|---|
| Single root escalation | The first access to the tools starts `pkexec bastion --serve …`: **one** password prompt per session. The root helper only runs a closed list of programs and argument shapes (`ufw`, `fail2ban-client`, `systemctl`, `journalctl`, `clamscan`, `clamdscan`, and for maintenance `apt-get`, `systemd-tmpfiles`, `dpkg-query`, `du`, `df`, `uname`, `snap`, `flatpak`, `docker`), validated by a structural allow-list on both sides (interface + helper). |
| Controlled installation | The “Install” button only carries one service (`ufw`, `fail2ban`, `clamav`) and the SSH port to preserve. In the core, the sequence is frozen: `apt-get update` then `apt-get install -y --no-install-recommends` with **three exact package sets** (nothing else can be installed), the UFW policies, the SSH rule and `ufw --force enable`. A failed mandatory step stops everything: the firewall is **never** enabled without the SSH rule. |
| Fail2Ban policy written without an injection surface | The root helper accepts a **symbolic** program (`bastion-jail-policy`) taking **no argument**: it writes `/etc/fail2ban/jail.d/50-bastion.conf`, whose content and path are core constants. Atomic write (temporary + `rename`, symlinks replaced without being followed), refused if Fail2Ban is not installed, and **restricted to the local machine**: system configuration never crosses the network. |
| Maintenance without root for the user | Trash and caches belong to the user: cleaned by the interface (never by the root helper), paths checked inside `$HOME`, symlinks not followed, linked targets refused. Command details and safeguards are in **[docs/ENTRETIEN.md](docs/ENTRETIEN.md)**. |
| No shell | Locally, direct argv execution. Over SSH, every argument is POSIX-escaped (`quote_shell`, unit-tested). No injection possible. |
| Private UNIX socket | **Fixed** location (`/run/user/<uid>/bastion.sock`, or a 0700 sub-directory of `/tmp` outside a systemd session), permissions 0600, directory checked (real directory, owner, closed to group and others). The path given on the root helper's command line can therefore neither create nor delete a file elsewhere — an existing file that is not a socket is **refused**, never deleted. |
| Mutual identity check | The server refuses any client whose uid is not the invoker (`SO_PEERCRED`); the client refuses any socket not held by root: a socket owned by the user's account cannot impersonate the helper and fabricate results. Automatic shutdown after inactivity. |
| Helper integrity | The binary copied out of the AppImage mount is compared **byte for byte** with the application before being launched as root (not merely “same size”): a substitution in the user cache does not pass. |
| Passwords | Never written to disk, wiped from memory after connecting; `Debug` masked (a stray `{:?}` copies neither password nor key passphrase). |
| Journal and configuration | `~/.config/bastion` is 0700, `journal.log` is 0600: command history is readable by the user only. |
| Bounded output | A scan over millions of files does not accumulate its output in memory: only what decides the verdict is kept, capped at 1 MiB, progress lines dropped. |
| Server keys | SHA256 fingerprint shown on first connection, remembered, strong warning if it changes. |

The complete ergonomics study (personas, journeys, design system, rejected options) is in **[docs/ERGONOMIE.md](docs/ERGONOMIE.md)** (in French).

### Usage

```bash
# Make executable, then run:
chmod +x Bastion-0.4.3-x86_64.AppImage
./Bastion-0.4.3-x86_64.AppImage
```

- **This computer** → *Connect* → enter your password once (your desktop's polkit agent);
- **SSH** → host, port, user, password or key, *Connect* (the “via sudo” option suits non-root logins).

The language is chosen in **Settings → Appearance → Language** (FR / EN / ES / DE / PT / IT / UK / RU); initial detection follows `LANG`/`LC_MESSAGES`. The theme follows the system by default, or can be forced to light/dark.

> **GLIBC** — the AppImage **only requires glibc ≥ 2.39** (checked on every packaging): it runs on Debian 13 (glibc 2.41), Ubuntu 24.04 (2.39) and later. The AppImage is built on Debian forky/sid (glibc 2.43): the few symbols re-versioned by that release (`acosf`, `asinf`, `atan2f`, `acoshf`, `coshf`, `sinhf`, `cosh`, `sinh`) are provided locally by `crates/bastion/src/glibc_compat.rs`, otherwise the binary would require `GLIBC_2.43` and fail on Debian 13 with `version 'GLIBC_2.43' not found`. `packaging/build.sh` now rejects a binary that would exceed the `TARGET_GLIBC` target (2.41 by default, overridable: `TARGET_GLIBC=2.39 ./packaging/build.sh`); building on the oldest target distribution remains the best guarantee.

### Building from source

```bash
# Requirements: Rust (rustup), gcc (build-essential package)
cargo build --release            # binary: target/release/bastion
cargo test --offline             # 130 tests: parsers, allow-list, maintenance, protocol, i18n, layout, contrast
cargo check --offline            # no warning expected
# Two tests are ignored by default, including the screenshot harness (below).

# Full AppImage:
./packaging/build.sh             # → dist/Bastion-<version>-x86_64.AppImage
```

The README screenshots are produced by an ignored test that rasterises the interface off-screen (no graphical server required):

```bash
cargo test --offline --bin bastion captures -- --ignored --nocapture
# → /tmp/bastion-snapshots/*.png
```

### Architecture

```
crates/
├── bastion-core/         # No graphical dependency — testable in isolation
│   ├── exec.rs           # CommandSpec + allow-list + shell escaping
│   ├── ufw.rs            # ufw commands + parsers (status verbose/numbered…)
│   ├── fail2ban.rs       # fail2ban-client commands + tolerant parsers
│   ├── clamav.rs         # clamd/freshclam commands + parsers
│   ├── maintenance.rs    # Maintenance: diagnosis, routines, kernel policy
│   ├── local.rs          # Direct root transport
│   ├── helper.rs         # Root helper (UNIX socket server + client)
│   ├── ssh.rs            # russh transport (TOFU, sudo, password/key auth)
│   ├── op.rs             # High-level operations (Op → OpResult)
│   └── model.rs          # Rules, jails, states…
└── bastion/              # egui interface
    ├── app.rs            # State, worker events, pending operations, shortcuts
    ├── worker.rs         # Async thread ↔ UI (journals every command)
    ├── theme.rs          # Light/dark palettes (3 layers), text/space/shape scales
    ├── components.rs     # Design system: cards, buttons, tiles, fields, switch, tables
    ├── modal.rs          # Confirmations, rule creation, host key…
    ├── toast.rs          # Notifications anchored above the status bar
    ├── glibc_compat.rs   # GLIBC shim: the AppImage only requires 2.39
    ├── i18n/             # FR / EN / ES / DE / PT / IT / UK / RU translations, detection
    ├── snapshots.rs      # Screenshot harness (rasteriser + PNG, 26 cases)
    └── ui/               # 7 screens (connection, firewall, fail2ban, antivirus, maintenance, journal, settings)
```

### Known limitations (v1)

- No drag-and-drop reordering of rules (insertion at an available position);
- No form-based editing of `jail.local` (management through the official commands only);
- System logging over SSH assumes `systemd` on the target;
- The AppImage requires glibc ≥ 2.39; on an older distribution (Debian 12, glibc 2.36), rebuild with `packaging/build.sh` on the target.

### License

GPL-3.0 — see [LICENSE](LICENSE). [IBM Plex](https://github.com/IBM/plex) fonts (OFL) and [Material Icons](https://github.com/google/material-design-icons) (Apache 2.0) are embedded with their respective licenses.

[Lire cette page en français ↑](#fr)
