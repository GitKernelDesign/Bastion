#!/usr/bin/env python3
"""Génère UI/bastion-ui.figcraft : la maquette FigCraft de toute l'interface Bastion 0.4.3.

Chaque écran est dessiné **deux fois**, aux tailles de fenêtre de référence de
l'application :

- **large**   : 1040 × 820 (fenêtre par défaut), barre latérale 224 px, titre 21 px
  avec sous-titre, barre d'état 26 px ;
- **compact** : 620 × 900 (taille des captures de `screenshots/`), navigation basse
  62 px + barre d'état 26 px, titre 19 px, sans sous-titre.

Les grilles et les seuils responsive sont ceux de `components.rs` / `ui/mod.rs` :
ils sont recalculés à chaque génération à partir de la largeur disponible, de sorte
qu'on peut régénérer la maquette pour une autre taille de fenêtre :

    python3 UI/generate.py --wide 1400x1000 --compact 390x844

Prérequis : FigCraft 0.21+ (CLI `figcraft-cli` fourni avec l'application).

Usage :
    python3 UI/generate.py
    FIGCRAFT_CLI=/chemin/vers/figcraft-cli python3 UI/generate.py
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

import bastion_ui as ui
from bastion_ui import *  # noqa: F401,F403 — bibliothèque de maquette (palette, composants, coquille)

HERE = Path(__file__).resolve().parent
REPO = HERE.parent
OUT_FILE = HERE / "bastion-ui.figcraft"
RENDERS = HERE / "renders"
SVG = HERE / "svg"

SUBTITLES = {
    "Connexion": "Choisissez la machine à administrer : cet ordinateur ou un hôte distant.",
    "Pare-feu": "État du pare-feu UFW, politiques par défaut et règles en vigueur.",
    "Fail2Ban": "Service, prisons actives et adresses bannies, avec actions de bannissement.",
    "Antivirus": "Gestion ClamAV : services, bases de signatures, analyses à la demande",
    "Entretien": "Nettoyage de routine d'un Linux Debian : mesurer, nettoyer, mesurer.",
    "Journal": "Chaque commande passée au système, avec son résultat. Rien ne s'exécute en silence.",
    "Paramètres": "Apparence, actualisation automatique et emplacement des fichiers.",
}


# ── Petits assemblages réutilisés ────────────────────────────────────────────
def icon_title(icon_name, title, badge_text=None, title_size=16):
    tile = F("Tuile icône", [icon(icon_name, 20, "accent/primary")], w=38, h=38,
             layout="horizontal", main="center", cross="center", fill="accent/soft",
             radius=11, sizingH="fixed", sizingV="fixed")
    left = row([tile, T(title, title_size, "semibold", "text/primary", inline=True)],
               gap=12, main="min", sizingH="hug")
    if badge_text:
        return row([left, badge(badge_text, "neutral")], gap=8, main="spaceBetween")
    return left


def fixed_width(node, width):
    node["width"] = width
    node["props"]["sizingH"] = "fixed"
    return node


def slider() -> dict:
    fill = F("Rempli", [], w=24, h=4, fill="accent/primary", radius=2,
             sizingH="fixed", sizingV="fixed")
    track = F("Piste", [], h=4, fill="border/default", radius=2,
              sizingH="fill", sizingV="fixed")
    knob = R(18, 18, fill="surface/card", stroke="border/strong", radius=9,
             name="Curseur", x=15, y=1, absolute=True)
    return F("Curseur", [fill, track, knob], h=20, layout="horizontal", gap=0,
             cross="center", sizingH="fill", sizingV="fixed")


def value_box(text, width=90) -> dict:
    return F(f"Valeur {text}", [T(text, BODY, "regular", "text/primary", inline=True)],
             w=width, h=BTN_H, layout="horizontal", main="center", cross="center",
             fill="surface/card", stroke="border/default", radius=R_INPUT,
             sizingH="fixed", sizingV="fixed")


def gauge(fraction, width, color) -> dict:
    return F("Jauge", [R(width, 10, fill="border/default", radius=5),
                       R(width * fraction, 10, fill=color, radius=5)],
             w=width, h=10, fill="none", sizingH="fixed", sizingV="fixed")


def kv_row(pairs, widths, gap=10):
    """Ligne clé/valeur : libellés SMALL secondaire, valeurs monospace."""
    kids = []
    for (label, value), w in zip(pairs, widths):
        kids.append(cell(label, w[0], SMALL, "regular", "text/secondary"))
        kids.append(cell(value, w[1], MONO_SIZE, "mono_medium", "text/primary"))
    return row(kids, gap=gap, main="min", cross="center")


# ── Connexion ────────────────────────────────────────────────────────────────
def local_card() -> dict:
    return card("Carte Cette machine", stack([
        icon_title("COMPUTER", "Cette machine", "LOCAL"),
        row([tool_pill("ufw", "0.36.2"), tool_pill("Fail2Ban", "v1.1.1")],
            gap=8, main="min", sizingH="hug"),
        button("Se connecter", "primary", icon_name="POWER", full=True),
        T("Une fenêtre de mot de passe apparaîtra une seule fois pour la session.",
          SMALL, "regular", "text/secondary"),
    ], M))


def ssh_card() -> dict:
    return card("Carte À distance (SSH)", stack([
        icon_title("TERMINAL_SSH", "À distance (SSH)", "SSH"),
        field("Hôte", placeholder="Adresse IP ou nom DNS"),
        row([field("Port", value="22", width=92),
             field("Utilisateur", placeholder="root, admin…")],
            gap=8, main="min", cross="min"),
        T("Authentification", SMALL, "medium", "text/secondary", inline=True),
        segmented(["Mot de passe", "Clé privée"], 0, full=True),
        password_field("Mot de passe"),
        button("Se connecter", "primary", icon_name="LOGIN", full=True, disabled=True),
        T("L'empreinte de la clé du serveur sera vérifiée à la première connexion.",
          SMALL, "regular", "text/secondary"),
        link("Options de connexion", "EXPAND_MORE"),
    ], M))


def page_connect(compact, avail):
    blocks = [tile_grid([local_card(), ssh_card()], avail, 340),
              T("Les mots de passe ne sont jamais écrits sur le disque. En local, une seule "
                "authentification root est demandée par session (polkit). En SSH, l'empreinte "
                "de la clé du serveur est vérifiée à la première connexion.",
                SMALL, "regular", "text/secondary")]
    return blocks


# ── Pare-feu ─────────────────────────────────────────────────────────────────
RULE_ROWS = [
    ("1", "Autoriser", "Anywhere", "443/tcp", "Entrée", "HTTPS", "IPv4"),
    ("2", "Autoriser", "Anywhere", "22/tcp", "Entrée", "SSH", "IPv4"),
    ("3", "Autoriser", "192.168.1.0/24", "8000:8010/tcp", "Entrée", "Lab", "IPv4"),
    ("4", "Bloquer", "203.0.113.42", "Anywhere", "Entrée", "—", "IPv4"),
    ("5", "Rejeter", "198.51.100.7", "Anywhere", "Entrée", "—", "IPv4"),
    ("6", "Limiter", "Anywhere", "25/tcp", "Sortie", "SMTP", "IPv6"),
    ("7", "Autoriser", "Anywhere", "Anywhere", "Routage", "—", "IPv4"),
]
ACTION_TONE = {"Autoriser": "success", "Bloquer": "danger",
               "Rejeter": "warning", "Limiter": "accent"}


def rules_table(card_inner):
    wide = card_inner >= 640
    if wide:
        headers = ["#", "Action", "De", "Vers / Port", "Sens", "Commentaire", "IP"]
        widths = [24, 84, 110, 140, 56, 140, 48]
    else:
        headers = ["#", "Action", "Vers / Port", "Sens"]
        widths = [24, 84, 200, 60]
    rows = []
    for number, action, source, target, direction, comment, ip in RULE_ROWS:
        values = [number, badge(action, ACTION_TONE[action])]
        if wide:
            values.append(source)
        values += [target, direction]
        if wide:
            values += [comment, badge(ip, "accent" if ip == "IPv6" else "neutral")]
        rows.append(values)
    return table(headers, widths, rows, gap=10, row_h=38, right_width=30,
                 right_icon="DELETE", zebra=True, name="Tableau des règles")


def page_firewall(compact, avail):
    inner = avail - 32
    status_card = card("Carte État du pare-feu", [
        row([row([status_dot(9, "success"),
                  T("Actif", 16, "semibold", "text/primary", inline=True)],
                 gap=8, main="min", sizingH="hug"), switch(True)],
            gap=12, main="spaceBetween", cross="center"),
        vspace(4),
        T("Service UFW · active", SMALL, "regular", "text/secondary", inline=True),
        vspace(M), hline(), vspace(M),
        row([button("Rapport", "ghost", icon_name="TERMINAL"),
             button("Recharger", "ghost", icon_name="RESTART"),
             button("Réinitialiser…", "quiet")],
            gap=8, main="min", sizingH="hug"),
    ], title="État du pare-feu", actions=card_actions(
        icon_button("REFRESH"), T("il y a 4 s", MICRO, "regular", "text/secondary", inline=True),
        T("ufw 0.36.2", MICRO, "mono", "text/secondary", inline=True)))

    tiles = tile_grid([
        stat_tile(7, "Règles", "RULE", "accent"),
        stat_tile(5, "Autorisations", "VERIFIED_USER", "success"),
        stat_tile(1, "Blocages", "BLOCK", "danger"),
    ], avail, 150)

    def policy(label, selected):
        return labeled_control(label, segmented(["Autoriser", "Refuser", "Rejeter"], selected),
                               inner, threshold=300)

    policies = [policy("Entrée", 1), policy("Sortie", 0), policy("Routage", 1)]
    journalisation = labeled_control("Journalisation", combobox("Faible", 220),
                                     inner, threshold=300)
    if avail >= 760:
        col_w = (inner - M) / 2
        left = F("Politiques", stack(policies, M), layout="vertical", gap=0,
                 sizingH="fixed", sizingV="hug")
        fixed_width(left, col_w)
        right = F("Journalisation", [journalisation], layout="vertical", gap=0,
                  sizingH="fixed", sizingV="hug")
        fixed_width(right, col_w)
        policy_body = [row([left, right], gap=M, main="min", cross="min")]
    else:
        policy_body = stack(policies, M) + [vspace(M), hline(), vspace(M), journalisation]
    policies_card = card("Carte Politiques par défaut", policy_body + [
        vspace(S),
        T("Rejeter = refuse avec notification à l'émetteur ; Refuser = silencieux.",
          SMALL, "regular", "text/secondary"),
    ], title="Politiques par défaut")

    rules_card = card("Carte Règles", [
        row([search_field("Filtrer (port, adresse, commentaire…)"),
             T("il y a 4 s", MICRO, "regular", "text/secondary", inline=True)],
            gap=8, main="min", cross="center"),
        vspace(S),
        rules_table(inner),
        vspace(S),
        T("Le badge « v6 » signale la déclinaison IPv6 d'une règle.",
          SMALL, "regular", "text/secondary"),
    ], title="Règles (7)", actions=card_actions(
        button("Ajouter une règle", "primary", icon_name="ADD"), icon_button("REFRESH")))

    return [status_card, tiles, policies_card, rules_card,
            link("Détails techniques", "EXPAND_MORE")]


# ── Fail2Ban ─────────────────────────────────────────────────────────────────
JAILS = [("sshd", 3, 42), ("nginx-http-auth", 2, 12), ("postfix-sasl", 0, 0)]
BANNED_IPS = ["203.0.113.42", "198.51.100.7", "192.0.2.199"]


def jails_table(width):
    name_w = max(90.0, width - 154)
    headers = [cell("Prison", name_w, MICRO, "medium", "text/secondary"),
               cell("Bannies", 50, MICRO, "medium", "text/secondary", align="right"),
               cell("Échecs", 50, MICRO, "medium", "text/secondary", align="right")]
    kids = [F("En-tête", headers + [hspace(),
                                    F("Chevron", [], w=14, h=1, fill="none",
                                      sizingH="fixed", sizingV="fixed")],
              h=18, layout="horizontal", gap=8, padding=[0, 4, 0, 4], cross="center",
              sizingH="fill", sizingV="fixed"),
            vspace(2), hline(), vspace(2)]
    for i, (name, banned, failed) in enumerate(JAILS):
        selected = i == 0
        name_cell = cell(name, name_w, LABEL, "mono_medium",
                         "accent/primary" if selected else "text/primary")
        banned_cell = cell(str(banned), 50, MONO_SIZE, "mono",
                           "status/danger" if banned > 0 else "text/secondary", align="right")
        failed_cell = cell(str(failed), 50, MONO_SIZE, "mono", "status/warning", align="right")
        kids.append(F(f"Prison {name}",
                      [name_cell, banned_cell, failed_cell, hspace(),
                       icon("CHEVRON_RIGHT", 14, "text/secondary")],
                      h=38, layout="horizontal", gap=8, padding=[0, 4, 0, 4],
                      cross="center", fill="accent/soft" if selected else "none",
                      radius=8 if selected else 0, sizingH="fill", sizingV="fixed"))
        if i + 1 < len(JAILS):
            kids.append(vspace(5))
    return F("Tableau des prisons", kids, layout="vertical", gap=0,
             sizingH="fill", sizingV="hug")


def prisons_card(width) -> dict:
    return card("Carte Prisons", [
        search_field("Filtrer les prisons"),
        vspace(S),
        jails_table(width - 32),
    ], title="Prisons (3)", actions=card_actions(icon_button("REFRESH")))


def jail_detail_card(width) -> dict:
    inner = width - 32
    kv_widths = [(110, 60), (90, 80)]
    params = F("Paramètres", [
        kv_row([("Échecs actuels :", "42"), ("Total :", "1284")], kv_widths),
        vspace(7),
        kv_row([("maxretry :", "5"), ("bantime", "1h")], kv_widths),
        vspace(7),
        kv_row([("findtime", "10m"), ("", "")], kv_widths),
    ], layout="vertical", gap=0, sizingH="fill", sizingV="hug")
    ban_field = field("", placeholder="Adresse IP à bannir", width=260, mono=True)
    return card("Carte Prison sshd", [
        params,
        vspace(2),
        row([T("Surveille :", SMALL, "regular", "text/secondary", inline=True),
             T("/var/log/auth.log", MONO_SIZE, "mono", "text/primary", inline=True)],
            gap=8, main="min", cross="center", sizingH="hug"),
        vspace(M), hline(), vspace(M),
        row([ban_field, button("Bannir", "primary", icon_name="BAN", disabled=True)],
            gap=10, main="min", cross="center", sizingH="hug"),
        vspace(M),
        row([section_label("IP BANNIES (3)"), hspace(), icon_button("COPY", size=26, glyph=14)],
            gap=8, main="min", cross="center"),
        vspace(XS),
        *stack([row([T(ip, MONO_SIZE, "mono", "text/primary", inline=True), hspace(),
                     icon_button("RESTORE", size=24, glyph=12)],
                    gap=8, main="min", cross="center", h=30, sizingV="fixed")
                for ip in BANNED_IPS], gap=4),
    ], title="Prison « sshd »", actions=card_actions(
        icon_button("REFRESH"), icon_button("SYNC"),
        T("il y a 6 s", MICRO, "regular", "text/secondary", inline=True)))


def page_fail2ban(compact, avail):
    tiles = tile_grid([
        stat_tile(3, "prisons", "SHIELD", "accent"),
        stat_tile(5, "bannies", "BAN", "danger"),
        stat_tile(54, "Échecs", "TIMER", "warning"),
    ], avail, 150)
    service_card = card("Carte Service Fail2Ban", [
        row([status_dot(8, "success"),
             T("Service", BODY, "medium", "text/primary", inline=True),
             badge("active", "success")], gap=8, main="min", sizingH="hug"),
        vspace(S),
        row([button("Redémarrer", "ghost", icon_name="RESTART"),
             button("Arrêter", "ghost"),
             button("Recharger", "soft", icon_name="SYNC"),
             F("Espace", [], w=10, h=1, fill="none", sizingH="fixed", sizingV="fixed"),
             T("Toutes les IP", SMALL, "medium", "accent/primary", inline=True),
             T("Journal", SMALL, "medium", "accent/primary", inline=True)],
            gap=8, main="min", sizingH="hug"),
    ], title="Service Fail2Ban",
        actions=card_actions(T("il y a 4 s", MICRO, "regular", "text/secondary", inline=True)))
    policy_card = card("Carte Politique recommandée", [
        T("Réglages Fail2Ban pensés pour un ordinateur à usage quotidien.",
          SMALL, "regular", "text/secondary"),
        vspace(S),
        row([icon("CHECK", 14, "text/secondary"),
             T("4 essais ratés en 10 minutes suffisent à bannir · Bannissement d'une heure, "
               "doublé à chaque récidive jusqu'à une semaine · Prison sshd activée · la machine "
               "elle-même n'est jamais bannie", SMALL, "regular", "text/primary")],
            gap=6, main="min", cross="min"),
        vspace(S),
        T("En vigueur : bannissement 10 min · fenêtre 10 min · 5 essais",
          MICRO, "regular", "text/secondary"),
        vspace(M),
        button("Appliquer", "primary"),
    ], title="Politique recommandée", actions=card_actions(
        T("il y a 9 s", MICRO, "regular", "text/secondary", inline=True),
        badge("Réglages d'origine du système", "warning")))
    if avail >= 760:
        left_w = max(avail * 0.4 - 6, 260)
        right_w = avail - left_w - M
        prisons_detail = row([fixed_width(prisons_card(left_w), left_w),
                              fixed_width(jail_detail_card(right_w), right_w)],
                             gap=M, main="min", cross="min")
    else:
        prisons_detail = F("Prisons et détail", stack(
            [prisons_card(avail), jail_detail_card(avail)], M),
            layout="vertical", gap=0, sizingH="fill", sizingV="hug")
    return [tiles, service_card, policy_card, prisons_detail]


# ── Antivirus ────────────────────────────────────────────────────────────────
def clam_service_row(name, since) -> dict:
    return F(f"Service {name}", [
        row([status_dot(8, "success"),
             T(name, LABEL, "mono_medium", "text/primary", inline=True),
             badge("active", "success"),
             T(since, MICRO, "regular", "text/secondary", inline=True)],
            gap=8, main="min", sizingH="hug"),
        vspace(XS),
        row([button("Redémarrer", "ghost"), button("Arrêter", "ghost")],
            gap=8, main="min", sizingH="hug"),
    ], layout="vertical", gap=0, sizingH="fill", sizingV="hug")


def services_card() -> dict:
    return card("Carte Services ClamAV", [
        clam_service_row("clamav-daemon", "il y a 4 s"),
        vspace(M), hline(), vspace(M),
        clam_service_row("clamav-freshclam", "il y a 9 s"),
    ], title="Services ClamAV", actions=card_actions(icon_button("REFRESH")))


def bases_card(narrow) -> dict:
    body = []
    if narrow:
        body += [button("Mettre à jour", "primary", icon_name="UPDATE"), vspace(S)]
    body += [
        F("Bases", stack([
            row([cell("Moteur", 110, SMALL, "regular", "text/secondary"),
                 T("ClamAV 1.4.3", MONO_SIZE, "mono", "text/primary", inline=True)],
                gap=10, main="min", cross="center", sizingH="hug"),
            row([cell("Signatures", 110, SMALL, "regular", "text/secondary"),
                 T("2 861 247", MONO_SIZE, "mono_medium", "text/primary", inline=True)],
                gap=10, main="min", cross="center", sizingH="hug"),
            row([cell("Date des bases", 110, SMALL, "regular", "text/secondary"),
                 T("12 déc. 2025", MONO_SIZE, "mono", "text/primary", inline=True)],
                gap=10, main="min", cross="center", sizingH="hug"),
        ], 8), layout="vertical", gap=0, sizingH="fill", sizingV="hug"),
        vspace(M), hline(), vspace(M),
        row([button("Journal clamd", "quiet", icon_name="ARTICLE"),
             button("Journal freshclam", "quiet", icon_name="ARTICLE")],
            gap=8, main="min", sizingH="hug"),
    ]
    actions = [T("il y a 9 s", MICRO, "regular", "text/secondary", inline=True),
               icon_button("REFRESH")]
    if not narrow:
        actions.append(button("Mettre à jour", "primary", icon_name="UPDATE"))
    return card("Carte Bases de signatures", body, title="Bases de signatures",
                actions=card_actions(*actions))


def page_antivirus(compact, avail):
    cols = max(1, min(2, int((avail + 8) // 368)))  # tile_grid(min_tile_w=360, 2 cartes)
    card_w = avail if cols == 1 else (avail - 8) / 2
    narrow = card_w < 560
    services_bases = tile_grid([services_card(), bases_card(narrow)], avail, 360)
    inner = avail - 32
    field_w = max(inner - 330, 160) if inner >= 560 else max(inner - 8, 160)
    scan_card = card("Carte Analyse antivirus", [
        T("Chemin à analyser", SMALL, "medium", "text/secondary", inline=True),
        vspace(6),
        row([field("", placeholder="Chemin absolu, ex. /home/moi/Téléchargements",
                   width=field_w, mono=True),
             button("Parcourir…", "soft", icon_name="FOLDER"),
             button("Analyser", "primary", icon_name="SEARCH", width=150)],
            gap=8, main="min", cross="center", sizingH="hug"),
        vspace(S),
        T("Via le démon ClamAV quand il est actif (rapide), sinon autonome. Lecture seule : "
          "aucun fichier n'est modifié ni supprimé.", SMALL, "regular", "text/secondary"),
        vspace(XS),
        checkbox_row("Limiter l'analyse à 70 % du processeur", checked=True),
        vspace(XS),
        T("Scope systemd (CPUQuota=70 %) : l'analyse se fait alors en autonome, le démon "
          "analysant dans son propre service. Exige les droits root sur la cible ; clamscan "
          "n'utilise qu'un cœur.", SMALL, "regular", "text/secondary"),
        vspace(M),
        F("Dernière analyse", [
            row([icon("CHECK_CIRCLE", 16, "status/success"),
                 T("Dernière analyse", SMALL, "medium", "text/primary", inline=True),
                 T("Aucune menace détectée", SMALL, "regular", "text/primary", inline=True),
                 hspace(),
                 T("il y a 2 min", MICRO, "regular", "text/secondary", inline=True)],
                gap=8, main="min", cross="center"),
        ], layout="vertical", gap=0, padding=12, fill="surface/field", radius=10,
            sizingH="fill", sizingV="hug"),
    ], title="Analyse antivirus")
    return [services_bases, scan_card]


# ── Entretien ────────────────────────────────────────────────────────────────
ROUTINES = [
    ("SYSTÈME ET PAQUETS", [
        ("Cache des paquets", "812,4 Mo", True, None),
        ("Paquets orphelins", "3 paquets", True, None),
        ("Anciens noyaux", "2 noyaux", True, "noyau en cours : 6.12.0-1"),
    ]),
    ("JOURNAUX ET FICHIERS TEMPORAIRES", [
        ("Journaux systemd", "1,2 Go", True, "retention"),
        ("Fichiers temporaires", "240,1 Mo", True, None),
    ]),
    ("PAQUETS UNIVERSELS ET CONTENEURS", [
        ("Révisions Snap", "2 révisions", True, "révisions désactivées : 1, 3"),
        ("Flatpak", "absent", False, None),
        ("Docker", "présent", False, None),
    ]),
    ("SESSION UTILISATEUR", [
        ("Corbeille", "128,5 Mo", True, None),
        ("Caches utilisateur", "654,2 Mo", True, None),
    ]),
]


def routine_block(label, value, checked, note) -> list:
    kids = [checkbox_row(label, value=value, checked=checked)]
    if note == "retention":
        note_row = row([T("Conserver", MICRO, "medium", "text/secondary", inline=True),
                        chip("7 j", True), chip("14 j"), chip("30 j")],
                       gap=6, main="min", cross="center", sizingH="hug")
        kids += [vspace(4), F("Rétention indentée", [note_row], layout="vertical", gap=0,
                              padding=[0, 0, 0, 38], sizingH="fill", sizingV="hug")]
    elif note:
        kids += [vspace(4), F("Note indentée",
                              [T(note, MICRO, "regular", "text/secondary", inline=True)],
                              layout="vertical", gap=0,
                              padding=[0, 0, 0, 38], sizingH="fill", sizingV="hug")]
    return kids


def page_maintenance(compact, avail):
    inner = avail - 32
    family_blocks = []
    for section, routines in ROUTINES:
        family_blocks += [section_label(section), vspace(6)]
        for label, value, checked, note in routines:
            family_blocks += routine_block(label, value, checked, note) + [vspace(4)]
        family_blocks += [vspace(10)]
    effect_rows = [
        ["Cache APT", "812,4 Mo", "120,1 Mo", "− 692,3 Mo"],
        ["Journaux", "1,2 Go", "180,0 Mo", "− 1,0 Go"],
        ["Temporaires", "240,1 Mo", "90,0 Mo", "− 150,1 Mo"],
        ["Espace libre", "42,3 Go", "44,1 Go", "+ 1,8 Go"],
        ["Corbeille", "128,5 Mo", "0 o", "− 128,5 Mo"],
        ["Caches", "654,2 Mo", "200,0 Mo", "− 454,2 Mo"],
    ]
    return [card("Carte Éléments à nettoyer", [
        T("Chaque routine, sa mesure et ce qu'elle supprime. Décochez ce que vous voulez "
          "garder : les protections restent appliquées.", SMALL, "regular", "text/secondary"),
        vspace(S),
        T("Occupation du disque · 42,3 Go libres sur 256,0 Go",
          SMALL, "regular", "text/secondary", inline=True),
        vspace(4),
        gauge(0.835, inner, "status/warning"),
        vspace(XS),
        row([icon("DELETE_SWEEP", 15, "text/secondary"),
             T("Récupérable", SMALL, "regular", "text/secondary", inline=True),
             T("1,8 Go", BODY, "semibold", "accent/primary", inline=True)],
            gap=8, main="min", cross="center", sizingH="hug"),
        vspace(M), hline(), vspace(M),
        *family_blocks,
        row([chip("Tout cocher", True), chip("Recommandée")], gap=6, main="min", sizingH="hug"),
        vspace(6),
        T("8 sur 10 sélectionnés", SMALL, "regular", "text/secondary", inline=True),
        vspace(S),
        button("Nettoyer la sélection", "primary", icon_name="DELETE_SWEEP"),
        vspace(M), hline(), vspace(M),
        row([icon("CHECK_CIRCLE", 13, "status/success"),
             T("Séquence terminée", SMALL, "regular", "status/success", inline=True),
             T("10/10", MICRO, "mono", "text/secondary", inline=True)],
            gap=6, main="min", cross="center", sizingH="hug"),
        vspace(M), hline(), vspace(M),
        T("Effet du nettoyage", LABEL, "semibold", "text/primary", inline=True),
        vspace(4),
        T("Comparaison de deux diagnostics : ce qui a réellement été libéré.",
          SMALL, "regular", "text/secondary"),
        vspace(S),
        row([T("Espace récupéré", SMALL, "regular", "text/secondary", inline=True),
             T("1,8 Go", LABEL, "mono_medium", "status/success", inline=True)],
            gap=8, main="min", cross="center", sizingH="hug"),
        vspace(8),
        table(["", "Avant", "Après", "Écart"], [140, 110, 110, 110], effect_rows,
              gap=10, row_h=30, right_width=0, name="Tableau avant/après"),
    ], title="Éléments à nettoyer", actions=card_actions(
        T("il y a 4 s", MICRO, "regular", "text/secondary", inline=True),
        button("Diagnostic", "primary", icon_name="REFRESH")))]


# ── Journal ──────────────────────────────────────────────────────────────────
JOURNAL_ROWS = [
    ("10:40:23", True, "systemctl is-active ufw", "code 0"),
    ("10:39:46", True, "ufw status verbose", "code 0"),
    ("10:38:02", True, "fail2ban-client status sshd", "code 0"),
    ("10:36:57", False, "fail2ban-client status", "Unable to contact the server"),
    ("10:35:41", True, "journalctl -u fail2ban -n 20 --no-pager", "code 0"),
    ("10:34:18", True, "ufw allow 443/tcp", "code 0"),
    ("10:32:55", True, "journalctl -k -n 20", "code 0"),
    ("10:31:12", True, "apt-get -s autoremove", "code 0"),
    ("10:29:40", True, "ufw deny 8080/tcp", "code 0"),
    ("10:28:03", False, "clamscan --version", "ERROR: Can't connect to clamdscan"),
]


def journal_table(card_inner):
    detail = card_inner >= 660
    status_w = 28  # la colonne icône doit laisser passer l'en-tête « État »
    if detail:
        detail_w = min(280.0, max(150.0, card_inner * 0.24))
        widths = [62, status_w, card_inner - detail_w - 152 - status_w, detail_w]
        headers = ["Heure", "État", "Commande", "Détail"]
    else:
        widths = [62, status_w, card_inner - 134 - status_w]
        headers = ["Heure", "État", "Commande"]
    rows = []
    for time, ok, command, detail_text in JOURNAL_ROWS:
        values = [cell(time, widths[0], MONO_SIZE, "mono", "text/secondary"),
                  icon("CHECK_CIRCLE" if ok else "ERROR", 15,
                       "status/success" if ok else "status/danger")]
        values.append(cell(command, widths[2], MONO_SIZE, "mono", "text/primary"))
        if detail:
            values.append(cell(detail_text, widths[3], MICRO, "mono",
                               "text/secondary" if ok else "status/danger"))
        rows.append(values)
    return table(headers, widths, rows, gap=10, row_h=28, right_width=24,
                 right_icon="COPY", name="Tableau du journal")


def page_journal(compact, avail):
    inner = avail - 32
    chips = [chip("Tout  10", True), chip("Erreurs  2"), chip("Pare-feu  4"),
             chip("Fail2Ban  3")]
    if inner >= 620:
        filters = row(chips + [hspace(),
                               button("Copier la vue", "ghost", icon_name="COPY"),
                               icon_button("DELETE")],
                      gap=8, main="min", cross="center")
    else:
        filters = F("Filtres et actions", [
            row(chips[:3], gap=6, main="min", sizingH="hug"),
            vspace(S),
            row([chips[3]], gap=6, main="min", sizingH="hug"),
            vspace(S),
            row([button("Copier la vue", "ghost", icon_name="COPY"),
                 button("Tout effacer", "quiet", icon_name="DELETE"), hspace(),
                 T("10 entrées (plafonné à 500)", SMALL, "regular",
                   "text/secondary", inline=True)],
                gap=8, main="min", cross="center"),
        ], layout="vertical", gap=0, sizingH="fill", sizingV="hug")
    return [card("Carte Journal", [filters, vspace(M), journal_table(inner)])]


# ── Paramètres ───────────────────────────────────────────────────────────────
def appearance_card(inner) -> dict:
    return card("Carte Apparence", [
        labeled_control("Langue", combobox("Français", 240), inner),
        vspace(M),
        labeled_control("Thème", segmented(["Système", "Clair", "Sombre"], 1), inner),
        vspace(M),
        labeled_control("Taille du texte", segmented(["A−", "A", "A+"], 1), inner),
        vspace(M), hline(), vspace(M),
        switch_row("Notifications de succès (4 s)", True),
    ], title="Apparence")


def refresh_card(inner) -> dict:
    interval = labeled_control(
        "Intervalle",
        row([slider(), value_box("5.0 s")], gap=8, main="min", cross="center"),
        inner, threshold=320)
    return card("Carte Actualisation automatique", [
        switch_row("Actualiser l'état périodiquement", False,
                   "Une actualisation silencieuse n'interrompt jamais la saisie."),
        vspace(M),
        interval,
        vspace(M), hline(), vspace(M),
        section_label("Raccourcis clavier"),
        vspace(6),
        T("Ctrl+1…7 : écrans · Ctrl+R : actualiser · Ctrl+N : règle",
          SMALL, "regular", "text/secondary"),
    ], title="Actualisation automatique")


def files_card(inner) -> dict:
    return card("Carte Données et sécurité", [
        T("Fichiers", SMALL, "regular", "text/secondary", inline=True),
        vspace(6),
        field("", value="/home/benjamin/.config/bastion", mono=True),
        vspace(M),
        row([button("Ouvrir le dossier", "soft", icon_name="FOLDER_OPEN"),
             button("Oublier les clés de serveur", "quiet", icon_name="DELETE")],
            gap=8, main="min", sizingH="hug"),
        vspace(M),
        T("2 empreinte(s) mémorisée(s)", MICRO, "regular", "text/secondary", inline=True),
        vspace(XS),
        T("Profils SSH, thème, empreintes connues — aucun mot de passe.",
          SMALL, "regular", "text/secondary"),
    ], title="Données et sécurité")


def about_card() -> dict:
    return card("Carte À propos", [
        row([logo_tile(36),
             F("Nom", [T("Bastion", 15, "semibold", "text/primary", inline=True), vspace(2),
                        T(f"v{VERSION}", MICRO, "regular", "text/secondary", inline=True)],
               layout="vertical", gap=0, sizingH="hug", sizingV="hug"),
             hspace(), badge("Licence GPL-3.0", "neutral")],
            gap=10, main="min", cross="center"),
        vspace(M),
        T(f"Bastion v{VERSION} / interface de gestion UFW, Fail2Ban et ClamAV (local et SSH).",
          SMALL, "regular", "text/primary"),
        vspace(S),
        T("En local, un assistant root minimal est démarré via polkit une fois par session : "
          "liste blanche stricte (ufw, fail2ban-client, systemctl, journalctl — unités "
          "fail2ban/ufw uniquement), socket UNIX réservée à votre utilisateur, arrêt "
          "automatique après inactivité.", SMALL, "regular", "text/secondary"),
    ], title="À propos")


def page_settings(compact, avail):
    card_w = (avail - 8) / 2
    inner = card_w - 32 if card_w < avail else avail - 32
    # Dans une grille à deux colonnes, chaque carte a sa propre largeur disponible.
    if int((avail + 8) // 348) >= 2:
        inner = card_w - 32
    else:
        inner = avail - 32
    return [tile_grid([appearance_card(inner), refresh_card(inner),
                       files_card(inner), about_card()], avail, 340)]


# ── Design system ────────────────────────────────────────────────────────────
def page_design_system(compact, avail):
    type_rows = [
        ("DISPLAY 21 / 19", T("Pare-feu", DISPLAY_WIDE, "semibold", inline=True)),
        ("TITLE 14,5", T("Service Fail2Ban", TITLE, "semibold", inline=True)),
        ("BODY 14", T("Texte courant de l'interface", BODY, inline=True)),
        ("LABEL 13 Medium", T("Bouton standard", LABEL, "medium", inline=True)),
        ("SMALL 12", T("Note secondaire", SMALL, "regular", "text/secondary", inline=True)),
        ("MICRO 11", T("LIBELLÉ DE TABLEAU", MICRO, "medium", "text/secondary", inline=True)),
        ("MONO 12,5", T("ufw allow 443/tcp", MONO_SIZE, "mono", inline=True)),
    ]
    typo = card("Typographie", [
        F("Échelle", stack([
            row([cell(name, 140, MICRO, "medium", "text/secondary"), sample],
                gap=12, main="min", cross="center", sizingH="fill")
            for name, sample in type_rows
        ], gap=10), layout="vertical", gap=0, sizingH="fill", sizingV="hug"),
        vspace(M),
        T("IBM Plex Sans (Regular, Medium, SemiBold, Bold) · IBM Plex Mono "
          "(Regular, Medium) · Material Icons — polices embarquées par l'application.",
          SMALL, "regular", "text/secondary"),
    ], title="Typographie")

    swatches = []
    for name, key in [("Fond", "bg"), ("Chrome", "chrome"), ("Carte", "card"),
                      ("Champ", "field"), ("Bordure", "border"), ("Texte", "text"),
                      ("Secondaire", "textSecondary"), ("Accent", "accent"),
                      ("Succès", "success"), ("Avertissement", "warning"),
                      ("Danger", "danger"), ("Ligne alternate", "rowAlt")]:
        swatches.append(F(f"Nuance {name}", [
            R(40, 40, fill=col(f"surface/{key}") if key in
              ("bg", "chrome", "card", "field", "rowAlt") else col(
                  {"border": "border/default", "text": "text/primary",
                   "textSecondary": "text/secondary", "accent": "accent/primary",
                   "success": "status/success", "warning": "status/warning",
                   "danger": "status/danger"}[key]),
              radius=8, stroke="border/default"),
            T(name, MICRO, "medium", "text/primary", inline=True),
            T(LIGHT[key], MICRO, "mono", "text/secondary", inline=True),
        ], layout="vertical", gap=4, sizingH="hug", sizingV="hug"))
    palette = card("Palette (mode Light)", [
        F("Nuancier", swatches, layout="grid", gridColumns=6,
          columnTracks=["1fr"] * 6, columnGap=12, rowGap=12,
          sizingH="fill", sizingV="hug"),
        vspace(M),
        T("Les variables de la collection « Bastion » existent aussi en mode Dark ; "
          "les variantes *Soft sont des fondus à 12 % (clair) et 20 % (sombre).",
          SMALL, "regular", "text/secondary"),
    ], title="Palette")

    components = card("Composants", [
        row([button("Principal", "primary", icon_name="CHECK"),
             button("Ghost", "ghost", icon_name="RESTART"),
             button("Soft", "soft"), button("Quiet", "quiet"),
             button("Désactivé", "primary", disabled=True)],
            gap=8, main="min", sizingH="hug"),
        vspace(M),
        row([badge("active", "success"), badge("warning", "warning"),
             badge("LOCAL", "neutral"), chip("Tout  10", True), chip("Erreurs  2")],
            gap=8, main="min", sizingH="hug"),
        vspace(M),
        segmented(["Mot de passe", "Clé privée"], 0),
        vspace(M),
        row([switch(True), T("Interrupteur", SMALL, "regular", "text/secondary", inline=True)],
            gap=8, main="min", cross="center", sizingH="hug"),
        vspace(M),
        checkbox_row("Limiter l'analyse à 70 % du processeur", checked=True),
        vspace(M),
        field("Hôte", placeholder="Adresse IP ou nom DNS", width=320),
    ], title="Composants")

    windows = card("Fenêtres et points de rupture", [
        T("Fenêtre par défaut : 1040 × 820 · minimum : 360 × 480 · largeur maximale : 1400 px. "
          "Les pages d'écrans larges utilisent 1040 × 820, les pages compactes 620 × 900 ; "
          "cette page de référence utilise 1040 × 1400 pour tout montrer.",
          SMALL, "regular", "text/primary"),
        vspace(S),
        T("Compact (< 720 px) : navigation basse 62 px + barre d'état 26 px, marges 14/12 px, "
          "titre 19 px, pas de sous-titre.", SMALL, "regular", "text/secondary"),
        vspace(XS),
        T("Large (≥ 720 px) : barre latérale 224 px + barre d'état 26 px, marges 24/18 px, "
          "titre 21 px + sous-titre 12 px.", SMALL, "regular", "text/secondary"),
        vspace(M),
        section_label("Grilles responsive"),
        vspace(6),
        T("Connexion : 2 tuiles min 340 px · Paramètres : 4 tuiles min 340 px · chiffres clés : "
          "3 tuiles min 150 px · Antivirus : 2 cartes min 360 px · gouttières 8 px / 12 px.",
          SMALL, "regular", "text/secondary"),
        vspace(XS),
        T("Seuils : prisons/détail 760 px · politiques 760 px · filtres du journal 620 px · "
          "colonne Détail 660 px · tableau des règles étroit 640 px · familles Entretien 820 px.",
          SMALL, "regular", "text/secondary"),
    ], title="Fenêtres")
    return [typo, palette, components, windows]


# ── Assemblage du document ───────────────────────────────────────────────────
SCREENS = [
    ("Connexion", page_connect),
    ("Pare-feu", page_firewall),
    ("Fail2Ban", page_fail2ban),
    ("Antivirus", page_antivirus),
    ("Entretien", page_maintenance),
    ("Journal", page_journal),
    ("Paramètres", page_settings),
]


ACCENTS = {"é": "e", "è": "e", "ê": "e", "л": "a", "à": "a", "â": "a", "ä": "a",
           "ù": "u", "û": "u", "ü": "u", "ç": "c", "ô": "o", "ö": "o",
           "î": "i", "ï": "i"}


def slug(name: str) -> str:
    out = "".join(ACCENTS.get(c, c) for c in name.lower())
    return "".join(c if c.isalnum() else "-" for c in out).strip("-")


def build_script(wide, compact) -> list[dict]:
    wide_w, wide_h = wide
    compact_w, compact_h = compact
    script: list[dict] = [{"command": "page.rename", "params": {"name": "Design system"}}]
    script.extend(variable_commands())

    def add_page(page_name, frame):
        script.append({"command": "page.add", "params": {"name": page_name}})
        script.append(cmd_node(frame))

    # La première page porte déjà le nom « Design system ».
    ui.CURRENT_PAGE = "Design system"
    frame = screen("Design system", "Typographie, palette, composants et points de rupture.",
                   page_design_system(False, wide_w - SIDEBAR_W - 48), "Paramètres",
                   False, wide_w, 1400, frame_name="Design system")
    script.append(cmd_node(frame))
    for name, builder in SCREENS:
        for variant, (w, h), is_compact in (("large", wide, False),
                                            ("compact", compact, True)):
            page_name = f"{name} {variant}"
            ui.CURRENT_PAGE = page_name
            avail = (w - SIDEBAR_W - 48) if not is_compact else (w - 28)
            blocks = builder(is_compact, avail)
            frame = screen(name, SUBTITLES[name], blocks, name, is_compact, w, h,
                           frame_name=page_name)
            add_page(page_name, frame)
    return script


def run_steps(cli, steps, in_file, out_file=None, in_place=False):
    """Exécute des commandes de lecture/écriture sur le document et retourne les résultats."""
    with tempfile.NamedTemporaryFile("w", suffix=".json", delete=False,
                                     encoding="utf-8") as handle:
        json.dump(steps, handle, ensure_ascii=False)
        script_path = handle.name
    cmd = [str(cli), "run", script_path, "--in", str(in_file)]
    if out_file:
        cmd += ["--out", str(out_file)]
    if in_place:
        cmd += ["--in-place"]
    run = subprocess.run(cmd, capture_output=True, text=True)
    os.unlink(script_path)
    if run.returncode != 0:
        print(run.stdout[-2000:])
        print(run.stderr[-2000:], file=sys.stderr)
        return None
    results = []
    for line in run.stdout.splitlines():
        line = line.strip()
        if line:
            try:
                results.append(json.loads(line))
            except json.JSONDecodeError:
                pass
    return results


def align_grids(cli, pages):
    """Égalise les hauteurs des cartes d'une même rangée de grille.

    Les hauteurs sont celles calculées par FigCraft (sizingV hug) ; les cartes
    plus courtes que la plus haute de leur rangée passent en hauteur fixe.
    """
    groups = [g for g in ui.GRID_REGISTRY
              if g["page"] in pages and g["cols"] > 1 and len(g["names"]) > 1]
    if not groups:
        return

    steps, refs = [], []
    for gi, group in enumerate(groups):
        steps.append({"command": "page.select",
                      "params": {"index": pages.index(group["page"])}})
        for ci, name in enumerate(group["names"]):
            steps.append({"command": "node.find", "params": {"name": name}})
            refs.append((gi, ci))
    results = run_steps(cli, steps, OUT_FILE)
    if results is None:
        return
    ids, iterator = {}, iter(refs)
    for result in results:
        payload = result.get("result") or {}
        if "ids" in payload:
            try:
                gi, ci = next(iterator)
            except StopIteration:
                break
            ids[(gi, ci)] = payload["ids"]

    steps, get_refs = [], []
    for (gi, ci), id_list in ids.items():
        if len(id_list) != 1:
            continue
        steps.append({"command": "page.select",
                      "params": {"index": pages.index(groups[gi]["page"])}})
        steps.append({"command": "node.get",
                      "params": {"id": id_list[0], "depth": 0, "fields": ["height"]}})
        get_refs.append((gi, ci))
    if not get_refs:
        return
    results = run_steps(cli, steps, OUT_FILE)
    if results is None:
        return
    heights, iterator = {}, iter(get_refs)
    for result in results:
        payload = result.get("result") or {}
        if "height" in payload:
            try:
                gi, ci = next(iterator)
            except StopIteration:
                break
            heights[(gi, ci)] = float(payload["height"])

    steps, changed = [], 0
    for gi, group in enumerate(groups):
        cols, names = group["cols"], group["names"]
        steps.append({"command": "page.select",
                      "params": {"index": pages.index(group["page"])}})
        for start in range(0, len(names), cols):
            row_refs = [(gi, ci) for ci in range(start, min(start + cols, len(names)))]
            row_heights = [heights.get(ref) for ref in row_refs]
            if any(h is None for h in row_heights):
                continue
            target = max(row_heights)
            for ref, height in zip(row_refs, row_heights):
                if height < target - 0.5 and len(ids.get(ref, [])) == 1:
                    steps.append({"command": "node.set", "params": {
                        "id": ids[ref][0], "height": target, "sizingV": "fixed"}})
                    changed += 1
    if not changed:
        return
    if run_steps(cli, steps, OUT_FILE, out_file=OUT_FILE, in_place=True) is not None:
        print(f"  {changed} cartes alignées sur la plus haute de leur rangée")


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
    tmp = Path(tempfile.mkdtemp(prefix="figcraft-cli-"))
    subprocess.run([str(app), "--appimage-extract"], cwd=tmp, check=True, capture_output=True)
    cli = tmp / "squashfs-root" / "usr" / "bin" / "figcraft-cli"
    if not cli.exists():
        shutil.rmtree(tmp, ignore_errors=True)
        sys.exit(f"figcraft-cli absent de l'AppImage extraite : {tmp}")
    cache_dir = Path.home() / ".cache" / "figcraft-cli"
    cache_dir.mkdir(parents=True, exist_ok=True)
    cache = cache_dir / "figcraft-cli"
    shutil.copy2(cli, cache)
    shutil.rmtree(tmp, ignore_errors=True)
    return cache


def parse_size(text: str):
    w, h = text.lower().split("x")
    return int(w), int(h)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--wide", default="1040x820", help="taille de la variante large")
    parser.add_argument("--compact", default="620x900", help="taille de la variante compacte")
    args = parser.parse_args()
    wide, compact = parse_size(args.wide), parse_size(args.compact)

    cli = find_cli()
    script = build_script(wide, compact)
    script_file = HERE / "build-script.json"
    script_file.write_text(json.dumps(script, ensure_ascii=False, indent=1))

    pages = ["Design system"] + [f"{name} {variant}" for name, _ in SCREENS
                                 for variant in ("large", "compact")]
    print(f"── {len(script)} commandes, {len(pages)} pages → {OUT_FILE.name}")
    run = subprocess.run([str(cli), "run", str(script_file), "--out", str(OUT_FILE)],
                         capture_output=True, text=True)
    if run.returncode != 0:
        print(run.stdout[-3000:])
        print(run.stderr[-3000:], file=sys.stderr)
        return run.returncode

    align_grids(cli, pages)

    RENDERS.mkdir(exist_ok=True)
    SVG.mkdir(exist_ok=True)
    for page in pages:
        target = RENDERS / f"{slug(page)}.png"
        r = subprocess.run([str(cli), "render", str(OUT_FILE), "--page", page,
                            "-o", str(target), "--scale", "2"],
                           capture_output=True, text=True)
        if r.returncode != 0:
            print(f"échec du rendu {page} : {r.stderr[-500:]}", file=sys.stderr)
        else:
            print(f"  rendu {target.relative_to(REPO)}")
        r = subprocess.run([str(cli), "export", str(OUT_FILE), "-o", str(SVG),
                            "--format", "svg", "--page", page],
                           capture_output=True, text=True)
        if r.returncode != 0:
            print(f"échec de l'export SVG {page} : {r.stderr[-500:]}", file=sys.stderr)
        else:
            produced = SVG / f"{page}.svg"
            if produced.exists():
                produced.rename(SVG / f"{slug(page)}.svg")
    return 0


if __name__ == "__main__":
    sys.exit(main())
