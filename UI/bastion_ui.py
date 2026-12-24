#!/usr/bin/env python3
"""Bibliothèque de maquette FigCraft pour Bastion 0.4.2.

Chaque constante reprend `crates/bastion/src/theme.rs`, `components.rs`,
`ui/mod.rs` et `icons.rs` : tailles de texte, espacements, rayons, palette et
codepoints Material Icons. Les familles de polices sont celles embarquées par
l'application (IBM Plex Sans / Mono, Material Icons), installées sur le poste.

Les graisses passent par des familles nommées (« IBM Plex Sans SemiBold », …)
avec `fontWeight` 400 : c'est ce que FigCraft résout correctement, contrairement
à une synthèse de graisse sur la famille de base.
"""

from __future__ import annotations

# ── Polices et typographie (theme.rs) ────────────────────────────────────────
SANS = "IBM Plex Sans"
SANS_MED = "IBM Plex Sans Medium"
SANS_SEMI = "IBM Plex Sans SemiBold"
SANS_BOLD = "IBM Plex Sans Bold"
MONO = "IBM Plex Mono"
MONO_MED = "IBM Plex Mono Medium"
ICON_FONT = "Material Icons"

DISPLAY_WIDE = 21.0   # text::DISPLAY, fenêtre large
DISPLAY_COMPACT = 19.0  # titre en fenêtre compacte (< 720 px)
TITLE = 14.5          # text::TITLE
BODY = 14.0           # text::BODY
LABEL = 13.0          # text::LABEL
SMALL = 12.0          # text::SMALL
MICRO = 11.0          # text::MICRO
MONO_SIZE = 12.5      # text::MONO

XS, S, M, L = 4.0, 8.0, 12.0, 16.0  # space::*

R_INPUT = 8
R_BUTTON = 9
R_CARD = 13
R_MODAL = 16
BTN_H = 34.0

SIDEBAR_W = 224.0
STATUS_H = 26.0
BOTTOM_NAV_H = 62.0
COMPACT_MAX_WIDTH = 720.0

VERSION = "0.4.2"

# ── Icônes (icons.rs) ────────────────────────────────────────────────────────
ICONS = {
    "LOGIN": "\uea77", "SECURITY": "\ue32a", "BAN": "\ue166",
    "GPP_GOOD": "\uf013", "GPP_BAD": "\uf012", "HISTORY": "\ue889",
    "SETTINGS": "\ue8b8", "SHIELD": "\ue9e0", "BLOCK": "\ue14b",
    "WARNING": "\ue002", "ERROR": "\ue000", "CHECK": "\ue5ca",
    "CHECK_CIRCLE": "\ue86c", "VERIFIED_USER": "\ue8e8", "RULE": "\uf1c2",
    "REFRESH": "\ue5d5", "SYNC": "\ue627", "ADD": "\ue145",
    "DELETE": "\ue872", "RESTORE": "\ue8b3", "POWER": "\ue63c",
    "RESTART": "\uf053", "SEARCH": "\ue8b6", "COPY": "\ue14d",
    "CLOSE": "\ue5cd", "EXPAND_MORE": "\ue5cf", "EXPAND_LESS": "\ue5ce",
    "DOWNLOAD": "\uf090", "UPDATE": "\ue923", "CHEVRON_RIGHT": "\ue5cc",
    "TERMINAL": "\ueb8e", "TERMINAL_SSH": "\ueb8e", "COMPUTER": "\ue30a",
    "LOGOUT": "\ue9ba", "KEY": "\ue73c", "FOLDER": "\ue2c7",
    "FOLDER_OPEN": "\ue2c8", "INBOX": "\ue156", "VISIBILITY": "\ue8f4",
    "ARTICLE": "\uef42", "MONITOR_HEART": "\ueaa2", "TIMER": "\ue425",
    "CLEANING": "\uf0ff", "DELETE_SWEEP": "\ue16c",
    "DROP_DOWN": "\ue5c5",  # arrow_drop_down (barres déroulantes)
}

NAV = [
    ("Connexion", "LOGIN"),
    ("Pare-feu", "SECURITY"),
    ("Fail2Ban", "RULE"),
    ("Antivirus", "GPP_GOOD"),
    ("Entretien", "CLEANING"),
    ("Journal", "HISTORY"),
    ("Paramètres", "SETTINGS"),
]
# Compteurs des entrées de navigation (captures de référence).
NAV_BADGES = {"Pare-feu": "7", "Fail2Ban": "5"}


def icon_glyph(name: str) -> str:
    return ICONS.get(name, "•")


# ── Palette (theme.rs) et variables FigCraft ─────────────────────────────────
def blend(fg: str, bg: str, t: float) -> str:
    fg, bg = fg.lstrip("#"), bg.lstrip("#")
    out = []
    for i in (0, 2, 4):
        a, b = int(fg[i:i + 2], 16), int(bg[i:i + 2], 16)
        out.append(round(a * t + b * (1 - t)))
    return "#%02X%02X%02X" % tuple(out)


LIGHT = {
    "bg": "#F2EDE9", "chrome": "#FAF7F4", "card": "#FFFFFF",
    "cardHover": "#F6F0EC", "field": "#FAF7F4", "border": "#E6DBD3",
    "borderStrong": "#D3C4BA", "text": "#1F1A17", "textSecondary": "#6F625A",
    "accent": "#B4532F", "accentHover": "#9C4526", "onAccent": "#FFFFFF",
    "success": "#0F7B57", "warning": "#A15C07", "danger": "#B4233C",
    "rowAlt": "#FAF6F3",
}
DARK = {
    "bg": "#141110", "chrome": "#0E0B0A", "card": "#1E1917",
    "cardHover": "#282120", "field": "#171312", "border": "#352C28",
    "borderStrong": "#463A34", "text": "#F5EFEB", "textSecondary": "#A99A90",
    "accent": "#E38B66", "accentHover": "#F0A184", "onAccent": "#1B0F09",
    "success": "#57D9A3", "warning": "#F5C264", "danger": "#FF8095",
    "rowAlt": "#181413",
}

# nom de variable → (teinte « soft » ou None, clé de palette)
VARIABLES = [
    ("surface/bg", None, "bg"), ("surface/chrome", None, "chrome"),
    ("surface/card", None, "card"), ("surface/cardHover", None, "cardHover"),
    ("surface/field", None, "field"), ("surface/rowAlt", None, "rowAlt"),
    ("border/default", None, "border"), ("border/strong", None, "borderStrong"),
    ("text/primary", None, "text"), ("text/secondary", None, "textSecondary"),
    ("text/onAccent", None, "onAccent"), ("accent/primary", None, "accent"),
    ("accent/hover", None, "accentHover"), ("accent/soft", "accent", "accent"),
    ("status/success", None, "success"), ("status/successSoft", "success", "success"),
    ("status/warning", None, "warning"), ("status/warningSoft", "warning", "warning"),
    ("status/danger", None, "danger"), ("status/dangerSoft", "danger", "danger"),
]
VAR_NAMES = {name for name, _, _ in VARIABLES}


def variable_commands() -> list[dict]:
    cmds = [{
        "command": "variable.createCollection",
        "params": {"name": "Bastion", "modes": ["Light", "Dark"]},
    }]
    for name, soft_of, key in VARIABLES:
        if soft_of is None:
            light, dark = LIGHT[key], DARK[key]
        else:
            light = blend(LIGHT[soft_of], LIGHT["card"], 0.12)
            dark = blend(DARK[soft_of], DARK["card"], 0.20)
        cmds.append({
            "command": "variable.create",
            "params": {
                "collection": "Bastion", "name": name, "type": "color",
                "values": {"Light": light, "Dark": dark},
            },
        })
    return cmds


def col(name: str) -> dict:
    return {"$var": name}


def paint(value):
    """Variable de couleur, couleur hexadécimale ou « none »."""
    if value is None or value == "none":
        return "none"
    if isinstance(value, dict):
        return value
    if value.startswith("#"):
        return value
    return col(value)


# ── Primitives de couches ────────────────────────────────────────────────────
def node(type_: str, name=None, children=None, props=None, **geom) -> dict:
    p: dict = {"type": type_}
    if name:
        p["name"] = name
    p.update({k: v for k, v in geom.items() if v is not None})
    if props:
        p["props"] = props
    if children:
        p["children"] = children
    return p


def cmd_node(params: dict) -> dict:
    return {"command": "node.create", "params": params}


def font_for(weight: str):
    return {
        "regular": (SANS, 400), "medium": (SANS_MED, 400),
        "semibold": (SANS_SEMI, 400), "bold": (SANS_BOLD, 400),
        "mono": (MONO, 400), "mono_medium": (MONO_MED, 400),
        "icon": (ICON_FONT, 400),
    }[weight]


def T(value: str, size=BODY, weight="regular", color="text/primary",
      inline=False, name=None, family=None, align=None, **extra) -> dict:
    """Texte. `inline=True` : largeur au contenu ; sinon remplissage (retour à la ligne)."""
    fam, w = font_for(weight) if family is None else (family, 400)
    props = {
        "fontFamily": fam, "fontWeight": w, "fontSize": size,
        "fill": paint(color), "sizingH": "hug" if inline else "fill",
        "textAlign": align or "left",
    }
    props.update(extra)
    return node("text", name=name or f"Texte {value[:28]}", text=value, props=props)


def R(w, h, fill=None, radius=0, stroke=None, sw=1, name=None, **extra) -> dict:
    props = {"cornerRadius": radius}
    if fill is not None:
        props["fill"] = paint(fill)
    if stroke is not None:
        props.update(stroke=paint(stroke), strokeWeight=sw)
    props.update(extra)
    return node("rectangle", name=name, width=w, height=h, props=props)


def F(name, children, w=None, h=None, x=None, y=None, layout=None, gap=0,
      padding=0, main="min", cross="min", fill="none", stroke=None, sw=1,
      sides=None, radius=0, sizingH="fill", sizingV="hug", overflow=None,
      absolute=False, **extra) -> dict:
    props = {"sizingH": sizingH, "sizingV": sizingV, "fill": paint(fill)}
    if layout:
        props.update(layout=layout, gap=gap, padding=padding,
                     mainAlign=main, crossAlign=cross)
    if fill is not None:
        props["fill"] = paint(fill)
    if stroke is not None:
        props.update(stroke=paint(stroke), strokeWeight=sw)
    if sides is not None:
        props["strokeSides"] = sides
    if radius:
        props["cornerRadius"] = radius
    if overflow:
        props["overflow"] = overflow
    if absolute:
        props["absolute"] = True
    props.update(extra)
    return node("frame", name=name, children=children, props=props,
                x=x, y=y, width=w, height=h)


def vspace(h) -> dict:
    return F("Espace", [], h=h, fill="none", sizingH="fill", sizingV="fixed")


def hspace() -> dict:
    return F("Espace", [], h=1, fill="none", sizingH="fill", sizingV="fixed")


def vflex() -> dict:
    """Espaceur flexible : pousse le groupe suivant en bas d'un cadre à hauteur fixe."""
    return F("Espace flexible", [], h=0, fill="none", sizingH="fill", sizingV="fill")


def stack(items, gap=0) -> list:
    """Intercale des espaceurs entre les enfants d'une colonne verticale."""
    if not gap:
        return list(items)
    out = []
    for i, item in enumerate(items):
        if i:
            out.append(vspace(gap))
        out.append(item)
    return out


def row(children, gap=8, main="min", cross="center", name="Ligne", **extra) -> dict:
    sizing_h = extra.pop("sizingH", "fill")
    sizing_v = extra.pop("sizingV", "hug")
    return F(name, children, layout="horizontal", gap=gap, main=main,
             cross=cross, sizingH=sizing_h, sizingV=sizing_v, **extra)


def icon(name: str, size=18, color="text/secondary", name_layer=None) -> dict:
    return T(icon_glyph(name), size, "icon", color, inline=True,
             name=name_layer or f"Icône {name}")


# ── Composants (components.rs) ───────────────────────────────────────────────
def button(label, variant="primary", icon_name=None, full=False, width=None,
           disabled=False, name=None):
    """Bouton standard : hauteur 34, police 13 Medium, padding horizontal 14, rayon 9."""
    if disabled:
        fill, stroke, fg = "surface/card", "border/default", "text/secondary"
    elif variant == "primary":
        fill, stroke, fg = "accent/primary", None, "text/onAccent"
    elif variant == "ghost":
        fill, stroke, fg = "surface/card", "border/default", "text/primary"
    elif variant == "soft":
        fill, stroke, fg = "surface/field", None, "text/primary"
    elif variant == "danger":
        fill, stroke, fg = "status/dangerSoft", None, "status/danger"
    else:  # quiet
        fill, stroke, fg = "none", None, "text/secondary"
    kids = []
    if icon_name:
        kids.append(icon(icon_name, 16, fg))
    kids.append(T(label, LABEL, "medium", fg, inline=True))
    sizing = "fill" if full else ("fixed" if width else "hug")
    return F(
        name or f"Bouton {label}", kids, h=BTN_H, w=width,
        layout="horizontal", gap=6, padding=[0, 14, 0, 14], main="center",
        cross="center", fill=fill, stroke=stroke, radius=R_BUTTON,
        sizingH=sizing, sizingV="fixed",
    )


def icon_button(icon_name, size=30, glyph=16, color="text/secondary", name=None):
    return F(name or f"Bouton icône {icon_name}",
             [icon(icon_name, glyph, color)], w=size, h=size,
             layout="horizontal", main="center", cross="center", fill="none",
             radius=8, sizingH="fixed", sizingV="fixed")


def link(label, icon_name="EXPAND_MORE", color="accent/primary") -> dict:
    return row([icon(icon_name, 14, color), T(label, SMALL, "medium", color, inline=True)],
               gap=6, main="min", name=f"Lien {label}", h=20, sizingV="fixed")


def badge(label, tone="accent") -> dict:
    fills = {"accent": "accent/soft", "success": "status/successSoft",
             "warning": "status/warningSoft", "danger": "status/dangerSoft",
             "neutral": "surface/cardHover"}
    colors = {"accent": "accent/primary", "success": "status/success",
              "warning": "status/warning", "danger": "status/danger",
              "neutral": "text/secondary"}
    return F(f"Badge {label}", [T(label, MICRO, "medium", colors[tone], inline=True)],
             layout="horizontal", padding=[3, 8, 3, 8], cross="center",
             fill=fills[tone], radius=6, sizingH="hug", sizingV="hug")


def chip(label, selected=False, name=None) -> dict:
    return F(name or f"Pastille {label}",
             [T(label, LABEL, "medium", "text/onAccent" if selected else "text/primary",
                inline=True)],
             h=28, layout="horizontal", padding=[0, 12, 0, 12], cross="center",
             fill="accent/primary" if selected else "none",
             stroke=None if selected else "border/default", radius=14,
             sizingH="hug", sizingV="fixed")


def tool_pill(label, value, tone="success") -> dict:
    """Pastille d'outil d'écran Connexion : icône 13, nom MICRO, valeur MONO, rayon 8."""
    return F(f"Outil {label}",
             [icon("CHECK_CIRCLE" if tone == "success" else "WARNING", 13, f"status/{tone}"),
              T(label, MICRO, "medium", "text/primary", inline=True),
              T(value, MONO_SIZE, "mono", "text/primary", inline=True)],
             layout="horizontal", gap=6, padding=[5, 9, 5, 9], cross="center",
             fill=f"status/{tone}Soft", radius=8, sizingH="hug", sizingV="hug")


def field(label, placeholder="", value=None, width=None, mono=False, name=None):
    """Champ étiqueté : libellé 12 Medium secondaire, saisie rayon 8, marges 10/8."""
    text_value = value if value is not None else placeholder
    color = "text/primary" if value is not None else "text/secondary"
    input_box = F(f"Saisie {label or 'champ'}",
                  [T(text_value, MONO_SIZE if mono else BODY,
                     "mono" if mono else "regular", color,
                     maxLines=1, textAutoResize="truncate")],
                  w=width, layout="horizontal", padding=[8, 10, 8, 10], cross="center",
                  fill="surface/field", stroke="border/default", radius=R_INPUT,
                  sizingH="fixed" if width else "fill", sizingV="hug")
    kids = []
    if label:
        kids.append(T(label, SMALL, "medium", "text/secondary", inline=True))
        kids.append(vspace(6))
    kids.append(input_box)
    return F(name or f"Champ {label}", kids, w=width, layout="vertical", gap=0,
             sizingH="fixed" if width else "fill", sizingV="hug")


def password_field(label, placeholder="••••••••") -> dict:
    input_box = F("Saisie mot de passe",
                  [T(placeholder, BODY, "regular", "text/secondary", inline=True)],
                  layout="horizontal", padding=[8, 10, 8, 10], cross="center",
                  fill="surface/field", stroke="border/default", radius=R_INPUT,
                  sizingH="fill", sizingV="hug")
    return F(f"Champ {label}", [
        T(label, SMALL, "medium", "text/secondary", inline=True), vspace(6),
        row([input_box, icon_button("VISIBILITY", size=28, glyph=15)], gap=8,
            main="min", cross="center"),
    ], layout="vertical", gap=0, sizingH="fill", sizingV="hug")


def search_field(placeholder, width=None) -> dict:
    kids = [icon("SEARCH", 15, "text/secondary"),
            T(placeholder, LABEL, "regular", "text/secondary", inline=True)]
    return F("Recherche", kids, w=width, layout="horizontal", gap=8,
             padding=[3, 8, 3, 8], cross="center", fill="surface/field",
             stroke="border/default", radius=R_INPUT,
             sizingH="fixed" if width else "fill", sizingV="hug")


def combobox(value, width=220) -> dict:
    return F(f"Liste {value}",
             [T(value, BODY, "regular", "text/primary", inline=True), hspace(),
              icon("DROP_DOWN", 16, "text/primary")],
             w=width, h=BTN_H, layout="horizontal", gap=8, padding=[0, 10, 0, 10],
             cross="center", fill="surface/card", stroke="border/default",
             radius=R_INPUT, sizingH="fixed", sizingV="fixed")


def segmented(options, selected=0, full=False) -> dict:
    """Contrôle segmenté : segments 26 px, cadre marge 3, rayon 10, espacement 3."""
    segs = []
    for i, opt in enumerate(options):
        on = i == selected
        segs.append(F(f"Segment {opt}",
                      [T(opt, LABEL, "medium",
                         "text/onAccent" if on else "text/primary", inline=True)],
                      h=26, layout="horizontal", padding=[0, 10, 0, 10],
                      main="center", cross="center",
                      fill="accent/primary" if on else "none", radius=7,
                      sizingH="fill" if full else "hug", sizingV="fixed"))
    return F("Segmenté", segs, layout="horizontal", gap=3, padding=3,
             cross="center", fill="surface/card", stroke="border/default",
             radius=10, sizingH="fill" if full else "hug", sizingV="hug")


def switch(on=True) -> dict:
    """Interrupteur : piste 46 × 26, curseur 22."""
    track = R(46, 26, fill="status/success" if on else "border/strong", radius=13,
              name="Piste")
    knob = R(22, 22, fill="text/onAccent" if on else "surface/card", radius=11,
             name="Curseur", x=22 if on else 2, y=2)
    return F("Interrupteur", [track, knob], w=46, h=26, fill="none",
             sizingH="fixed", sizingV="fixed")


def switch_row(label, on=True, description=None) -> dict:
    left = [T(label, BODY, "medium", "text/primary", inline=True)]
    if description:
        left += [vspace(4), T(description, SMALL, "regular", "text/secondary")]
    left_col = F("Libellé", left, layout="vertical", gap=0,
                 sizingH="fill", sizingV="hug")
    return row([left_col, switch(on)], gap=12, main="spaceBetween", cross="center",
               name=f"Interrupteur {label}")


def checkbox_row(label, value=None, checked=True) -> dict:
    box_kids = [R(18, 18, fill="accent/primary" if checked else "surface/field",
                  radius=4, stroke=None if checked else "border/strong")]
    if checked:
        tick = icon("CHECK", 12, "text/onAccent")
        tick["x"], tick["y"] = 3, 3
        box_kids.append(tick)
    box = F("Case", box_kids, w=18, h=18, fill="none",
            sizingH="fixed", sizingV="fixed")
    left = row([box, T(label, LABEL, "medium", "text/primary", inline=True)],
               gap=10, main="min")
    kids = [left]
    if value is not None:
        kids += [hspace(), T(value, MONO_SIZE, "mono", "text/secondary", inline=True)]
    return F(f"Ligne {label}", kids, h=30, layout="horizontal", gap=8,
             padding=[0, 10, 0, 10], cross="center", sizingH="fill", sizingV="fixed")


def labeled_control(label, control, avail, threshold=420):
    """Libellé à gauche (largeur de contenu) si la place le permet, sinon au-dessus."""
    lab = T(label, SMALL, "regular", "text/secondary", inline=True)
    if avail >= threshold:
        return row([lab, control], gap=8, main="min", cross="center",
                   name=f"Contrôle {label}")
    return F(f"Contrôle {label}", [lab, vspace(2), control], layout="vertical",
             gap=0, sizingH="fill", sizingV="hug")


def hline() -> dict:
    """Filet horizontal pleine largeur de 1 px."""
    return F("Filet", [], h=1, fill="border/default", sizingH="fill", sizingV="fixed")


def section_label(label) -> dict:
    return T(label.upper(), MICRO, "medium", "text/secondary", inline=True,
             name=f"Section {label}", textCase="upper", letterSpacing=0.4)


def status_dot(diameter=8, tone="success") -> dict:
    return R(diameter, diameter, fill=f"status/{tone}", radius=diameter / 2,
             name="Pastille d'état")


def card(name, children, title=None, actions=None, pad=16, gap=0,
         title_size=TITLE, width=None, height=None, fill="surface/card"):
    kids = []
    if title is not None or actions is not None:
        left = T(title, title_size, "semibold", "text/primary", inline=True) if title else hspace()
        right = actions if actions is not None else hspace()
        if actions is not None:
            right["props"]["sizingH"] = "hug"
            right["props"]["sizingV"] = "hug"
        kids += [row([left, right], gap=8, main="spaceBetween", cross="center",
                     name="En-tête de carte"), vspace(M)]
    kids.extend(children)
    return F(name, kids, w=width, h=height, layout="vertical", gap=gap, padding=pad,
             fill=fill, stroke="border/default", sw=1, radius=R_CARD,
             sizingH="fixed" if width else "fill",
             sizingV="fixed" if height else "hug")


def card_actions(*items) -> dict:
    return row(list(items), gap=8, main="min", cross="center", name="Actions de carte",
               sizingH="hug", sizingV="hug")


def stat_tile(value, label, icon_name, tone="accent") -> dict:
    """Tuile de chiffre clé : marge 14, icône 36 × 36, valeur 22 SemiBold, libellé MICRO."""
    fills = {"accent": "accent/soft", "success": "status/successSoft",
             "warning": "status/warningSoft", "danger": "status/dangerSoft"}
    colors = {"accent": "accent/primary", "success": "status/success",
              "warning": "status/warning", "danger": "status/danger"}
    tile = F("Tuile icône", [icon(icon_name, 19, colors[tone])], w=36, h=36,
             layout="horizontal", main="center", cross="center",
             fill=fills[tone], radius=10, sizingH="fixed", sizingV="fixed")
    values = F("Valeurs", [T(str(value), 22, "semibold", "text/primary", inline=True),
                           T(label, MICRO, "regular", "text/secondary", inline=True)],
               layout="vertical", gap=2, sizingH="hug", sizingV="hug")
    return F(f"Tuile {label}", [tile, values], layout="horizontal", gap=10,
             padding=14, cross="center", fill="surface/card", stroke="border/default",
             radius=R_CARD, sizingH="fill", sizingV="hug")


# Groupes de tuiles construits pendant la génération ; `generate.py` s'en sert
# pour égaliser les hauteurs des cartes d'une même rangée (components::tile_grid).
GRID_REGISTRY: list[dict] = []
CURRENT_PAGE: str | None = None


def tile_grid(cards, avail, min_tile_w, gap_x=8, gap_y=12):
    """Grille responsive identique à components::tile_grid."""
    cols = max(1, min(len(cards), int((avail + gap_x) // (min_tile_w + gap_x))))
    GRID_REGISTRY.append({
        "page": CURRENT_PAGE, "cols": cols,
        "names": [c.get("name") for c in cards],
    })
    if cols == 1:
        return F("Colonne de tuiles", stack(cards, gap_y), layout="vertical", gap=0,
                 sizingH="fill", sizingV="hug")
    rows = (len(cards) + cols - 1) // cols
    return F("Grille de tuiles", cards, layout="grid", gridColumns=cols, gridRows=rows,
             columnTracks=["1fr"] * cols, gap=gap_x, crossGap=gap_y,
             sizingH="fill", sizingV="hug")


def empty_state(message, suggestion, button_label=None, icon_name="INBOX") -> dict:
    circle = F("Icône d'état vide", [icon(icon_name, 21, "text/secondary")],
               w=44, h=44, layout="horizontal", main="center", cross="center",
               fill="surface/rowAlt", radius=22, sizingH="fixed", sizingV="fixed")
    kids = [vspace(18), circle, vspace(8),
            T(message, BODY, "medium", "text/primary", inline=True, align="center"),
            vspace(4),
            T(suggestion, SMALL, "regular", "text/secondary", inline=True, align="center")]
    if button_label:
        kids += [vspace(10), button(button_label, "primary")]
    else:
        kids.append(vspace(10))
    return F("État vide", kids, layout="vertical", gap=0, main="center",
             cross="center", padding=[0, 16, 0, 16], sizingH="fill", sizingV="hug")


def banner(title, body, tone="warning", icon_name="DOWNLOAD", action="Installer") -> dict:
    head = row([icon(icon_name, 18, f"status/{tone}"),
                F("Textes", [T(title, BODY, "medium", "text/primary", inline=True), vspace(4),
                             T(body, SMALL, "regular", "text/secondary")],
                  layout="vertical", gap=0, sizingH="fill", sizingV="hug")],
               gap=10, main="min", cross="min")
    kids = [head]
    if action:
        kids += [vspace(10), button(action, "primary", icon_name=icon_name)]
    return F(f"Bandeau {title}", kids, layout="vertical", gap=0, padding=14,
             fill=f"status/{tone}Soft", radius=11, sizingH="fill", sizingV="hug")


def cell(value, width, size=MONO_SIZE, weight="mono", color="text/primary", align="left"):
    t = T(value, size, weight, color, inline=True, align=align,
          maxLines=1, textAutoResize="truncate")
    t["width"] = width
    t["props"]["sizingH"] = "fixed"
    return t


def table(headers, widths, rows, gap=10, row_h=38, right_width=30, right_icon="COPY",
          selected=None, zebra=False, name="Tableau"):
    """Tableau à colonnes fixes ; la dernière colonne d'action est poussée à droite."""
    header_cells = [cell(h, w, MICRO, "medium", "text/secondary")
                    for h, w in zip(headers, widths)]
    tail = [hspace()]
    if right_width > 0:
        tail.append(F("Action", [], w=right_width, h=1, fill="none",
                      sizingH="fixed", sizingV="fixed"))
    header = F("En-tête", header_cells + tail,
               h=18, layout="horizontal", gap=gap, padding=[0, 4, 0, 4],
               cross="center", sizingH="fill", sizingV="fixed")
    kids = [header, vspace(2), hline(), vspace(2)]
    for i, values in enumerate(rows):
        is_sel = selected is not None and i == selected
        fill = "accent/soft" if is_sel else ("surface/rowAlt" if zebra and i % 2 else "none")
        cells = []
        for v, w in zip(values, widths):
            if isinstance(v, str):
                cells.append(cell(v, w))
            else:
                cells.append(F("Cellule", [v], w=w, layout="horizontal", main="min",
                               cross="center", fill="none", sizingH="fixed",
                               sizingV="hug"))
        row_kids = cells + [hspace()]
        if right_width > 0:
            row_kids.append(icon_button(right_icon, size=right_width, glyph=12,
                                        color="text/secondary"))
        kids.append(F(f"Ligne {i + 1}", row_kids, h=row_h, layout="horizontal", gap=gap,
                      padding=[0, 4, 0, 4], cross="center", fill=fill,
                      radius=8 if is_sel else 0, sizingH="fill", sizingV="fixed"))
        if i + 1 < len(rows):
            kids.append(vspace(5))
    return F(name, kids, layout="vertical", gap=0, sizingH="fill", sizingV="hug")


# ── Coquille de l'application (ui/mod.rs) ────────────────────────────────────
def logo_tile(size=32) -> dict:
    return F("Logo", [icon("SHIELD", size * 0.55, "accent/primary")],
             w=size, h=size, layout="horizontal", main="center", cross="center",
             fill="accent/soft", radius=9, sizingH="fixed", sizingV="fixed")


def nav_item(label, icon_name, active=False, badge_text=None) -> dict:
    fg = "accent/primary" if active else "text/primary"
    kids = [R(3, 16, fill="accent/primary" if active else "none", radius=2, name="Indicateur"),
            icon(icon_name, 18, "accent/primary" if active else "text/secondary")]
    kids.append(T(label, 13.5, "medium", fg, inline=True))
    kids.append(hspace())
    if badge_text:
        badge_fill = "surface/card" if active else "surface/cardHover"
        badge_color = "accent/primary" if active else "text/secondary"
        kids.append(F("Compteur", [T(badge_text, 10, "medium", badge_color, inline=True)],
                      h=18, layout="horizontal", padding=[0, 6, 0, 6], cross="center",
                      fill=badge_fill, radius=9, sizingH="hug", sizingV="fixed"))
    return F(f"Onglet {label}", kids, h=36, layout="horizontal", gap=10,
             padding=[0, 8, 0, 8], cross="center",
             fill="accent/soft" if active else "none", radius=8,
             sizingH="fill", sizingV="fixed")


def sidebar(active: str, height: float) -> dict:
    admin = [section_label("Administration"), vspace(S)]
    admin += stack([nav_item(label, ic, label == active, NAV_BADGES.get(label))
                    for label, ic in NAV[:5]], gap=2)
    suivi = [vspace(M), section_label("Suivi"), vspace(S),
             nav_item(*NAV[5], active=NAV[5][0] == active)]
    bottom = stack([
        nav_item(*NAV[6], active=NAV[6][0] == active),
        vspace(M), hline(), vspace(M),
        T(f"Bastion v{VERSION}", MICRO, "regular", "text/secondary", inline=True),
        vspace(S),
        row([status_dot(8, "success"),
             T("Local (assistant root)", SMALL, "regular", "text/secondary", inline=True)],
            gap=8, main="min"),
    ], gap=0)
    kids = [row([logo_tile(32),
                 F("Nom", [T("Bastion", 17, "semibold", "text/primary", inline=True), vspace(2),
                            T("UFW · Fail2Ban · ClamAV", MICRO, "regular",
                              "text/secondary", inline=True)],
                     layout="vertical", gap=0, sizingH="hug", sizingV="hug")],
              gap=10, main="min", cross="center"),
            vspace(L)] + admin + suivi + [vflex()] + bottom
    return F("Barre latérale", kids, w=SIDEBAR_W, h=height, layout="vertical", gap=0,
             padding=[12, 12, 16, 12], fill="surface/chrome", stroke="border/default",
             sides=[0, 1, 0, 0], sizingH="fixed", sizingV="fixed")


def bottom_nav(active: str, width: float) -> dict:
    item_w = (width - 4) / len(NAV)
    items = []
    for label, ic in NAV:
        on = label == active
        fg = "accent/primary" if on else "text/primary"
        items.append(F(
            f"Onglet {label}",
            [icon(ic, 20, fg), T(label, 10, "medium", fg, inline=True, align="center")],
            w=item_w, h=52, layout="vertical", gap=5, padding=[7, 2, 7, 2],
            main="center", cross="center", fill="accent/soft" if on else "none",
            radius=10, sizingH="fixed", sizingV="fixed"))
    return F("Navigation basse", items, w=width, h=BOTTOM_NAV_H, layout="horizontal",
             gap=0, padding=[5, 2, 5, 2], fill="surface/chrome",
             stroke="border/default", sides=[1, 0, 0, 0], sizingH="fixed", sizingV="fixed")


def status_bar(compact: bool, width: float) -> dict:
    pad_x = 12 if compact else 20
    return F("Barre d'état",
             [T("Pare-feu actif", MICRO, "regular", "text/secondary", inline=True),
              hspace(), T("Auto", 10, "regular", "text/secondary", inline=True)],
             w=width, h=STATUS_H, layout="horizontal", padding=[4, pad_x, 4, pad_x],
             cross="center", fill="surface/chrome", sizingH="fixed", sizingV="fixed")


def screen(title, subtitle, blocks, active, compact, width, height, frame_name=None):
    """Une page : coquille large (barre latérale) ou compacte (navigation basse)."""
    if compact:
        title_size, pad = DISPLAY_COMPACT, [12, 14, 12, 14]
    else:
        title_size, pad = DISPLAY_WIDE, [18, 24, 18, 24]
    header = [T(title, title_size, "semibold", "text/primary", inline=True,
                name="Titre d'écran")]
    if subtitle and not compact:
        header += [vspace(4), T(subtitle, SMALL, "regular", "text/secondary",
                                name="Sous-titre")]
    kids = header + [vspace(S)]
    for i, block in enumerate(blocks):
        if i:
            kids.append(vspace(M))
        kids.append(block)
    status_h = STATUS_H
    if compact:
        content_h = height - status_h - BOTTOM_NAV_H
        main = F("Contenu", kids, w=width, h=content_h, x=0, y=0, layout="vertical",
                 gap=0, padding=pad, overflow="vertical", sizingH="fixed",
                 sizingV="fixed", absolute=True)
        status = status_bar(True, width)
        status["x"], status["y"] = 0, content_h
        status["props"]["absolute"] = True
        nav = bottom_nav(active, width)
        nav["x"], nav["y"] = 0, content_h + status_h
        nav["props"]["absolute"] = True
        children = [main, status, nav]
    else:
        side_h = height - status_h
        side = sidebar(active, side_h)
        side["x"], side["y"] = 0, 0
        side["props"]["absolute"] = True
        main = F("Contenu", kids, w=width - SIDEBAR_W, h=side_h, x=SIDEBAR_W, y=0,
                 layout="vertical", gap=0, padding=pad, overflow="vertical",
                 sizingH="fixed", sizingV="fixed", absolute=True)
        status = status_bar(False, width)
        status["x"], status["y"] = 0, side_h
        status["props"]["absolute"] = True
        children = [side, main, status]
    return F(frame_name or title, children, w=width, h=height, fill="surface/bg",
             sizingH="fixed", sizingV="fixed")
