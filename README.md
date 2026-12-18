# Bastion

**Interface graphique simple, sobre et élégante pour gérer intégralement UFW, Fail2Ban et ClamAV — et pour entretenir un Linux Debian (cache APT, journaux, temporaires, corbeille, noyaux, Snap/Flatpak/Docker) — en local ou sur un ordinateur distant via SSH.**

Écrite en Rust pur (interface [egui](https://github.com/emilk/egui), client SSH [russh](https://github.com/Eugeny/russh) embarqué), distribuée en **AppImage** autonome. Interface disponible en **huit langues : français, anglais, espagnol, allemand, portugais, italien, ukrainien et russe** (détection automatique, modifiable dans les réglages).

Français · **[English](README.en.md)**

---

## Captures d'écran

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

## Interface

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

## Fonctionnalités

### Pare-feu UFW
- État du pare-feu en un coup d'œil (actif/inactif, service, version), activation/désactivation avec confirmation et interrupteur unique ;
- Politiques par défaut (entrée / sortie / routage : autoriser, refuser, rejeter) et niveau de journalisation réunis dans une seule carte, appliqués immédiatement ;
- Règles : liste numérotée, recherche instantanée, ajout (port, plage, liste, service, profil d'application, adresse source/destination CIDR, position d'insertion, commentaire) avec **aperçu de la commande exacte**, suppression avec confirmation ;
- Rapport UFW, rechargement, réinitialisation (double confirmation par saisie).

### Fail2Ban
- État du service (démarrer / arrêter / redémarrer / recharger) et trois indicateurs : prisons, IP bannies, échecs ;
- Prisons : liste filtrable à colonnes alignées, détail (échecs, bannies, fichiers surveillés, bantime / findtime / maxretry) ;
- Bannir / débannir une IP (avec annulation par notification), liste globale (« toutes les IP bannies ») ;
- **Politique recommandée pour un ordinateur à usage quotidien** : carte dédiée qui explique les réglages, affiche les **valeurs réellement en vigueur** (lues sur la prison sshd, donc jamais une promesse) et permet de les (ré)appliquer. Quatre essais ratés en 10 minutes suffisent à bannir, le bannissement dure 1 heure et **double à chaque récidive jusqu'à une semaine**, la prison `sshd` est activée et la machine elle-même n'est jamais bannie ;
- Journaux du service (`journalctl -u fail2ban`) et blocages UFW (`journalctl -k --grep UFW`).

### Antivirus ClamAV
- État des services `clamav-daemon` et `clamav-freshclam` (démarrer / redémarrer / arrêter) ;
- Bases de signatures : moteur, nombre de signatures, date, mise à jour à la demande ;
- Analyse à la demande d'un chemin (via le démon quand il est actif, sinon autonome) — lecture seule, aucun fichier n'est modifié ni supprimé ; pendant l'analyse, roue rouge et compteur de temps, puis résultats listés en clair ;
- Journaux `clamd` et `freshclam`.

### Entretien
- **Diagnostic** en lecture seule : espace libre, cache APT, journaux systemd, fichiers temporaires, corbeille et caches utilisateur, nombre de noyaux supprimables, révisions Snap, présence de Flatpak/Docker ; jauge d'occupation du disque ;
- **Comparaison avant/après** : chaque mesure est reprise après la passe, l'écart est affiché en clair (vert lorsque la nouvelle est bonne) avec l'**espace récupéré** ;
- **Sélection recommandée** (tâches sûres, dans l'ordre : cache APT, orphelins, journaux 30 j, temporaires, puis corbeille et caches) et **toutes les routines cochables une à une** : cache APT, paquets orphelins, anciens noyaux, journaux (rétention 7/14/30 j), temporaires, révisions Snap désactivées, Flatpak inutilisés, données Docker non utilisées ;
- **Éléments à nettoyer, directement sur l'écran** : une case à cocher par routine, sa mesure réelle (octets, paquets, noyaux, révisions) et son explication en infobulle ; « tout cocher » et « sélection recommandée » en un clic ; le lancement réordonne la sélection dans l'ordre de sécurité, jamais dans l'ordre des clics ; à 0 sélection, le bouton se désactive ;
- **Pendant l'exécution** : roue, compteur de temps, étape courante mise en évidence, gain de chaque étape terminée ; **après** : coche, gain mesuré et notification de bilan ;
- **Garde-fous visibles** : chaque action demande confirmation et rappelle ce qui sera supprimé et ce qui ne le sera pas. Les noyaux conservent toujours le noyau en cours et le plus récent ; les volumes Docker ne sont jamais supprimés ; corbeille et caches ne sont proposés qu'en session locale. Détail complet : **[docs/ENTRETIEN.md](docs/ENTRETIEN.md)**.

### Installation des services
- Si **UFW**, **Fail2Ban** ou **ClamAV** manque sur la cible, l'écran concerné se réduit à un bandeau qui propose de l'installer — en local comme en SSH, sans terminal ;
- La confirmation annonce les **paquets exacts** et les **réglages appliqués** ; l'opération exige les droits root et se déroule sous les yeux (roue + compteur), chaque commande étant journalisée ;
- **UFW : rien de plus que le strict nécessaire.** Politique entrante « refusé », sortante « autorisée », **seul le port SSH de la connexion** est ouvert (`comment 'SSH (Bastion)'`), puis le pare-feu est activé — dans cet ordre, et jamais activé si la règle SSH a échoué. Aucun autre port (HTTP, SMB, mDNS…) n'est ouvert ;
- Fail2Ban est activé au démarrage et démarré ; ClamAV installe `clamav`, `clamav-daemon` et `clamav-freshclam`, activés puis démarrés (un démarrage lent n'invalide pas l'installation) ;
- Après coup, la sonde et les données de l'écran sont rechargées automatiquement.

### Accès
- **Local** : une seule authentification root par session (polkit/`pkexec`), via un assistant minimal à liste blanche stricte ;
- **SSH** : mot de passe ou clé privée (avec phrase secrète), profils enregistrés, préfixe `sudo` optionnel, validation de la clé du serveur à la première connexion (TOFU) et alerte si elle change.

### Confort
- **Interface responsive mobile-first** : sous 720 px de large (fenêtre réduite, petit écran), la navigation passe en bas d'écran, les tuiles s'empilent en une colonne et les tableaux masquent leurs colonnes secondaires ; plus large, les cartes forment une grille multi-colonnes et la navigation devient une barre latérale (224 px) ;
- Fenêtre par défaut 1040 × 820 (barre latérale + deux colonnes), redimensionnable de 360 × 480 à l'écran entier ;
- Journal intégré : chaque commande exécutée — et chaque nettoyage local — est horodaté et visible (filtres comptés, copie d'une ligne ou de la vue, effacement confirmé) ;
- Actualisation automatique (3–60 s), notifications de succès désactivables, annulation des bannissements/débannissements ;
- Notifications d'erreur non répétitives : un message fermé (`croix` ou `Échap`) ne revient pas à chaque cycle d'actualisation — il reste visible dans la barre d'état ;
- Thème système/clair/sombre, taille de texte réglable (A− / A / A+), raccourcis clavier (`Ctrl+1…7`, `Ctrl+R`, `Ctrl+N`, `Échap`) ;
- Langue : français, anglais, espagnol, allemand, portugais, italien, ukrainien, russe — détectée au premier lancement, persistée.

## Sécurité (en bref)

| Mécanisme | Détail |
|---|---|
| Escalade root unique | Le premier accès aux outils lance `pkexec bastion --serve …` : **une** demande de mot de passe par session. L'assistant root n'exécute qu'une liste close de programmes et de formes d'arguments (`ufw`, `fail2ban-client`, `systemctl`, `journalctl`, `clamscan`, `clamdscan`, et pour l'entretien `apt-get`, `systemd-tmpfiles`, `dpkg-query`, `du`, `df`, `uname`, `snap`, `flatpak`, `docker`), validée par une liste blanche structurelle des deux côtés (interface + assistant). |
| Installation sous contrôle | Le bouton « Installer » ne transporte qu'un service (`ufw`, `fail2ban`, `clamav`) et le port SSH à préserver. Côté cœur, la séquence est figée : `apt-get update` puis `apt-get install -y --no-install-recommends` avec **trois jeux de paquets exacts** (rien d'autre n'est installable), les politiques UFW, la règle SSH et `ufw --force enable`. Une étape obligatoire en échec arrête tout : le pare-feu n'est **jamais** activé sans la règle SSH. |
| Politique Fail2Ban écrite sans surface d'injection | L'assistant root accepte un programme **symbolique** (`bastion-jail-policy`) qui ne prend **aucun argument** : il dépose `/etc/fail2ban/jail.d/50-bastion.conf`, dont le contenu et le chemin sont des constantes du cœur. Écriture atomique (temporaire + `rename`, liens symboliques remplacés sans être suivis), refus si Fail2Ban n'est pas installé, et **réservée à la machine locale** : la configuration système ne traverse jamais le réseau. |
| Entretien sans racine pour l'utilisateur | Corbeille et caches appartiennent à l'utilisateur : nettoyés par l'interface (jamais par l'assistant root), chemins vérifiés dans `$HOME`, liens symboliques non suivis, cibles liées refusées. Le détail des commandes et garde-fous est dans **[docs/ENTRETIEN.md](docs/ENTRETIEN.md)**. |
| Pas de shell | En local, exécution par argv direct. En SSH, chaque argument est échappé POSIX (`quote_shell`, testé unitairement). Aucune injection possible. |
| Socket UNIX privée | `/run/user/<uid>/bastion.sock`, permissions 0600, vérification `SO_PEERCRED`, arrêt automatique après inactivité. |
| Mots de passe | Jamais écrits sur le disque, effacés de la mémoire après connexion. |
| Clés de serveur | Empreinte SHA256 affichée à la 1re connexion, mémorisée, alerte forte si elle change. |

L'ergonomie complète (personas, parcours, système de design, décisions refusées) est étudiée dans **[docs/ERGONOMIE.md](docs/ERGONOMIE.md)**.

## Utilisation

```bash
# Rendre exécutable puis lancer :
chmod +x Bastion-0.4.0-x86_64.AppImage
./Bastion-0.4.0-x86_64.AppImage
```

- **Cet ordinateur** → *Se connecter* → saisissez votre mot de passe une fois (agent polkit de votre bureau) ;
- **SSH** → hôte, port, utilisateur, mot de passe ou clé, *Se connecter* (l'option « via sudo » convient aux connexions non-root).

La langue se choisit dans **Paramètres → Apparence → Langue** (FR / EN / ES / DE / PT / IT / UK / RU) ; la détection initiale suit `LANG`/`LC_MESSAGES`. Le thème suit le système par défaut, ou se fixe en clair/sombre.

> **GLIBC** — l'AppImage **n'exige que glibc ≥ 2.39** (vérifié à chaque empaquetage) : il fonctionne sur Debian 13 (glibc 2.41), Ubuntu 24.04 (2.39) et au-delà. L'AppImage est compilé sur Debian forky/sid (glibc 2.43) : les quelques symboles re-versionnés par cette version (`acosf`, `asinf`, `atan2f`, `acoshf`, `coshf`, `sinhf`, `cosh`, `sinh`) sont fournis localement par `crates/bastion/src/glibc_compat.rs`, sinon le binaire réclamerait `GLIBC_2.43` et échouerait sur Debian 13 avec `version 'GLIBC_2.43' not found`. `packaging/build.sh` refuse désormais un binaire qui dépasserait la cible `TARGET_GLIBC` (2.41 par défaut, surchargeable : `TARGET_GLIBC=2.39 ./packaging/build.sh`) ; compiler sur la distribution cible la plus ancienne reste la meilleure garantie.

## Compilation depuis les sources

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

## Architecture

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

## Limites connues (v1)

- Pas de réordonnancement glisser-déposer des règles (insertion par position disponible) ;
- Pas d'édition de `jail.local` par formulaire (gestion par les commandes officielles uniquement) ;
- La journalisation système en SSH suppose `systemd` sur la cible ;
- L'AppImage exige glibc ≥ 2.39 ; sur une distribution plus ancienne (Debian 12, glibc 2.36), recompilez avec `packaging/build.sh` sur la cible.

## Licence

GPL-3.0 — voir [LICENSE](LICENSE). Polices [IBM Plex](https://github.com/IBM/plex) (OFL) et [Material Icons](https://github.com/google/material-design-icons) (Apache 2.0) embarquées avec leurs licences respectives.
