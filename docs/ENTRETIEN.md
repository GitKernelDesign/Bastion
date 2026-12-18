# Entretien — nettoyage de routine d'un Linux Debian

> Écran **Entretien** de Bastion : mesurer, nettoyer, mesurer.
> Ce document est la référence technique et de sécurité de la fonctionnalité :
> commandes exactes, garde-fous, limites connues.

---

## 1. Principe

Trois règles gouvernent l'écran :

1. **L'interface ne construit aucune commande.** Chaque routine est une variante
   fermée (`MaintTask`) ; les arguments sont écrits dans le cœur
   (`crates/bastion-core/src/maintenance.rs`) et revalidés par la liste blanche
   (`exec::validate`) juste avant l'exécution — côté interface **et** côté
   assistant root.
2. **Aucune exécution sans mesure.** Le diagnostic ne lit que des tailles et des
   listes. Le résultat affiché est une comparaison de deux mesures, jamais une
   promesse : le cœur mesure avant et après chaque tâche quand la grandeur est
   identifiable, et l'écran compare deux diagnostics complets.
3. **Rien d'implicite.** Toute routine passe par une confirmation qui rappelle
   ce qui sera supprimé et ce qui ne le sera pas. Chaque action (même locale,
   sans commande) apparaît dans le **Journal**.

---

## 2. Routines disponibles

| Routine | Commande(s) exactes | Ce qui est supprimé | Délai max |
|---|---|---|---|
| Cache des paquets | `apt-get autoclean` puis `apt-get clean` | `.deb` téléchargés dans `/var/cache/apt/archives` | 15 min |
| Paquets orphelins | `apt-get autoremove --purge -y` | dépendances devenues inutiles + configurations résiduelles | 15 min |
| Anciens noyaux | `uname -r`, `dpkg-query -W …`, puis `apt-get purge -y <paquets>` | noyaux installés **hors noyau courant et hors le plus récent** | 15 min |
| Journaux systemd | `journalctl --vacuum-time=<7d\|14d\|30d>` | entrées du journal au-delà de la rétention choisie | 5 min |
| Fichiers temporaires | `systemd-tmpfiles --clean` | fichiers expirés de `/tmp` et `/var/tmp` **selon `/etc/tmpfiles.d`** | 10 min |
| Révisions Snap | `snap list --all`, `snap remove <nom> --revision <N>` | révisions marquées `disabled` (8 au plus par passe) | 5 min |
| Flatpak | `flatpak uninstall --unused -y` | environnements et applications Flatpak inutilisés | 10 min |
| Docker | `docker system prune -f` | conteneurs arrêtés, réseaux non utilisés, images orphelines, cache de build | 10 min |
| Corbeille *(session locale)* | code Rust, aucune commande | contenu de `$XDG_DATA_HOME/Trash/{files,info,expunged}` | — |
| Caches utilisateur *(session locale)* | code Rust, aucune commande | contenu de `$XDG_CACHE_HOME/{thumbnails,fontconfig,mesa_shader_cache,gstreamer-1.0,pip}` | — |

### Ce qui n'est **jamais** fait

- aucun `rm`, `find -delete`, `sh -c` : ces programmes ne figurent pas dans la
  liste blanche ;
- `docker system prune` **sans** `--volumes` : les volumes nommés sont
  conservés ;
- `apt-get` limité à six formes (`autoclean`, `clean`, `autoremove -y`,
  `autoremove --purge -y`, `-s autoremove [--purge]`, `purge -y <noyaux>`) :
  pas d'`install`, `upgrade`, `dist-upgrade`, `-o`, `--allow-*` ;
- aucune suppression de fichiers personnels hors corbeille et caches listés ;
- aucun navigateur, aucun profil, aucun `~/.cache/bastion` (binaire de secours
  de l'assistant root) ;
- aucun fichier de configuration système (les configurations résiduelles de
  paquets relèvent d'APT, qui les liste dans la confirmation).

---

## 3. Diagnostic (lecture seule)

| Mesure | Commande |
|---|---|
| Cache APT | `du -sk /var/cache/apt/archives` |
| Journaux (fichiers) | `du -sk /var/log` |
| Temporaires | `du -sk /tmp`, `du -sk /var/tmp` |
| Journal systemd | `journalctl --disk-usage` |
| Espace disque | `df -B1 /` |
| Noyau courant | `uname -r` |
| Noyaux installés | `dpkg-query -W -f='${Package} ${Version} ${Status}\n' 'linux-image-*'` (idem `linux-headers-*`) |
| Paquets supprimables | `apt-get -s autoremove` (simulation, aucune écriture) |
| Snap / Flatpak / Docker | `snap version`, `snap list --all`, `flatpak --version`, `docker --version`, `docker system df` |

Chemins de `du` : liste **close** (`DU_PATHS`), aucun chemin fourni par
l'interface. Toutes les mesures sont optionnelles : un outil absent ou des
droits insuffisants laissent la valeur à « indisponible » plutôt que zéro.

---

## 4. Sécurité : décisions et garde-fous

### 4.1 Surface d'exécution

| Programme ajouté | Formes autorisées |
|---|---|
| `apt-get` | `autoclean` · `clean` · `autoremove [-–purge] -y` · `-s autoremove [--purge]` · `purge -y <1…8 paquets noyau>` |
| `systemd-tmpfiles` | `--clean` · `--version` |
| `dpkg-query` | `-W` + format figé (constante `DPKG_FORMAT`) + motif `linux-image-*` ou `linux-headers-*` |
| `du` | `-sk <chemin de DU_PATHS>` |
| `df` | `-B1 /` |
| `uname` | `-r` |
| `snap` | `list --all` · `remove <nom> --revision <N>` · `version` |
| `flatpak` | `uninstall --unused -y` · `--version` |
| `docker` | `system df` · `system prune -f` · `--version` |
| `journalctl` | `--disk-usage` · `--vacuum-time=<7d\|14d\|30d\|90d>` (+ formes existantes) |

Tout le reste est refusé par `exec::validate` (testé : injection `;`, motif `*`,
option `-o`, nom de paquet arbitraire, révision non numérique, argument
supplémentaire…).

### 4.2 Purge des noyaux — politique

La liste est **recalculée à l'exécution**, jamais reçue de l'interface :

1. `uname -r` doit répondre : sans noyau courant identifié, **rien** n'est
   supprimé ;
2. seuls les paquets réellement installés (`install ok installed`) sont
   retenus ; les métapaquets (`linux-image-amd64`), les variantes `-unsigned`
   et les paquets en `config-files` sont écartés ;
3. le noyau courant est toujours conservé ;
4. le **plus récent** des autres noyaux est conservé (filet de sécurité) ;
5. au plus **3 noyaux** (6 paquets image+headers) par passe ;
6. la liste d'arguments est de nouveau validée par `validate_apt_get` : chaque
   paquet doit commencer par `linux-image-`/`linux-headers-` suivi d'une
   version commençant par un chiffre, 64 caractères au plus, sans `*`, `/`, `;`.

### 4.3 Corbeille et caches — pourquoi sans root

Ces fichiers appartiennent à l'utilisateur. Les traiter via l'assistant root
laisserait des fichiers appartenant à root dans une corbeille utilisateur (et
permettrait à un binaire privilégié de supprimer des fichiers personnels). Ils
sont donc traités **par le processus d'interface**, uniquement quand la cible
est cette machine (`Local`), avec ces garde-fous :

- chemins construits depuis `$XDG_DATA_HOME` / `$XDG_CACHE_HOME` (ou `$HOME`),
  jamais depuis l'interface ;
- une cible doit se résoudre **dans** `$HOME` (un `~/.cache` transformé en lien
  vers `/` est refusé et signalé) ;
- une cible qui est elle-même un lien symbolique est ignorée ;
- les entrées sont supprimées selon `symlink_metadata` : un lien n'est jamais
  suivi, seul le lien est retiré (testé avec un lien vers un dossier externe) ;
- les dossiers `Trash/{files,info,expunged}` sont conservés (vidés), pas
  supprimés ;
- le travail se fait hors du fil d'interface (`spawn_blocking`) et l'action est
  journalisée.

### 4.4 Défense en profondeur

- validation dans le cœur (`run_task` → `exec_checked` → `ensure_whitelisted`) ;
- revalidation dans l'assistant root (`helper::handle_request`) ;
- en SSH, chaque argument reste échappé par `quote_shell` ;
- délais d'attente par outil (5 à 15 min) pour qu'une cible lente ne bloque pas
  la session ;
- l'interface n'exécute qu'une routine à la fois ; la sélection cochée par
  l'utilisateur devient une file d'attente, jamais un enchaînement parallèle,
  et l'ordre de cette file est celui de l'écran (sécurité d'abord), pas celui
  des clics.

---

## 5. Limites connues (assumées et affichées)

- **Docker** : en local, la commande est exécutée par l'assistant root : c'est
  le démon Docker **root** qui est nettoyé. Un démon *rootless* de la session
  utilisateur n'est pas concerné.
- **Snap** : certaines bases (`core18`, `core20`…) ne peuvent pas être retirées
  tant qu'une application les utilise ; l'échec est listé, les autres révisions
  sont retirées (succès partiel).
- **APT** : verrou en cours (`Could not get lock`) ou dépôt cassé ⇒ la tâche
  échoue avec le message système tel quel. `autoremove --purge` peut proposer
  des paquets marqués automatiques dont vous avez besoin : utilisez
  `apt-mark manual <paquet>` au préalable ; la confirmation affiche le nombre de
  paquets concernés.
- **systemd-tmpfiles** : les âges sont ceux de `/etc/tmpfiles.d` (10 jours pour
  `/tmp` sur Debian). Si l'administrateur a allongé ces durées, peu de fichiers
  partent : c'est le comportement voulu.
- **Journaux** : la purge ne concerne que le journal systemd ; `/var/log`
  (fichiers texte, rotations `logrotate`) est mesuré mais jamais supprimé.
- **Corbeille** : seule la corbeille XDG de l'utilisateur courant est vidée ;
  les corbeilles d'autres utilisateurs et les corbeilles de disques externes
  (`.Trash-1000`) ne sont pas traitées.
- **Parsing** : `apt-get -s autoremove` est analysé via les jetons `Remv` ou la
  ligne de synthèse (anglais/français). Si un autre environnement linguistique
  empêche l'analyse, le nombre de paquets s'affiche « indisponible » — jamais un
  chiffre faux. `du` peut sortir en code 1 sur un sous-dossier illisible tout en
  donnant un total : le total est conservé.
- **Aucune planification** : l'entretien est manuel. Aucun minuteur, aucune
  action en arrière-plan.

---

## 6. Audit et tests

| Vérification | Où |
|---|---|
| Liste blanche des dix programmes d'entretien (formes valides et refus) | `crates/bastion-core/src/exec.rs` (`whitelist_apt_get`, `whitelist_entretien_lecture`, `whitelist_conteneurs`, `noms_de_programmes_clos`) |
| Analyse des sorties (`du`, `df`, `journalctl`, `snap`, noyaux, simulation APT) | `crates/bastion-core/src/maintenance.rs` (`tests`) |
| Politique noyaux : courant conservé, plus récent conservé, plafond, refus sans `uname -r` | `maintenance.rs` (`plan_noyaux_*`) |
| Diagnostic de bout en bout sur un transport factice | `crates/bastion-core/src/op.rs` (`op_maint_diag_*`, `op_maint_noyaux_*`) |
| Corbeille/caches : mesure, suppression, liens symboliques, cible liée, fichiers préservés | `crates/bastion/src/maintenance_local.rs` (`tests`) |
| Sélections : enchaînement, un seul vol, mesure « avant » capturée, arrêt propre, ordre indépendant des clics | `crates/bastion/src/app.rs` (`sequence_enchaine_les_etapes`, `selection_reordonnee_et_filtree`, …) |
| Traductions : aucune chaîne vide, gabarits cohérents (8 langues) | `crates/bastion/src/i18n/maint.rs` (`tests`) |
| Interface : rendu complet à 360 / 620 / 1180 px, aucun débordement horizontal, état vide | `crates/bastion/src/ui/maintenance.rs` (`tests`) |
| Case à cocher : un clic coche, un second décoche (état réel de la sélection) | `ui/maintenance.rs` (`clic_sur_une_ligne_bascule_la_selection`) |
| Sémantique du tableau avant/après (vert = bonne nouvelle) | `ui/maintenance.rs` (`ecart_avant_apres`) |

```bash
cargo test --workspace
# → 69 tests du cœur + 61 tests de l'application
cargo clippy --workspace --all-targets
```

Le harnais de captures (`cargo test --bin bastion captures -- --ignored --nocapture`)
produit `entretien*.png` : écran compact, large (deux colonnes), sombre, passe
en cours, anglais, et fenêtre de 360 px.

---

## 7. Repères d'usage

- **Cumul** : une passe complète sur un poste de travail libère typiquement
  1 à 5 Go (cache APT + journaux + corbeille + caches).
- **Fréquence raisonnable** : une fois par mois, ou avant une sauvegarde /
  une mise à jour majeure.
- **À ne pas faire** : nettoyer juste avant de chercher un incident dans les
  journaux (choisissez une rétention de 30 jours, pas 7). Déroulez plutôt la
  liste *Éléments à nettoyer* et décochez « Journaux systemd ».
