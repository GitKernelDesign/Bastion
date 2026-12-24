# UI — maquette FigCraft de Bastion

Reconstruction de l'interface graphique de **Bastion 0.4.2** dans **FigCraft 0.21**
(un outil de design vectoriel en Rust, local). Le dossier contient le document
source modifiable et ses exports, pour faire évoluer l'interface sans toucher au
code Rust.

## Contenu

| Fichier | Rôle |
|---|---|
| `bastion-ui.figcraft` | le document FigCraft (8 pages) : Design system + 7 écrans |
| `renders/*.png` | aperçu de chaque page, rendu par FigCraft (échelle 2) |
| `svg/*.svg` | export vectoriel de chaque écran (un fichier par page) |
| `build-script.json` | les 37 commandes FigCraft qui construisent le document |
| `generate.py` | le générateur (Python) qui produit le document et les exports |

## Ouvrir

Dans FigCraft : **Fichier → Ouvrir** `bastion-ui.figcraft`, ou en ligne de commande :

```bash
figcraft UI/bastion-ui.figcraft
```

## Structure du document

- **Collection de variables de couleur « Bastion »**, avec deux modes **Light** et
  **Dark** : `surface/*`, `border/*`, `text/*`, `accent/*` et `status/*` (avec leurs
  variantes `*Soft`). Les valeurs reprennent la palette de `crates/bastion/src/theme.rs`.
- **Chaque couche est liée à une variable** (`fill: {$var: …}`) : modifier
  `accent/primary` dans le mode Light recolorer le bouton, le badge actif et les
  pastilles sur toutes les pages.
- **Une page par écran** : Design system, Connexion, Pare-feu, Fail2ban, Antivirus,
  Entretien, Journal, Paramètres.
- **Auto layout** (vertical/horizontal, `gap`, `padding`) : les cartes se
  redimensionnent quand on change un texte ou une valeur.
- **Typographie** : IBM Plex Sans (titres, corps), IBM Plex Mono (commandes).

## Faire évoluer l'interface

1. Ouvrir `bastion-ui.figcraft` dans FigCraft.
2. Modifier une **variable de couleur** (panneau Variables) pour recolorer
   l'ensemble de l'UI, ou un mode (Light/Dark) pour décliner le thème sombre.
3. Modifier une couche (texte, carte, bouton, champ). Les cartes sont des frames
   en auto layout ; on peut les transformer en **composants** (clic droit →
   *Create component*) puis en instances pour les réutiliser.
4. Ajouter un écran : dupliquer une page existante et renommer la page et sa frame.

## Régénérer

```bash
python3 UI/generate.py
```

Le script écrit `bastion-ui.figcraft`, les PNG de `renders/` et les SVG de `svg/`.
Il utilise `FIGCRAFT_CLI` si la variable est définie, sinon `figcraft-cli` dans le
`PATH`, sinon il extrait le CLI de l'AppImage `~/Applications/FigCraft`.

## Limites assumées

- Les **icônes** sont des glyphes typographiques (DejaVu Sans) servant de
  placeholders : à remplacer par l'ensemble d'icônes de l'application.
- Les **contenus** (règles, prisons, journaux, compteurs) sont représentatifs, pas
  des données réelles.
- Seule la **mise en page compacte** est représentée (comme les captures de
  `screenshots/`) ; la version large à navigation latérale n'est pas dessinée.
- Les polices utilisées sont celles installées sur le poste (IBM Plex) : pour des
  rendus identiques partout, lancer avec `--no-system-fonts`.
