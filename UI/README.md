# UI — maquette FigCraft de Bastion 0.4.2

Reconstruction fidèle de l'interface graphique de **Bastion 0.4.2** dans **FigCraft 0.21**
(un outil de design vectoriel en Rust, local). Le dossier contient le document source
modifiable et ses exports, pour faire évoluer l'interface sans toucher au code Rust.

La maquette reprend la **typographie, la palette, les composants et la coquille
responsive** de l'application, aux tailles de fenêtre de référence.

## Contenu

| Fichier | Rôle |
|---|---|
| `bastion_ui.py` | bibliothèque de maquette : palette, typographie, composants, coquille |
| `generate.py` | générateur (écrans, grilles responsive, alignement des cartes, exports) |
| `bastion-ui.figcraft` | le document FigCraft (**15 pages**) |
| `renders/*.png` | aperçu de chaque page, rendu par FigCraft (échelle 2) |
| `svg/*.svg` | export vectoriel de chaque page |
| `build-script.json` | les 51 commandes FigCraft qui construisent le document initial |

## Pages du document

- **Design system** (1040 × 1400) : échelle typographique, palette Light/Dark,
  composants et points de rupture.
- Pour chacun des **7 écrans** (Connexion, Pare-feu, Fail2Ban, Antivirus, Entretien,
  Journal, Paramètres), **deux pages** :
  - `<Écran> large` : **1040 × 820** (fenêtre par défaut), barre latérale 224 px,
    titre 21 px + sous-titre 12 px, barre d'état 26 px ;
  - `<Écran> compact` : **620 × 900** (taille des captures de `screenshots/`),
    navigation basse 62 px + barre d'état 26 px, titre 19 px, sans sous-titre.

## Fidélité à l'application

- **Typographie** (`theme.rs`) : DISPLAY 21 px (19 px en compact), TITLE 14,5 px,
  BODY 14 px, LABEL 13 px, SMALL 12 px, MICRO 11 px, MONO 12,5 px ; espacements
  4 / 8 / 12 / 16 px.
- **Polices** : IBM Plex Sans (Regular, Medium, SemiBold, Bold), IBM Plex Mono
  (Regular, Medium) et Material Icons, les polices embarquées par l'application.
  Les graisses passent par les familles nommées (`IBM Plex Sans SemiBold`, …) avec
  `fontWeight` 400, ce que FigCraft résout sans synthèse ; les icônes sont des nœuds
  de texte `Material Icons` avec les codepoints de `icons.rs`.
- **Palette** : collection de variables « Bastion » avec modes **Light** et **Dark**,
  valeurs de `theme.rs`, variantes `*Soft` (fondus 12 % clair / 20 % sombre).
- **Composants** : bouton 34 px de haut (13 Medium, padding 14, rayon 9), carte
  marge 16 / bordure 1 / rayon 13, champ rayon 8 marges 10/8, badge 11 Medium rayon 6,
  segmenté 26 px rayon 10, interrupteur 46 × 26 (vert quand il est actif), tuiles de
  chiffres, tableaux, pastilles, cases à cocher.
- **Grilles responsive** : les seuils de `components.rs` / `ui/mod.rs` sont
  recalculés à chaque génération à partir de la largeur disponible (tuiles min 340 /
  150 / 360 px, colonnes prisons/détail 760 px, filtres du journal 620 px, colonne
  Détail 660 px, tableau des règles étroit 640 px, familles Entretien 820 px, etc.).
- **Cartes alignées** : après la construction, le générateur lit les hauteurs
  calculées par FigCraft (`node.get`) et passe en hauteur fixe les cartes plus
  courtes que la plus haute de leur rangée de grille, comme dans l'application 0.4.2.

## Ouvrir

Dans FigCraft : **Fichier → Ouvrir** `bastion-ui.figcraft`, ou en ligne de commande :

```bash
figcraft UI/bastion-ui.figcraft
```

## Faire évoluer l'interface

1. Ouvrir `bastion-ui.figcraft` dans FigCraft.
2. Modifier une **variable de couleur** (panneau Variables) pour recolorer
   l'ensemble de l'UI, ou un mode (Light/Dark) pour décliner le thème sombre.
3. Modifier une couche (texte, carte, bouton, champ). Les cartes sont des frames
   en auto layout ; on peut les transformer en **composants** (clic droit →
   *Create component*) puis en instances pour les réutiliser.
4. Les cartes de grilles ont une **hauteur fixe** après alignement : si vous changez
   leur contenu, relancez `generate.py` pour recalculer les hauteurs.
5. Ajouter un écran : dupliquer une page existante et renommer la page et sa frame.

## Régénérer

```bash
python3 UI/generate.py
```

Le script écrit `bastion-ui.figcraft`, les PNG de `renders/` et les SVG de `svg/`.
Il utilise `FIGCRAFT_CLI` si la variable est définie, sinon `figcraft-cli` dans le
`PATH`, sinon il extrait le CLI de l'AppImage `~/Applications/FigCraft`.

Pour une autre taille de fenêtre :

```bash
python3 UI/generate.py --wide 1400x1000 --compact 390x844
```

## Limites assumées

- Les **données** (règles UFW, prisons Fail2Ban, entrées du journal, mesures
d'Entretien, bases ClamAV) sont **représentatives**, pas des données réelles ; les
  écrans montrés sont ceux d'une session locale connectée avec les outils présents.
- Les pages reproduisent le **cadrage** des fenêtres : le contenu au-delà de la
  hauteur visible est coupé, comme dans l'application (qui fait défiler).
- Les **polices** doivent être installées sur le poste pour des rendus identiques
  (elles le sont dans `~/.local/share/fonts` ici) ; sinon FigCraft utilise ses polices
  de repli.
