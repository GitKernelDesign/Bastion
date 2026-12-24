#!/usr/bin/env python3
"""Génère UI/bastion-ui.figcraft : la maquette FigCraft de toute l'interface Bastion.

Le script construit un document FigCraft (une page par écran) à partir de la
palette, des rayons et des libellés de l'application (0.4.2), puis rend chaque
page en PNG dans UI/renders/ pour contrôle visuel.

Prérequis : FigCraft 0.21+ (CLI `figcraft-cli` fourni avec l'application).

Usage :
    python3 UI/generate.py                       # utilise FIGCRAFT_CLI ou ~/Applications/FigCraft
    FIGCRAFT_CLI=/chemin/vers/figcraft-cli python3 UI/generate.py

Le fichier produit est modifiable dans FigCraft (couches, auto layout,
variables de couleur) ; relancer ce script le regenère à l'identique.
"""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent
OUT_FILE = HERE / "bastion-ui.figcraft"
RENDERS = HERE / "renders"
SVG = HERE / "svg"

# ── Typographie ──────────────────────────────────────────────────────────────
# IBM Plex Sans / Mono : les polices embarquées par Bastion, présentes sur le
# poste. Repli sur la police système si absentes.
UI_FONT = "IBM Plex Sans"
MONO_FONT = "IBM Plex Mono"

# ── Géométrie (identique à crates/bastion/src/theme.rs) ──────────────────────
R_INPUT = 8
R_BUTTON = 9
R_CARD = 13
BTN_H = 34.0
FIELD_H = 34.0

SCREEN_W = 420
SCREEN_H = 860
PAD = 16
GAP = 12


GLYPHS = {
    "Connexion": "➜",
    "Pare-feu": "⛨",
    "Fail2Ban": "⚖",
    "Antivirus": "✚",
    "Entretien": "⏱",
    "Journal": "▤",
    "Paramètres": "⚙",
    "Local": "⌂",
    "SSH": "➜",
}


def icon(label: str, size: float = 18, color: str = "text/secondary", active: bool = False) -> dict:
    """Icône typographique monochrome (DejaVu Sans) — à remplacer par l'ensemble
    d'icônes de l'application quand on l'intègre dans le code."""
    return T(
        GLYPHS.get(label, "•"),
        size,
        400,
        "accent/primary" if active else color,
        family="DejaVu Sans",
        inline=True,
        name=f"Icône {label}",
    )


def col(name: str) -> dict:
    """Référence à une variable de couleur de la collection « Bastion »."""
    return {"$var": name}


def blend(fg: str, bg: str, t: float) -> str:
    """Mélange identique à components::blend (fg * t + bg * (1 - t))."""
    fg = fg.lstrip("#")
    bg = bg.lstrip("#")
    out = []
    for i in (0, 2, 4):
        a = int(fg[i : i + 2], 16)
        b = int(bg[i : i + 2], 16)
        out.append(round(a * t + b * (1 - t)))
    return "#%02X%02X%02X" % tuple(out)


# Palette claire (theme.rs, Palette::new(Light)). Les variantes « soft »
# reproduisent Palette::soft (blend avec la carte à 12 % en clair, 20 % en sombre).
LIGHT = {
    "bg": "#F2EDE9",
    "chrome": "#FAF7F4",
    "card": "#FFFFFF",
    "cardHover": "#F6F0EC",
    "field": "#FAF7F4",
    "border": "#E6DBD3",
    "borderStrong": "#D3C4BA",
    "text": "#1F1A17",
    "textSecondary": "#6F625A",
    "accent": "#B4532F",
    "accentHover": "#9C4526",
    "onAccent": "#FFFFFF",
    "success": "#0F7B57",
    "warning": "#A15C07",
    "danger": "#B4233C",
    "rowAlt": "#FAF6F3",
}
DARK = {
    "bg": "#141110",
    "chrome": "#0E0B0A",
    "card": "#1E1917",
    "cardHover": "#282120",
    "field": "#171312",
    "border": "#352C28",
    "borderStrong": "#463A34",
    "text": "#F5EFEB",
    "textSecondary": "#A99A90",
    "accent": "#E38B66",
    "accentHover": "#F0A184",
    "onAccent": "#1B0F09",
    "success": "#57D9A3",
    "warning": "#F5C264",
    "danger": "#FF8095",
    "rowAlt": "#181413",
}

# Noms de variables → (rôle, couleurs clair/sombre, teinte « soft » ou None)
VARIABLES = [
    ("surface/bg", None, "bg"),
    ("surface/chrome", None, "chrome"),
    ("surface/card", None, "card"),
    ("surface/cardHover", None, "cardHover"),
    ("surface/field", None, "field"),
    ("surface/rowAlt", None, "rowAlt"),
    ("border/default", None, "border"),
    ("border/strong", None, "borderStrong"),
    ("text/primary", None, "text"),
    ("text/secondary", None, "textSecondary"),
    ("text/onAccent", None, "onAccent"),
    ("accent/primary", None, "accent"),
    ("accent/hover", None, "accentHover"),
    ("accent/soft", "accent", "accent"),
    ("status/success", None, "success"),
    ("status/successSoft", "success", "success"),
    ("status/warning", None, "warning"),
    ("status/warningSoft", "warning", "warning"),
    ("status/danger", None, "danger"),
    ("status/dangerSoft", "danger", "danger"),
]


def variable_commands() -> list[dict]:
    cmds = [
        {
            "command": "variable.createCollection",
            "params": {"name": "Bastion", "modes": ["Light", "Dark"]},
        }
    ]
    for name, soft_of, key in VARIABLES:
        if soft_of is None:
            light, dark = LIGHT[key], DARK[key]
        else:
            # Palette::soft : blend(teinte, carte, 0.12 clair / 0.20 sombre)
            light = blend(LIGHT[soft_of], LIGHT["card"], 0.12)
            dark = blend(DARK[soft_of], DARK["card"], 0.20)
        cmds.append(
            {
                "command": "variable.create",
                "params": {
                    "collection": "Bastion",
                    "name": name,
                    "type": "color",
                    "values": {"Light": light, "Dark": dark},
                },
            }
        )
    return cmds


# ── Constructeurs de couches ─────────────────────────────────────────────────
def node(
    type_: str,
    name: str | None = None,
    children: list[dict] | None = None,
    props: dict | None = None,
    **geom,
) -> dict:
    """Paramètres d'un `node.create` (les enfants sont des paramètres, sans `command`)."""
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


def T(
    text: str,
    size: float = 14,
    weight: int = 400,
    color: str | dict = "text/primary",
    name: str | None = None,
    family: str = UI_FONT,
    inline: bool = False,
    **extra,
) -> dict:
    """Texte. Par défaut il remplit la largeur de son parent (retour à la ligne) ;
    `inline=True` laisse la largeur au contenu (libellés de boutons, cellules…)."""
    props = {
        "fontSize": size,
        "fontWeight": weight,
        "fontFamily": family,
        "fill": col(color) if isinstance(color, str) else color,
    }
    if not inline:
        props["sizingH"] = "fill"
    props.update(extra)
    return node("text", name=name, props=props, text=text)


def R(
    w: float,
    h: float,
    fill: dict | str | None = None,
    radius: float = 0,
    stroke: dict | str | None = None,
    weight: float = 1,
    name: str | None = None,
    **extra,
) -> dict:
    props = {"cornerRadius": radius}
    if fill is not None:
        props["fill"] = fill
    if stroke is not None:
        props["stroke"] = stroke
        props["strokeWeight"] = weight
    props.update(extra)
    return node("rectangle", name=name, width=w, height=h, props=props)


def F(
    name: str,
    children: list[dict],
    w: float | None = None,
    h: float | None = None,
    x: float | None = None,
    y: float | None = None,
    props: dict | None = None,
) -> dict:
    return node("frame", name=name, children=children, props=props, width=w, height=h, x=x, y=y)


def card(
    name: str,
    children: list[dict],
    pad: float = PAD,
    gap: float = GAP,
    fill="surface/card",
    stroke="border/default",
    radius: float = R_CARD,
    title: str | None = None,
    **extra,
) -> dict:
    if title:
        children = [T(title, 16, 600, "text/primary", inline=True, name="Titre de carte")] + list(children)
    props = {
        "fill": col(fill),
        "cornerRadius": radius,
        "stroke": col(stroke),
        "strokeWeight": 1,
        "layout": "vertical",
        "gap": gap,
        "padding": pad,
        "sizingH": "fill",
        "sizingV": "hug",
    }
    props.update(extra)
    return F(name, children, props=props)


def row(
    children: list[dict],
    gap: float = 8,
    main: str = "spaceBetween",
    cross: str = "center",
    name: str | None = None,
    **extra,
) -> dict:
    props = {
        "layout": "horizontal",
        "gap": gap,
        "mainAlign": main,
        "crossAlign": cross,
        "sizingH": "fill",
        "sizingV": "hug",
    }
    props.update(extra)
    return F(name or "Ligne", children, props=props)


def button(
    label: str,
    primary: bool = True,
    width: float | None = None,
    name: str | None = None,
    full: bool = False,
) -> dict:
    fill = col("accent/primary") if primary else col("surface/field")
    text_color = col("text/onAccent") if primary else col("text/primary")
    stroke = None if primary else col("border/default")
    props = {
        "fill": fill,
        "cornerRadius": R_BUTTON,
        "layout": "horizontal",
        "gap": 6,
        "padding": [0, 12, 0, 12],
        "mainAlign": "center",
        "crossAlign": "center",
        "sizingH": "fill" if (width or full) else "hug",
        "sizingV": "fixed",
        "height": BTN_H,
    }
    if stroke is not None:
        props["stroke"] = stroke
        props["strokeWeight"] = 1
    if width:
        props["width"] = width
    return F(
        name or f"Bouton {label}",
        [T(label, 13, 600, text_color, inline=True, textAlign="center")],
        props=props,
    )


def field(label: str, placeholder: str, width: float | None = None, name: str | None = None) -> dict:
    input_props = {
        "fill": col("surface/field"),
        "stroke": col("border/default"),
        "strokeWeight": 1,
        "cornerRadius": R_INPUT,
        "height": FIELD_H,
        "layout": "horizontal",
        "padding": [0, 10, 0, 10],
        "crossAlign": "center",
        "sizingV": "fixed",
    }
    if width:
        input_props["width"] = width
    else:
        input_props["sizingH"] = "fill"
    return F(
        name or f"Champ {label}",
        [
            T(label, 12, 600, "text/secondary"),
            F(
                f"Saisie {label}",
                [T(placeholder, 13, 400, "text/secondary")],
                props=input_props,
            ),
        ],
        props={"layout": "vertical", "gap": 6, "sizingH": "fill", "sizingV": "hug"},
    )


def badge(label: str, fill: str = "accent/soft", color: str = "accent/primary") -> dict:
    return F(
        f"Badge {label}",
        [T(label, 11, 600, color, inline=True)],
        props={
            "fill": col(fill),
            "cornerRadius": 6,
            "padding": [0, 8, 0, 8],
            "height": 22,
            "layout": "horizontal",
            "crossAlign": "center",
            "sizingH": "hug",
            "sizingV": "fixed",
        },
    )


def pill(label: str, status: str = "success") -> dict:
    return F(
        f"Pastille {label}",
        [T(label, 12, 600, f"status/{status}", inline=True)],
        props={
            "fill": col(f"status/{status}Soft"),
            "cornerRadius": 6,
            "padding": [0, 8, 0, 8],
            "height": 24,
            "layout": "horizontal",
            "crossAlign": "center",
            "sizingH": "hug",
            "sizingV": "fixed",
        },
    )


def checkbox(label: str, checked: bool = True, name: str | None = None) -> dict:
    box = R(
        16,
        16,
        fill=col("accent/primary") if checked else col("surface/field"),
        radius=4,
        stroke=None if checked else col("border/strong"),
        name="Case",
    )
    children = [box]
    if checked:
        children.append(
            T(
                "✓",
                11,
                700,
                {"$var": "text/onAccent"},
                family="DejaVu Sans",
                name="Coche",
                inline=True,
                absolute=True,
                x=4,
                y=1,
            )
        )
    return row(
        [F("Case", children, w=16, h=16, props={}), T(label, 13, 400, "text/primary")],
        gap=10,
        main="min",
        name=name or f"Case {label}",
    )


def switch(on: bool = True, name: str | None = None) -> dict:
    track = R(
        34,
        20,
        fill=col("accent/primary") if on else col("border/strong"),
        radius=10,
        name="Piste",
    )
    knob = R(
        16,
        16,
        fill=col("text/onAccent") if on else col("surface/card"),
        radius=8,
        name="Curseur",
        x=16 if on else 2,
        y=2,
    )
    return F(name or "Interrupteur", [track, knob], w=34, h=20, props={})


def kv(label: str, value: str, value_color: str = "text/primary") -> dict:
    return row(
        [
            T(label, 13, 400, "text/secondary", inline=True),
            T(value, 13, 500, value_color, inline=True, textAlign="right"),
        ],
        gap=12,
        name=f"{label} : {value}",
    )


def table(headers: list[str], widths: list[float], rows: list[list[str]]) -> dict:
    """Tableau simple : en-tête + lignes, colonnes à largeur fixe."""
    header_cells = [
        T(h, 11, 600, "text/secondary", name=f"Col {h}")
        for h, w in zip(headers, widths)
    ]
    header_row = F(
        "En-tête",
        header_cells,
        props={
            "layout": "horizontal",
            "gap": 8,
            "padding": [0, 8, 0, 8],
            "sizingH": "fill",
            "sizingV": "hug",
        },
    )
    # largeurs explicites : chaque cellule porte sa largeur
    for cell, w in zip(header_cells, widths):
        cell["props"]["width"] = w
        cell["props"]["sizingH"] = "fixed"
    body = []
    for i, r in enumerate(rows):
        cells = []
        for value, w in zip(r, widths):
            cells.append(T(value, 12, 400, "text/primary", name=f"Cell {w}"))
            cells[-1]["props"]["width"] = w
            cells[-1]["props"]["sizingH"] = "fixed"
        body.append(
            F(
                f"Ligne {i + 1}",
                cells,
                props={
                    "layout": "horizontal",
                    "gap": 8,
                    "padding": [6, 8, 6, 8],
                    "sizingH": "fill",
                    "sizingV": "hug",
                    "fill": col("surface/rowAlt") if i % 2 else col("surface/card"),
                    "cornerRadius": 6,
                },
            )
        )
    return F(
        "Tableau",
        [header_row] + body,
        props={"layout": "vertical", "gap": 2, "sizingH": "fill", "sizingV": "hug"},
    )


NAV_ITEMS = [
    ("Connexion", True),
    ("Pare-feu", False),
    ("Fail2Ban", False),
    ("Antivirus", False),
    ("Entretien", False),
    ("Journal", False),
    ("Paramètres", False),
]


def nav_bar(active: str) -> dict:
    items = []
    for label, _ in NAV_ITEMS:
        is_active = label == active
        tile = icon(label, 16, active=is_active)
        items.append(
            F(
                f"Onglet {label}",
                [
                    tile,
                    T(
                        label,
                        10,
                        600 if is_active else 400,
                        "accent/primary" if is_active else "text/secondary",
                        inline=True,
                        textAlign="center",
                    ),
                ],
                w=SCREEN_W / len(NAV_ITEMS),
                props={
                    "layout": "vertical",
                    "gap": 4,
                    "padding": [4, 2, 4, 2],
                    "cornerRadius": 8,
                    "fill": col("accent/soft") if is_active else col("surface/card"),
                    "crossAlign": "center",
                    "sizingV": "fixed",
                    "height": 52,
                },
            )
        )
    return F(
        "Navigation",
        items,
        props={
            "layout": "horizontal",
            "gap": 0,
            "padding": [6, 0, 6, 0],
            "fill": col("surface/chrome"),
            "stroke": col("border/default"),
            "strokeWeight": 1,
            "sizingH": "fill",
            "sizingV": "fixed",
            "height": 64,
        },
    )


def status_bar(text: str) -> dict:
    return F(
        "Barre d'état",
        [T(text, 11, 500, "text/secondary", inline=True)],
        props={
            "layout": "horizontal",
            "padding": [0, 12, 0, 12],
            "crossAlign": "center",
            "fill": col("surface/chrome"),
            "sizingH": "fill",
            "sizingV": "fixed",
            "height": 26,
        },
    )


def screen(title: str, subtitle: str | None, blocks: list[dict], active: str, status: str) -> list[dict]:
    """Une page : titre, sous-titre, blocs, barre d'état et navigation."""
    content_children = [T(title, 24, 700, "text/primary", name="Titre")]
    if subtitle:
        content_children.append(T(subtitle, 13, 400, "text/secondary", name="Sous-titre"))
    content_children.extend(blocks)
    content = F(
        "Contenu",
        content_children,
        props={
            "layout": "vertical",
            "gap": GAP,
            "padding": PAD,
            "sizingH": "fill",
            "sizingV": "hug",
            "overflow": "both",
        },
    )
    frame = F(
        title,
        [content, status_bar(status), nav_bar(active)],
        w=SCREEN_W,
        props={
            "fill": col("surface/bg"),
            "layout": "vertical",
            "gap": 0,
            "padding": 0,
            "sizingH": "fixed",
            "sizingV": "hug",
        },
    )
    return [
        {"command": "page.add", "params": {"name": title}},
        cmd_node(frame),
    ]


# ── Écrans ───────────────────────────────────────────────────────────────────
def page_design_system() -> list[dict]:
    """Page « Design system » : palette, typographie, composants de référence."""
    swatches = []
    for name, soft_of, key in VARIABLES:
        if soft_of is None:
            light = LIGHT[key]
        else:
            light = blend(LIGHT[soft_of], LIGHT["card"], 0.12)
        swatches.append(
            row(
                [
                    R(24, 24, fill=col(name), radius=6, stroke=col("border/default"), name="Échantillon"),
                    T(name, 12, 500, "text/primary", inline=True),
                    T(light.upper(), 12, 400, "text/secondary", inline=True, family=MONO_FONT),
                ],
                gap=10,
                main="spaceBetween",
                name=f"Variable {name}",
            )
        )
    palette = card(
        "Palette",
        [T("Couleurs (variables « Bastion », modes Clair / Sombre)", 13, 600)]
        + swatches,
    )
    typo = card(
        "Typographie",
        [
            T("Titre d'écran — 24 / 700", 24, 700),
            T("Titre de carte — 16 / 600", 16, 600),
            T("Corps de texte — 14 / 400", 14, 400),
            T("Texte secondaire — 13 / 400", 13, 400, "text/secondary"),
            T("ufw status verbose  →  Status: active", 12, 400, "text/primary", family=MONO_FONT),
        ],
    )
    components = card(
        "Composants",
        [
            row([badge("LOCAL"), badge("SSH", fill="surface/field", color="text/secondary")], main="min", gap=8),
            row([pill("ufw 0.36.2"), pill("Fail2Ban v1.1.1")], main="min", gap=8),
            row([button("Se connecter"), button("Annuler", primary=False)], main="min", gap=8),
            field("Hôte", "Adresse IP ou nom DNS"),
            switch(True),
            checkbox("Limiter l'analyse à 70 % du processeur"),
        ],
    )
    frame = F(
        "Design system",
        [palette, typo, components],
        w=SCREEN_W,
        props={
            "fill": col("surface/bg"),
            "layout": "vertical",
            "gap": GAP,
            "padding": PAD,
            "sizingH": "fixed",
            "sizingV": "hug",
        },
    )
    return [cmd_node(frame)]


def page_connect() -> list[dict]:
    local = card(
        "Cette machine",
        [
            row(
                [
                    row(
                        [
                            icon("Local", 20, "accent/primary"),
                            T("Cette machine", 16, 600, inline=True),
                        ],
                        gap=10,
                        main="min",
                        name="Identité",
                    ),
                    badge("LOCAL"),
                ],
                gap=10,
                main="spaceBetween",
                name="En-tête local",
            ),
            row([pill("ufw 0.36.2"), pill("Fail2Ban v1.1.1")], main="min", gap=8),
            button("Se connecter", full=True),
            T("Une fenêtre de mot de passe apparaîtra une seule fois pour la session.", 12, 400, "text/secondary"),
        ],
    )
    ssh = card(
        "À distance (SSH)",
        [
            row(
                [
                    row(
                        [
                            icon("SSH", 20, "accent/primary"),
                            T("À distance (SSH)", 16, 600, inline=True),
                        ],
                        gap=10,
                        main="min",
                        name="Identité",
                    ),
                    badge("SSH", fill="surface/field", color="text/secondary"),
                ],
                gap=10,
                main="spaceBetween",
                name="En-tête SSH",
            ),
            field("Hôte", "Adresse IP ou nom DNS"),
            row(
                [
                    field("Port", "22", width=80),
                    field("Utilisateur", "root, admin…"),
                ],
                gap=10,
                main="min",
            ),
            F(
                "Authentification",
                [
                    T("Authentification", 12, 600, "text/secondary"),
                    row(
                        [
                            button("Mot de passe", primary=True, width=170),
                            button("Clé privée", primary=False, width=170),
                        ],
                        gap=8,
                        main="min",
                    ),
                ],
                props={"layout": "vertical", "gap": 6, "sizingH": "fill", "sizingV": "hug"},
            ),
            field("Mot de passe", "••••••••"),
            button("Se connecter", primary=False),
            T("L'empreinte de la clé du serveur sera vérifiée à la première connexion.", 12, 400, "text/secondary"),
            T("⌄ Options de connexion", 12, 600, "accent/primary"),
        ],
    )
    return screen(
        "Connexion",
        "Choisissez la machine à administrer : cet ordinateur ou un hôte distant.",
        [
            local,
            ssh,
            T(
                "Les mots de passe ne sont jamais écrits sur le disque. En local, une seule "
                "authentification root est demandée par session (polkit).",
                11,
                400,
                "text/secondary",
            ),
        ],
        active="Connexion",
        status="Non connecté",
    )


def page_firewall() -> list[dict]:
    state = card(
        "État du pare-feu",
        [
            row(
                [
                    T("État du pare-feu", 16, 600, inline=True),
                    switch(True),
                    badge("Actif", fill="status/successSoft", color="status/success"),
                ],
                gap=10,
                main="min",
            ),
            row(
                [button("Arrêter", primary=False), button("Redémarrer", primary=False)],
                main="min",
                gap=8,
            ),
        ],
    )
    policies = card(
        "Politiques par défaut",
        title="Politiques par défaut",
        children=[
            kv("Entrée", "Refuser", "status/danger"),
            kv("Sortie", "Autoriser", "status/success"),
            kv("Routage", "Désactivée", "text/secondary"),
        ],
    )
    logging = card(
        "Journalisation",
        [kv("Niveau", "Complète")],
        title="Journalisation",
    )
    rules = card(
        "Règles",
        title="Règles",
        children=[
            field("Filtrer", "Port, adresse, commentaire…"),
            table(
                ["Action", "De", "Vers / Port", "Sens"],
                [56, 110, 90, 60],
                [
                    ["Autoriser", "anywhere", "22/tcp", "Entrée"],
                    ["Autoriser", "192.168.1.0/24", "8080/tcp", "Entrée"],
                    ["Refuser", "anywhere", "23/tcp", "Entrée"],
                ],
            ),
            row(
                [button("Ajouter", primary=True), button("Rapport", primary=False), button("Recharger", primary=False)],
                main="min",
                gap=8,
            ),
        ],
    )
    return screen(
        "Pare-feu",
        "État du pare-feu UFW, politiques par défaut et règles en vigueur.",
        [state, policies, logging, rules],
        active="Pare-feu",
        status="Pare-feu activé",
    )


def page_fail2ban() -> list[dict]:
    service = card(
        "Service Fail2Ban",
        title="Service Fail2Ban",
        children=[
            row(
                [
                    T("fail2ban", 16, 600),
                    badge("Actif", fill="status/successSoft", color="status/success"),
                ],
                gap=10,
                main="min",
            ),
            row(
                [button("Arrêter", primary=False), button("Redémarrer", primary=False), button("Journal", primary=False)],
                main="min",
                gap=8,
            ),
        ],
    )
    jails = card(
        "Prisons",
        title="Prisons",
        children=[
            table(
                ["Prison", "Bannies", "Échecs"],
                [150, 70, 70],
                [
                    ["sshd", "3", "12"],
                    ["dovecot", "1", "4"],
                    ["apache-auth", "0", "7"],
                ],
            ),
        ],
    )
    jail = card(
        "Prison « sshd »",
        title="Prison « sshd »",
        children=[
            kv("Échecs actuels", "2"),
            kv("Total", "12"),
            kv("maxretry", "5"),
            kv("Surveille", "/var/log/auth.log"),
            T("IP BANNIES", 11, 600, "text/secondary"),
            row([T("203.0.113.7", 12, 400, "text/primary", family=MONO_FONT), button("Débannir", primary=False)], main="spaceBetween"),
            row([T("198.51.100.23", 12, 400, "text/primary", family=MONO_FONT), button("Débannir", primary=False)], main="spaceBetween"),
            row(
                [field("Adresse IP à bannir", "203.0.113.0/24"), button("Bannir", primary=True)],
                main="spaceBetween",
                gap=8,
            ),
        ],
    )
    return screen(
        "Fail2Ban",
        "Service, prisons actives et adresses bannies, avec actions de bannissement.",
        [service, jails, jail],
        active="Fail2Ban",
        status="Fail2Ban actif · 4 bannies",
    )


def page_antivirus() -> list[dict]:
    def service_row(name: str) -> dict:
        return F(
            name,
            [
                row(
                    [
                        T(name, 13, 500, "text/primary", family=MONO_FONT, inline=True),
                        badge("Actif", fill="status/successSoft", color="status/success"),
                    ],
                    gap=8,
                    main="spaceBetween",
                ),
                row(
                    [button("Arrêter", primary=False), button("Redémarrer", primary=False)],
                    gap=6,
                    main="min",
                ),
            ],
            props={"layout": "vertical", "gap": 8, "sizingH": "fill", "sizingV": "hug"},
        )

    services = card(
        "Services ClamAV",
        [service_row("clamav-daemon"), service_row("clamav-freshclam")],
        title="Services ClamAV",
    )
    databases = card(
        "Bases de signatures",
        title="Bases de signatures",
        children=[
            kv("Moteur", "ClamAV 1.4.2"),
            kv("Signatures", "8 912 344"),
            kv("Date des bases", "24 déc. 2026"),
            button("Mettre à jour", full=True),
        ],
    )
    scan = card(
        "Analyse antivirus",
        title="Analyse antivirus",
        children=[
            field("Chemin à analyser", "/home/utilisateur/Téléchargements"),
            checkbox("Limiter l'analyse à 70 % du processeur"),
            T(
                "Scope systemd (CPUQuota=70 %) : l'analyse se fait alors en autonome, le démon "
                "analysant dans son propre service.",
                11,
                400,
                "text/secondary",
            ),
            button("Analyser", full=True),
            F(
                "Progression",
                [
                    R(10, 6, fill=col("border/default"), radius=3, name="Piste", sizingH="fill"),
                    R(10, 6, fill=col("accent/primary"), radius=3, name="Rempli", sizingH="fill"),
                ],
                props={"layout": "horizontal", "gap": 0, "sizingH": "fill", "sizingV": "fixed", "height": 6},
            ),
            T("Fichier en cours : /home/utilisateur/Téléchargements/archive.zip", 11, 400, "text/secondary"),
            T("1 204 fichiers analysés · 70 % du processeur", 11, 600, "text/primary"),
        ],
    )
    return screen(
        "Antivirus",
        "Gestion ClamAV : services, bases de signatures, analyses à la demande.",
        [services, databases, scan],
        active="Antivirus",
        status="ClamAV actif · bases à jour",
    )


def page_maintenance() -> list[dict]:
    diagnostic = card(
        "Diagnostic",
        title="Diagnostic",
        children=[
            kv("Cache APT", "128 Mo"),
            kv("Journaux", "42 Mo"),
            kv("Temporaires", "18 Mo"),
            kv("Disque", "31 % utilisé"),
            kv("Noyaux", "2 installés"),
        ],
    )
    routines = card(
        "Routines",
        title="Routines",
        children=[
            checkbox("Nettoyer le cache APT"),
            checkbox("Purger les journaux de plus de 14 jours"),
            checkbox("Vider les fichiers temporaires"),
            checkbox("Nettoyer la corbeille"),
            checkbox("Supprimer les anciens noyaux"),
            checkbox("Vérifier les paquets orphelins"),
            checkbox("Nettoyer Snap"),
            checkbox("Nettoyer Flatpak"),
        ],
    )
    retention = card(
        "Rétention des journaux",
        title="Rétention des journaux",
        children=[
            field("Conserver les journaux pendant", "14"),
            T("jours (journaux système et applications).", 12, 400, "text/secondary"),
        ],
    )
    run = card(
        "Exécution",
        title="Exécution",
        children=[
            button("Lancer l'entretien", full=True),
            T("Les routines cochées s'exécutent dans l'ordre, une par une, avec un rapport final.", 12, 400, "text/secondary"),
        ],
    )
    return screen(
        "Entretien",
        "Diagnostic, routines cochables, rétention et rapport.",
        [diagnostic, routines, retention, run],
        active="Entretien",
        status="Prêt",
    )


def page_journal() -> list[dict]:
    entries = [
        ("13:51:20", "ufw status verbose", "OK · code 0", "status/success"),
        ("13:51:20", "fail2ban-client status sshd", "OK · code 0", "status/success"),
        ("13:51:19", "systemctl is-active clamav-daemon", "OK · code 0", "status/success"),
        ("13:51:18", "apt-get -s autoremove", "ERR · code 100", "status/danger"),
        ("13:51:18", "journalctl -p err -n 20 --no-pager", "OK · code 0", "status/success"),
    ]
    rows = []
    for time, command, result, color in entries:
        rows.append(
            F(
                f"Entrée {command}",
                [
                    T(command, 11, 400, "text/primary", family=MONO_FONT, maxLines=1, textAutoResize="truncate"),
                    row(
                        [
                            T(time, 10, 400, "text/secondary", family=MONO_FONT, inline=True),
                            T(result, 10, 600, color, inline=True),
                        ],
                        gap=8,
                        main="spaceBetween",
                    ),
                ],
                props={"layout": "vertical", "gap": 2, "sizingH": "fill", "sizingV": "hug"},
            )
        )
    log = card(
        "Journal",
        title="Journal",
        children=[
            row(
                [
                    badge("Tout", fill="accent/soft", color="accent/primary"),
                    badge("Erreurs", fill="surface/field", color="text/secondary"),
                    badge("Pare-feu", fill="surface/field", color="text/secondary"),
                    badge("Fail2Ban", fill="surface/field", color="text/secondary"),
                ],
                main="min",
                gap=6,
            ),
            *rows,
            row(
                [
                    T("5 entrées (plafonné à 200)", 11, 400, "text/secondary"),
                    row([button("Copier", primary=False), button("Tout effacer", primary=False)], main="max", gap=6),
                ],
                main="spaceBetween",
            ),
        ],
    )
    return screen(
        "Journal",
        "Chaque commande passée au système, avec son résultat. Rien ne s'exécute en silence.",
        [log],
        active="Journal",
        status="Session locale · 5 entrées",
    )


def page_settings() -> list[dict]:
    appearance = card(
        "Apparence",
        title="Apparence",
        children=[
            kv("Langue", "Français"),
            kv("Thème", "Système"),
            kv("Taille du texte", "100 %"),
            checkbox("Notifications de succès (4 s)"),
        ],
    )
    refresh = card(
        "Actualisation automatique",
        title="Actualisation automatique",
        children=[
            checkbox("Actualiser l'état périodiquement"),
            kv("Intervalle", "5 s"),
            T("Une actualisation silencieuse n'interrompt jamais la saisie.", 12, 400, "text/secondary"),
        ],
    )
    files = card(
        "Fichiers",
        title="Fichiers",
        children=[
            T("Profils SSH, thème, empreintes connues — aucun mot de passe.", 12, 400, "text/secondary"),
            button("Ouvrir le dossier", primary=False),
        ],
    )
    about = card(
        "À propos",
        title="À propos",
        children=[
            T("Bastion v0.4.2", 14, 600),
            T(
                "Interface de gestion UFW, Fail2Ban et ClamAV (local et SSH).",
                12,
                400,
                "text/secondary",
            ),
            T(
                "En local, un assistant root minimal est démarré via polkit une fois par session : "
                "liste blanche stricte, socket UNIX réservée à votre utilisateur, arrêt automatique "
                "après inactivité.",
                11,
                400,
                "text/secondary",
            ),
        ],
    )
    return screen(
        "Paramètres",
        "Apparence, actualisation automatique et emplacement des fichiers.",
        [appearance, refresh, files, about],
        active="Paramètres",
        status="Prêt",
    )


PAGES = [
    ("Design system", page_design_system),
    ("Connexion", page_connect),
    ("Pare-feu", page_firewall),
    ("Fail2Ban", page_fail2ban),
    ("Antivirus", page_antivirus),
    ("Entretien", page_maintenance),
    ("Journal", page_journal),
    ("Paramètres", page_settings),
]


def build_script() -> list[dict]:
    script: list[dict] = [
        {"command": "page.rename", "params": {"name": "Design system"}},
    ]
    script.extend(variable_commands())
    for name, builder in PAGES:
        if name == "Design system":
            script.extend(builder())
        else:
            script.extend(builder())
    return script


def find_cli() -> Path:
    env = os.environ.get("FIGCRAFT_CLI")
    if env:
        return Path(env)
    on_path = shutil.which("figcraft-cli")
    if on_path:
        return Path(on_path)
    app = Path.home() / "Applications" / "FigCraft"
    if not app.exists():
        sys.exit("figcraft-cli introuvable : définissez FIGCRAFT_CLI ou installez FigCraft.")
    # Extraction temporaire, supprimée dès que le chemin n'est plus nécessaire :
    # le CLI est utilisé par les appels de `main()`, on le copie donc ailleurs.
    tmp = Path(tempfile.mkdtemp(prefix="figcraft-cli-"))
    subprocess.run([str(app), "--appimage-extract"], cwd=tmp, check=True, capture_output=True)
    cli = tmp / "squashfs-root" / "usr" / "bin" / "figcraft-cli"
    if not cli.exists():
        shutil.rmtree(tmp, ignore_errors=True)
        sys.exit(f"figcraft-cli absent de l'AppImage extraite : {tmp}")
    # Le CLI copié vit dans le cache utilisateur (réutilisé aux launches suivants).
    cache_dir = Path.home() / ".cache" / "figcraft-cli"
    cache_dir.mkdir(parents=True, exist_ok=True)
    cache = cache_dir / "figcraft-cli"
    shutil.copy2(cli, cache)
    shutil.rmtree(tmp, ignore_errors=True)
    return cache


def main() -> int:
    cli = find_cli()
    script = build_script()
    script_file = HERE / "build-script.json"
    script_file.write_text(json.dumps(script, ensure_ascii=False, indent=1))

    print(f"── {len(script)} commandes → {OUT_FILE.name}")
    run = subprocess.run(
        [str(cli), "run", str(script_file), "--out", str(OUT_FILE)],
        capture_output=True,
        text=True,
    )
    if run.returncode != 0:
        print(run.stdout[-2000:])
        print(run.stderr[-2000:], file=sys.stderr)
        return run.returncode

    RENDERS.mkdir(exist_ok=True)
    SVG.mkdir(exist_ok=True)
    for name, _ in PAGES:
        slug = (
            name.lower()
            .replace(" ", "-")
            .replace("é", "e")
            .replace("è", "e")
            .replace("ê", "e")
            .replace("à", "a")
        )
        target = RENDERS / f"{slug}.png"
        r = subprocess.run(
            [str(cli), "render", str(OUT_FILE), "--page", name, "-o", str(target), "--scale", "2"],
            capture_output=True,
            text=True,
        )
        if r.returncode != 0:
            print(f"échec du rendu {name} : {r.stderr[-500:]}", file=sys.stderr)
        else:
            print(f"  rendu {target.relative_to(REPO)}")
        # Export vectoriel de la page (un SVG par écran, nommé d'après la frame).
        r = subprocess.run(
            [str(cli), "export", str(OUT_FILE), "-o", str(SVG), "--format", "svg", "--page", name],
            capture_output=True,
            text=True,
        )
        if r.returncode != 0:
            print(f"échec de l'export SVG {name} : {r.stderr[-500:]}", file=sys.stderr)
        else:
            # Le nom de fichier vient de la frame : on le normalise (ascii, minuscule).
            produced = SVG / f"{name}.svg"
            if produced.exists():
                produced.rename(SVG / f"{slug}.svg")
    return 0


if __name__ == "__main__":
    sys.exit(main())
