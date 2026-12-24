//! Mise en page globale : coquille responsive mobile-first.
//!
//! Fenêtre étroite (< `COMPACT_MAX_WIDTH`) : barre supérieure + contenu en
//! une colonne + navigation en bas d'écran (usage tactile/compact).
//! Fenêtre large : barre latérale, barre supérieure, barre d'état.
//!
//! La coquille porte l'identité (logo, cible, session) et laisse chaque écran
//! se concentrer sur son contenu : titre et sous-titre fixes en haut du
//! contenu, puis une zone qui défile.

pub mod clamav;
pub mod connect;
pub mod fail2ban;
pub mod firewall;
pub mod journal;
pub mod maintenance;
pub mod settings;

use crate::app::{ConnPhase, GuiApp, Screen};
use crate::components;
use crate::icons;
use crate::theme::{space, text, Palette};
use egui::{Align, Color32, CornerRadius, FontId, Layout, Margin, RichText, Sense, Stroke, StrokeKind};

/// Hauteur de la barre supérieure.
/// Hauteur de la barre d'état.
const STATUS_H: f32 = 26.0;
/// Hauteur de la navigation basse (mode compact).
const BOTTOM_NAV_H: f32 = 62.0;
/// Largeur de la barre latérale (mode large).
const SIDEBAR_W: f32 = 224.0;

/// Bandeau « service absent » avec bouton d'installation, commun aux trois
/// écrans qui dépendent d'un paquet (pare-feu, Fail2Ban, antivirus).
///
/// Retourne `true` quand le service manque sur la cible : l'écran s'arrête
/// alors sur ce bandeau, ses cartes n'ayant aucun sens sans l'outil.
pub fn install_banner(
    app: &mut GuiApp,
    ui: &mut egui::Ui,
    p: &Palette,
    service: bastion_core::install::Service,
) -> bool {
    if !app.tools.missing(service) {
        return false;
    }
    let title = app.tr.svc_missing_title(crate::app::service_label(service));
    install_banner_with(app, ui, p, service, &title, app.tr.svc_missing_body);
    true
}

/// Bandeau d'installation avec un texte propre à la pièce manquante : le
/// bouton et son déroulé (roue, confirmation) sont ceux de
/// [`install_banner`]. Utilisé quand le service est présent mais qu'un
/// composant facultatif manque (client du démon ClamAV, par exemple).
pub fn install_banner_with(
    app: &mut GuiApp,
    ui: &mut egui::Ui,
    p: &Palette,
    service: bastion_core::install::Service,
    title: &str,
    body: &str,
) {
    let t = app.tr;
    let running = app
        .install
        .map(|(s, at)| (crate::app::service_label(s), at.elapsed().as_secs()));
    let mut clicked = false;
    components::banner(
        ui,
        p,
        p.warning,
        icons::DOWNLOAD,
        title,
        body,
        |ui| {
            ui.add_space(10.0);
            match running {
                Some((running_label, secs)) => {
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new().size(14.0).color(p.accent));
                        ui.label(
                            RichText::new(format!(
                                "{}  {secs} s",
                                t.svc_install_running(running_label)
                            ))
                            .size(text::SMALL)
                            .color(p.text_secondary),
                        );
                    });
                }
                None => {
                    let btn = format!("{}  {}", icons::DOWNLOAD, t.svc_install_btn);
                    if components::primary_button(ui, p, &btn).clicked() {
                        clicked = true;
                    }
                }
            }
        },
    );
    if clicked {
        app.install_request(service);
    }
}

/// Marge basse à réserver aux notifications pour ne rien recouvrir.
pub fn toast_inset(compact: bool) -> f32 {
    if compact {
        BOTTOM_NAV_H + STATUS_H + 10.0
    } else {
        STATUS_H + 10.0
    }
}

/// Rendu complet d'une frame.
pub fn render(app: &mut GuiApp, ui: &mut egui::Ui, p: &Palette) {
    // Mobile-first : la disposition se décide à chaque frame selon la
    // largeur réelle de la fenêtre.
    let compact = components::is_compact(ui.ctx().input(|i| i.viewport_rect().width()));

    if compact {
        // La navigation basse est appelée en premier : le premier panneau
        // déclaré en bas occupe le bord inférieur, la barre d'état passe
        // juste au-dessus.
        bottom_nav(app, ui, p);
        statusbar(app, ui, p, compact);
    } else {
        statusbar(app, ui, p, compact);
        sidebar(app, ui, p);
    }

    egui::CentralPanel::default_margins()
        .frame(
            egui::Frame::NONE
                .fill(p.bg)
                .inner_margin(Margin {
                    left: if compact { 14 } else { 24 },
                    right: if compact { 14 } else { 24 },
                    top: if compact { 12 } else { 18 },
                    bottom: 0,
                }),
        )
        .show(ui, |ui| {
            header(app, ui, p, compact);
            egui::ScrollArea::vertical()
                .id_salt(("page", app.screen as u8))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add_space(2.0);
                    match app.screen {
                        Screen::Connect => connect::render(app, ui, p),
                        Screen::Firewall => firewall::render(app, ui, p),
                        Screen::Fail2Ban => fail2ban::render(app, ui, p),
                        Screen::Antivirus => clamav::render(app, ui, p),
                        Screen::Maintenance => maintenance::render(app, ui, p),
                        Screen::Journal => journal::render(app, ui, p),
                        Screen::Settings => settings::render(app, ui, p),
                    }
                    ui.add_space(space::L);
                });
        });
}

/// Titre et sous-titre de l'écran courant. L'écran Entretien possède ses
/// propres chaînes (bloc [`crate::i18n::MaintTr`]).
pub fn screen_titles(app: &GuiApp, screen: Screen) -> (&'static str, &'static str) {
    let t = app.tr;
    let m = app.maint_tr;
    match screen {
        Screen::Connect => (t.nav_connect, t.connect_subtitle),
        Screen::Firewall => (t.nav_firewall, t.fw_subtitle),
        Screen::Fail2Ban => (t.nav_fail2ban, t.f2b_subtitle),
        Screen::Antivirus => (t.nav_clamav, t.clam_subtitle),
        Screen::Maintenance => (m.nav_maint, m.subtitle),
        Screen::Journal => (t.nav_journal, t.journal_subtitle),
        Screen::Settings => (t.nav_settings, t.settings_subtitle),
    }
}

/// Écrans de navigation (partagés entre la barre latérale et la barre basse).
pub fn nav_entries(app: &GuiApp) -> [(Screen, &'static str, &'static str); 7] {
    let t = app.tr;
    [
        (Screen::Connect, icons::LOGIN, t.nav_connect),
        (Screen::Firewall, icons::SECURITY, t.nav_firewall),
        (Screen::Fail2Ban, icons::RULE, t.nav_fail2ban),
        (Screen::Antivirus, icons::GPP_GOOD, t.nav_clamav),
        (Screen::Maintenance, icons::CLEANING, app.maint_tr.nav_maint),
        (Screen::Journal, icons::HISTORY, t.nav_journal),
        (Screen::Settings, icons::SETTINGS, t.nav_settings),
    ]
}

/// Compteur affiché à droite d'une entrée de navigation (0 = aucun).
fn nav_badge(app: &GuiApp, screen: Screen) -> Option<String> {
    match screen {
        Screen::Firewall => {
            let n = app.firewall.rules.len();
            (n > 0).then(|| n.to_string())
        }
        Screen::Fail2Ban => {
            let banned: u64 = app
                .f2b
                .jail_infos
                .values()
                .map(|(i, _)| i.currently_banned.unwrap_or(0))
                .sum();
            (banned > 0).then(|| banned.to_string())
        }
        _ => None,
    }
}

// ─── Titre d'écran ───────────────────────────────────────────────────────────
fn header(app: &mut GuiApp, ui: &mut egui::Ui, p: &Palette, compact: bool) {
    let (title, sub) = screen_titles(app, app.screen);
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                RichText::new(title)
                    .size(if compact { 19.0 } else { text::DISPLAY })
                    .color(p.on_bg)
                    .family(egui::FontFamily::Name("SemiBold".into())),
            );
            if !compact {
                ui.label(
                    RichText::new(sub)
                        .size(text::SMALL)
                        .color(p.on_bg_secondary),
                );
            }
        });
    });
    ui.add_space(space::S);
}

// ─── Barre latérale ──────────────────────────────────────────────────────────
fn sidebar(app: &mut GuiApp, ui: &mut egui::Ui, p: &Palette) {
    let t = app.tr;
    egui::Panel::left("nav")
        .exact_size(SIDEBAR_W)
        .frame(
            egui::Frame::NONE
                .fill(p.bg_alt)
                .inner_margin(Margin {
                    left: 12,
                    right: 12,
                    top: 16,
                    bottom: 12,
                }),
        )
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::Image::new(&app.logo).max_size(egui::vec2(32.0, 32.0)));
                ui.add_space(2.0);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Bastion")
                            .size(17.0)
                            .family(egui::FontFamily::Name("SemiBold".into())),
                    );
                    ui.label(
                        RichText::new(t.app_tagline)
                            .size(text::MICRO)
                            .color(p.text_secondary),
                    );
                });
            });
            ui.add_space(space::L);

            let entries = nav_entries(app);
            let badges = nav_badges(app);
            components::section(ui, p, t.nav_section_admin);
            ui.add_space(4.0);
            nav_list_badged(ui, p, &entries[..5], &mut app.screen, &badges[..5]);
            ui.add_space(space::M);
            components::section(ui, p, t.nav_section_follow);
            ui.add_space(4.0);
            nav_list_badged(ui, p, &entries[5..6], &mut app.screen, &badges[5..6]);

            // Réglages ancrés au-dessus du pied de barre.
            ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                ui.add_space(2.0);
                session_footer(app, ui, p);
                ui.add_space(space::S);
                components::hairline(ui, p);
                ui.add_space(space::S);
                nav_list_badged(ui, p, &entries[6..], &mut app.screen, &badges[6..]);
            });
        });
}

fn session_footer(app: &mut GuiApp, ui: &mut egui::Ui, p: &Palette) {
    let t = app.tr;
    let (col, txt) = match app.phase {
        ConnPhase::Connected => (p.success, app.conn_desc.clone()),
        ConnPhase::Connecting => (p.warning, t.status_connecting.to_string()),
        ConnPhase::Disconnected => (p.text_secondary, t.status_disconnected.to_string()),
    };
    ui.horizontal(|ui| {
        components::status_dot(ui, col, 7.0);
        ui.label(
            RichText::new(components::ellipsize(&txt, 24))
                .size(text::MICRO)
                .color(p.text_secondary),
        )
        .on_hover_text(txt);
    });
    ui.label(
        RichText::new(concat!("Bastion v", env!("CARGO_PKG_VERSION")))
            .size(10.0)
            .color(p.text_secondary),
    );
}

/// Compteurs des sept destinations, dans l'ordre de `nav_entries`.
fn nav_badges(app: &GuiApp) -> [Option<String>; 7] {
    [
        nav_badge(app, Screen::Connect),
        nav_badge(app, Screen::Firewall),
        nav_badge(app, Screen::Fail2Ban),
        nav_badge(app, Screen::Antivirus),
        nav_badge(app, Screen::Maintenance),
        nav_badge(app, Screen::Journal),
        nav_badge(app, Screen::Settings),
    ]
}

fn nav_list_badged(
    ui: &mut egui::Ui,
    p: &Palette,
    entries: &[(Screen, &str, &str)],
    current: &mut Screen,
    badges: &[Option<String>],
) {
    ui.spacing_mut().item_spacing = egui::vec2(8.0, 2.0);
    for (i, (screen, icon, label)) in entries.iter().enumerate() {
        let badge = badges.get(i).and_then(|b| b.as_deref());
        nav_item(ui, p, *screen, icon, label, current, badge);
    }
}

fn nav_item(
    ui: &mut egui::Ui,
    p: &Palette,
    screen: Screen,
    icon: &str,
    label: &str,
    current: &mut Screen,
    badge: Option<&str>,
) -> egui::Rect {
    let selected = *current == screen;
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 36.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, label));
    let fill = if selected {
        p.soft(p.accent)
    } else if resp.hovered() {
        p.card_hover
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(9),
        fill,
        Stroke::NONE,
        StrokeKind::Inside,
    );
    // Indicateur vertical de l'écran actif.
    if selected {
        let ind = egui::Rect::from_min_size(
            egui::pos2(rect.left() + 3.0, rect.center().y - 8.0),
            egui::vec2(3.0, 16.0),
        );
        ui.painter()
            .rect_filled(ind, CornerRadius::same(2), p.accent);
    }
    let fg = if selected { p.accent } else { p.text_secondary };
    let icon_g = ui.painter().layout_no_wrap(
        icon.to_string(),
        FontId::new(18.0, egui::FontFamily::Name("Icon".into())),
        fg,
    );
    let txt_g = ui.painter().layout_no_wrap(
        label.to_string(),
        FontId::new(13.5, egui::FontFamily::Name("Medium".into())),
        if selected { p.text } else { p.text_secondary },
    );
    let y = rect.center().y;
    let x = rect.left() + 14.0;
    ui.painter()
        .galley(egui::pos2(x, y - icon_g.size().y * 0.5), icon_g.clone(), fg);
    ui.painter().galley(
        egui::pos2(x + icon_g.size().x + 10.0, y - txt_g.size().y * 0.5),
        txt_g,
        if selected { p.text } else { p.text_secondary },
    );
    if let Some(b) = badge {
        let font = FontId::new(10.0, egui::FontFamily::Name("Medium".into()));
        let g = ui.painter().layout_no_wrap(b.to_string(), font, fg);
        let bw = (g.size().x + 12.0).max(20.0);
        let brect = egui::Rect::from_min_size(
            egui::pos2(rect.right() - bw - 8.0, rect.center().y - 9.0),
            egui::vec2(bw, 18.0),
        );
        ui.painter().rect_filled(
            brect,
            CornerRadius::same(9),
            if selected { p.card } else { p.card_hover },
        );
        ui.painter()
            .galley(brect.center() - g.size() * 0.5, g, fg);
    }
    if resp.clicked() {
        *current = screen;
    }
    rect
}

// ─── Barre d'état ────────────────────────────────────────────────────────────
fn statusbar(app: &mut GuiApp, ui: &mut egui::Ui, p: &Palette, compact: bool) {
    let t = app.tr;
    let pending = app.pending.len();
    let pad = if compact { 12 } else { 20 };
    egui::Panel::bottom("statusbar")
        .exact_size(STATUS_H)
        .frame(egui::Frame::NONE.fill(p.bg_alt).inner_margin(Margin {
            left: pad,
            right: pad,
            top: 4,
            bottom: 4,
        }))
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                if pending > 0 {
                    ui.add(egui::Spinner::new().size(10.0));
                    ui.label(
                        RichText::new(t.ops_pending(pending))
                            .size(text::MICRO)
                            .color(p.text_secondary),
                    );
                } else if !app.status_msg.is_empty() {
                    let take = if compact { 52 } else { 120 };
                    let msg = components::ellipsize(&app.status_msg, take);
                    ui.label(
                        RichText::new(msg)
                            .size(text::MICRO)
                            .color(p.text_secondary),
                    )
                    .on_hover_text(&app.status_msg);
                } else {
                    ui.label(
                        RichText::new(t.status_ready)
                            .size(text::MICRO)
                            .color(p.text_secondary),
                    );
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if app.phase == ConnPhase::Connected {
                        let on = app.cfg.auto_refresh;
                        let col = if on { p.success } else { p.text_secondary };
                        let txt = if on {
                            format!("{} · {} s", t.topbar_auto, app.cfg.refresh_secs)
                        } else {
                            t.topbar_auto.to_string()
                        };
                        ui.label(RichText::new(txt).size(10.0).color(col))
                            .on_hover_text(format!("{}\n{}", t.tooltip_auto, t.shortcut_hint));
                    }
                });
            });
        });
}

// ─── Navigation basse (mode compact) ────────────────────────────────────────
/// Barre de navigation basse d'écran (icône + libellé), visible en fenêtre
/// étroite à la place de la barre latérale.
fn bottom_nav(app: &mut GuiApp, ui: &mut egui::Ui, p: &Palette) {
    let entries = nav_entries(app);
    egui::Panel::bottom("bottomnav")
        .exact_size(BOTTOM_NAV_H)
        .frame(egui::Frame::NONE.fill(p.bg_alt).inner_margin(Margin {
            left: 6,
            right: 6,
            top: 5,
            bottom: 5,
        }))
        .show(ui, |ui| {
            bottom_nav_list(ui, p, &entries, &mut app.screen);
        });
}

/// Liste de navigation basse (extraite pour être testée).
/// Chaque item reçoit une largeur égale et entière : 1/n-ième de l'écran.
pub fn bottom_nav_list(
    ui: &mut egui::Ui,
    p: &Palette,
    entries: &[(Screen, &str, &str)],
    current: &mut Screen,
) -> Vec<egui::Rect> {
    let n = entries.len().max(1);
    let item_w = (ui.available_width() / n as f32).max(44.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
        entries
            .iter()
            .map(|(screen, icon, label)| {
                bottom_nav_item(ui, p, *screen, icon, label, current, item_w)
            })
            .collect::<Vec<egui::Rect>>()
    })
    .inner
}

fn bottom_nav_item(
    ui: &mut egui::Ui,
    p: &Palette,
    screen: Screen,
    icon: &str,
    label: &str,
    current: &mut Screen,
    item_w: f32,
) -> egui::Rect {
    let selected = *current == screen;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(item_w, 52.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, selected, label));
    let fill = if selected {
        p.soft(p.accent)
    } else if resp.hovered() {
        p.card_hover
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect(
        rect.shrink2(egui::vec2(2.0, 0.0)),
        CornerRadius::same(10),
        fill,
        Stroke::NONE,
        StrokeKind::Inside,
    );
    let fg = if selected { p.accent } else { p.text_secondary };
    let painter = ui.painter().with_clip_rect(rect.shrink2(egui::vec2(2.0, 0.0)));
    let icon_g = painter.layout_no_wrap(
        icon.to_string(),
        FontId::new(20.0, egui::FontFamily::Name("Icon".into())),
        fg,
    );
    // Libellé réduit à la largeur de l'item (les traductions sont longues).
    let max_chars = ((item_w - 6.0) / 5.4).max(3.0) as usize;
    let label = components::ellipsize(label, max_chars);
    let label_g = painter.layout_no_wrap(
        label,
        FontId::new(10.0, egui::FontFamily::Name("Medium".into())),
        fg,
    );
    painter.galley(
        egui::pos2(rect.center().x - icon_g.size().x * 0.5, rect.top() + 7.0),
        icon_g,
        fg,
    );
    painter.galley(
        egui::pos2(
            rect.center().x - label_g.size().x * 0.5,
            rect.bottom() - label_g.size().y - 7.0,
        ),
        label_g,
        fg,
    );
    if resp.clicked() {
        *current = screen;
    }
    rect
}

/// Liste de navigation verticale (extraite pour être testable).
#[cfg(test)]
fn nav_list(
    ui: &mut egui::Ui,
    p: &Palette,
    entries: &[(Screen, &str, &str)],
    current: &mut Screen,
) -> Vec<egui::Rect> {
    ui.spacing_mut().item_spacing = egui::vec2(8.0, 4.0);
    entries
        .iter()
        .map(|(screen, icon, label)| nav_item(ui, p, *screen, icon, label, current, None))
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::config::ThemeKind;

    /// Les items de navigation doivent s'empiler verticalement et rester
    /// dans les limites de l'écran, quelle que soit la largeur de fenêtre.
    #[test]
    fn nav_items_empiles_dans_l_ecran() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx);
        let p = Palette::new(ThemeKind::Dark);
        let entries = [
            (Screen::Connect, icons::LOGIN, "Connexion"),
            (Screen::Firewall, icons::SECURITY, "Pare-feu"),
            (Screen::Fail2Ban, icons::RULE, "Fail2Ban"),
            (Screen::Journal, icons::HISTORY, "Journal"),
            (Screen::Settings, icons::SETTINGS, "Réglages"),
        ];
        for w in [1280.0, 900.0, 640.0] {
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, 720.0));
            let input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let mut current = Screen::Firewall;
            ctx.begin_pass(input);
            let rects = ctx.root_ui(|ui| {
                egui::Panel::left("nav")
                    .exact_size(SIDEBAR_W)
                    .frame(egui::Frame::NONE.fill(p.bg_alt).inner_margin(Margin::same(12)))
                    .show(ui, |ui| {
                        ui.add_space(6.0);
                        ui.add_space(14.0);
                        nav_list(ui, &p, &entries, &mut current)
                    })
                    .inner
            });
            let mut output = ctx.end_pass();
            output.textures_delta.clear();
            // Toutes les formes peintes restent dans l'écran.
            for cs in &output.shapes {
                let r = cs.shape.visual_bounding_rect();
                assert!(
                    r.left() >= -1.0
                        && r.right() <= screen.width() + 1.0
                        && r.top() >= -1.0
                        && r.bottom() <= screen.height() + 1.0,
                    "forme hors écran (largeur {w}) : {r:?}"
                );
            }
            // 5 items empilés verticalement, sans chevauchement.
            assert_eq!(rects.len(), 5, "5 items attendus (largeur {w})");
            for r in &rects {
                assert!((r.height() - 36.0).abs() < 0.5, "hauteur item : {r:?}");
                assert!(
                    r.left() >= -1.0 && r.right() <= screen.width() + 1.0,
                    "item hors écran : {r:?}"
                );
            }
            for pair in rects.windows(2) {
                assert!(
                    pair[1].top() >= pair[0].bottom() - 0.5,
                    "chevauchement : {rects:?}"
                );
            }
        }
    }

    /// Une ScrollArea imbriquée dans le défilement de page doit conserver
    /// sa hauteur voulue (sinon elle s'effondre à min_scrolled_size = 64 px,
    /// voir egui#1097) même quand la hauteur disponible est épuisée.
    #[test]
    fn scroll_area_imbriquee_garde_sa_hauteur() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 700.0));
        let input = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        ctx.begin_pass(input);
        let mut inner_h = 0.0f32;
        ctx.root_ui(|ui| {
            egui::ScrollArea::vertical()
                .id_salt("page")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for _ in 0..60 {
                        ui.label("ligne de remplissage");
                    }
                    let resp = egui::ScrollArea::vertical()
                        .id_salt("table")
                        .max_height(900.0)
                        .min_scrolled_height(900.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.label("contenu du tableau");
                        });
                    inner_h = resp.inner_rect.height();
                });
        });
        let mut output = ctx.end_pass();
        output.textures_delta.clear();
        assert!(
            inner_h >= 899.0,
            "hauteur de la zone imbriquée attendue ~900, vue {inner_h}"
        );
    }

    /// Navigation basse (mode compact) : les 6 items se répartissent la
    /// largeur, restent dans l'écran et ne se chevauchent pas — y compris
    /// sur un écran de téléphone.
    #[test]
    fn nav_basse_repartie_la_largeur_dans_l_ecran() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx);
        let p = Palette::new(ThemeKind::Dark);
        let ctx0 = egui::Context::default();
        crate::fonts::install(&ctx0);
        let app = GuiApp::build(&ctx0, crate::config::AppConfig::default(), crate::worker::WorkerHandle::inert());
        let entries = nav_entries(&app);
        for w in [360.0, 480.0, 719.9] {
            assert!(crate::components::is_compact(w), "{w} px doit être compact");
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, 640.0));
            ctx.begin_pass(egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            });
            let mut current = Screen::Firewall;
            let rects = ctx.root_ui(|ui| {
                egui::Panel::bottom("bottomnav")
                    .exact_size(BOTTOM_NAV_H)
                    .frame(egui::Frame::NONE.fill(p.bg_alt).inner_margin(Margin {
                        left: 6,
                        right: 6,
                        top: 5,
                        bottom: 5,
                    }))
                    .show(ui, |ui| bottom_nav_list(ui, &p, &entries, &mut current))
                    .inner
            });
            let mut output = ctx.end_pass();
            output.textures_delta.clear();

            assert_eq!(rects.len(), 7, "7 items attendus (largeur {w})");
            for r in &rects {
                assert!(
                    r.left() >= -1.0 && r.right() <= screen.width() + 1.0,
                    "item de navigation hors écran (largeur {w}) : {r:?}"
                );
                assert!((r.height() - 52.0).abs() < 0.5, "hauteur item : {r:?}");
            }
            for pair in rects.windows(2) {
                assert!(
                    pair[1].left() >= pair[0].right() - 0.5,
                    "chevauchement horizontal : {rects:?}"
                );
            }
            // Les items se répartissent toute la largeur disponible.
            let total: f32 = rects.iter().map(|r| r.width()).sum();
            assert!(
                total >= w - 14.0,
                "les items doivent occuper la largeur ({total:.1} sur {w})"
            );
        }
    }

    // ── Audit géométrique de tous les écrans ─────────────────────────────
    //
    // Deux familles de défauts sont recherchées, à toute taille de fenêtre :
    // 1. une forme peinte sort de la fenêtre (débordement horizontal ou
    //    vertical, texte coupé par le bord) ;
    // 2. deux textes se chevauchent (illisible), ce qui trahit une mise en
    //    page qui ne tient pas — le cas typique d'un libellé posé sur un
    //    autre faute de place.

    /// Tailles balayées : téléphone, fenêtre compacte, bascule 720 px,
    /// bureau, grand écran.
    const AUDIT_SIZES: &[(f32, f32)] = &[
        (360.0, 640.0),
        (360.0, 780.0),
        (480.0, 900.0),
        (620.0, 900.0),
        (719.0, 820.0),
        (720.0, 820.0),
        (900.0, 760.0),
        (1180.0, 860.0),
        (1600.0, 1000.0),
    ];

    /// Boîte réellement occupée par les glyphes d'un texte.
    ///
    /// `galley.size()` ne convient pas : dans une mise en page alignée à
    /// droite (ou justifiée), la galley est plus large que son texte et
    /// [0, largeur] ne correspond pas aux pixels peints.
    fn glyph_bounds(t: &egui::epaint::TextShape) -> Option<egui::Rect> {
        let mut min = egui::Pos2::new(f32::INFINITY, f32::INFINITY);
        let mut max = egui::Pos2::new(f32::NEG_INFINITY, f32::NEG_INFINITY);
        for row in &t.galley.rows {
            for g in &row.glyphs {
                // La boîte d'un glyphe est sa ligne complète ; l'encre est
                // plus courte et centrée dedans. C'est elle qui se voit.
                let pad = ((g.line_height - g.font_height) * 0.5).max(0.0);
                let r = egui::Rect::from_min_size(
                    t.pos + g.pos.to_vec2() + egui::vec2(0.0, pad),
                    egui::vec2(g.advance_width, g.font_height),
                );
                min = min.min(r.min);
                max = max.max(r.max);
            }
        }
        (min.x.is_finite() && max.x > min.x).then(|| egui::Rect::from_min_max(min, max))
    }

    /// Rend un écran deux fois (la seconde passe est la bonne : egui
    /// dimensionne ses zones à la première) et retourne les défauts trouvés.
    fn audit_screen(
        screen: Screen,
        w: f32,
        h: f32,
        setup: impl Fn(&mut GuiApp),
    ) -> Vec<String> {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx);
        let mut app = crate::snapshots::sample_app(&ctx, crate::i18n::Lang::Fr, ThemeKind::Light);
        app.screen = screen;
        setup(&mut app);

        let frame = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h));
        let mut problems: Vec<String> = Vec::new();
        for pass in 0..2 {
            ctx.begin_pass(egui::RawInput {
                screen_rect: Some(frame),
                time: Some(1.0),
                ..Default::default()
            });
            ctx.root_ui(|ui| app.frame(ui));
            let mut output = ctx.end_pass();
            output.textures_delta.clear();
            if pass == 0 {
                continue;
            }

            problems.extend(detect(&output.shapes, w, h, &format!("{screen:?} {w}×{h}")));
        }
        problems
    }

    /// Défauts de mise en page d'une liste de formes : débordement
    /// horizontal et textes posés l'un sur l'autre *sur la même ligne*.
    ///
    /// Réutilisé tel quel pour auditer une fenêtre modale seule (sans l'écran
    /// dessous, qui la recouvre volontairement).
    pub(crate) fn detect(
        shapes: &[egui::epaint::ClippedShape],
        w: f32,
        _h: f32,
        tag: &str,
    ) -> Vec<String> {
        let mut problems: Vec<String> = Vec::new();
        let mut texts: Vec<(egui::Rect, String)> = Vec::new();
        for cs in shapes {
            let clipped = cs.shape.visual_bounding_rect().intersect(cs.clip_rect);
            if clipped.is_positive() && (clipped.left() < -1.0 || clipped.right() > w + 1.0) {
                problems.push(format!(
                    "{tag} : forme hors largeur ({:?})",
                    clipped
                ));
            }
            if let egui::Shape::Text(t) = &cs.shape {
                if let Some(rect) = glyph_bounds(t) {
                    let rect = rect.intersect(cs.clip_rect);
                    let txt = t.galley.text().trim().to_string();
                    // Les icônes (glyphe unique de la zone à usage privé)
                    // ont une hauteur de ligne bien supérieure à leur
                    // dessin : les comparer aux libellés produirait des
                    // faux positifs, pas des chevauchements réels.
                    let is_icon = txt.chars().count() == 1
                        && txt
                            .chars()
                            .next()
                            .is_some_and(|c| ('\u{e000}'..='\u{f8ff}').contains(&c));
                    if !is_icon && !txt.is_empty() && rect.width() > 0.5 && rect.height() > 0.5 {
                        texts.push((rect, txt));
                    }
                }
            }
        }
        for i in 0..texts.len() {
            for j in (i + 1)..texts.len() {
                let (a, b) = (texts[i].0, texts[j].0);
                // Deux textes empilés partagent leurs boîtes de ligne
                // (ascendantes/descendantes) sans jamais se recouvrir à
                // l'écran : seul un choc *sur la même ligne* est un vrai
                // défaut de mise en page.
                let same_line =
                    (a.center().y - b.center().y).abs() < 0.5 * (a.height() + b.height()) * 0.5;
                let inter = a.intersect(b);
                let area = inter.width().max(0.0) * inter.height().max(0.0);
                if same_line && area > 6.0 {
                    problems.push(format!(
                        "{tag} : textes superposés « {} » et « {} » ({:.0} px²)",
                        texts[i].1.trim(),
                        texts[j].1.trim(),
                        area
                    ));
                }
            }
        }
        problems
    }

    /// Tous les écrans, toutes les tailles : aucun débordement, aucun texte
    /// posé sur un autre. C'est le garde-fou global de la mise en page.
    #[test]
    fn aucun_chevauchement_sur_tous_les_ecrans() {
        let screens = [
            Screen::Connect,
            Screen::Firewall,
            Screen::Fail2Ban,
            Screen::Antivirus,
            Screen::Maintenance,
            Screen::Journal,
            Screen::Settings,
        ];
        let mut problems: Vec<String> = Vec::new();
        for screen in screens {
            for (w, h) in AUDIT_SIZES {
                problems.extend(audit_screen(screen, *w, *h, |_| {}));
            }
        }
        assert!(
            problems.is_empty(),
            "{} défaut(s) de mise en page :\n{}",
            problems.len(),
            problems.join("\n")
        );
    }

    /// Les écrans dépendant d'un paquet, dans l'état « outil absent ».
    #[test]
    fn bandeau_absent_tient_partout() {
        use bastion_core::install::{Service, ToolStatus};
        let cases = [
            (Screen::Firewall, Service::Ufw),
            (Screen::Fail2Ban, Service::Fail2ban),
            (Screen::Antivirus, Service::Clamav),
        ];
        let mut problems = Vec::new();
        for (screen, service) in cases {
            for (w, h) in AUDIT_SIZES {
                problems.extend(audit_screen(screen, *w, *h, |app| {
                    app.tools.set(service, ToolStatus::Missing);
                }));
            }
        }
        assert!(
            problems.is_empty(),
            "{} défaut(s) :\n{}",
            problems.len(),
            problems.join("\n")
        );
    }

    /// ClamAV installé mais sans son client de démon : le bandeau de
    /// réparation s'affiche au-dessus des cartes et tient dans la fenêtre.
    #[test]
    fn bandeau_client_du_demon_manquant_tient_partout() {
        use bastion_core::install::{Service, ToolStatus};
        let mut problems = Vec::new();
        for (w, h) in AUDIT_SIZES {
            problems.extend(audit_screen(Screen::Antivirus, *w, *h, |app| {
                app.tools
                    .set(Service::Clamav, ToolStatus::Installed("ClamAV 1.4.7".into()));
                app.clam.daemon = Some("active".into());
                app.clam.freshclam = Some("active".into());
                app.clam.client_missing = true;
            }));
        }
        assert!(
            problems.is_empty(),
            "{} défaut(s) :\n{}",
            problems.len(),
            problems.join("\n")
        );
    }

    /// Analyse en cours avec avancement en direct et plafond activé :
    /// aucun débordement, aucun texte superposé, toutes tailles.
    #[test]
    fn avancement_d_analyse_tient_partout() {
        use bastion_core::model::ScanProgress;
        let mut problems = Vec::new();
        for (w, h) in AUDIT_SIZES {
            problems.extend(audit_screen(Screen::Antivirus, *w, *h, |app| {
                app.cfg.scan_cpu_cap = true;
                app.pending.insert(42, crate::app::Pending::ClamScan);
                app.clam.scan_started = Some(std::time::Instant::now());
                let mut live = ScanProgress::default();
                for line in [
                    "Scanning /home/benjamin/Téléchargements/archives/rapport-annuel-2026.pdf",
                    "/home/benjamin/Téléchargements/archives/rapport-annuel-2026.pdf: OK",
                    "Scanning /home/benjamin/Téléchargements/archives/photos/vacances.tar.gz",
                    "/home/benjamin/Téléchargements/archives/photos/vacances.tar.gz: Eicar-Test-Signature FOUND",
                ] {
                    live.push_line(line);
                }
                app.clam.live = Some(live);
            }));
        }
        assert!(
            problems.is_empty(),
            "{} défaut(s) :\n{}",
            problems.len(),
            problems.join("\n")
        );
    }

    /// Les trois écrans dépendant d'un paquet proposent l'installation quand
    /// l'outil manque, et le bandeau tient dans la fenêtre.
    #[test]
    fn bandeau_d_installation_dans_la_fenetre() {
        use bastion_core::install::{Service, ToolStatus};

        for (screen, service) in [
            (Screen::Firewall, Service::Ufw),
            (Screen::Fail2Ban, Service::Fail2ban),
            (Screen::Antivirus, Service::Clamav),
        ] {
            for (w, h) in [(360.0, 780.0), (620.0, 900.0), (1180.0, 860.0)] {
                let ctx = egui::Context::default();
                crate::fonts::install(&ctx);
                let cfg = crate::config::AppConfig {
                    theme: ThemeKind::Light,
                    auto_refresh: false,
                    ..Default::default()
                };
                let mut app = GuiApp::build(&ctx, cfg, crate::worker::WorkerHandle::inert());
                app.phase = ConnPhase::Connected;
                app.conn_desc = "SSH vps.exemple.org".into();
                app.screen = screen;
                app.tools.set(service, ToolStatus::Missing);

                // Le bandeau est bien celui de l'écran concerné.
                let mut shown = false;
                let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h));
                for _ in 0..2 {
                    ctx.begin_pass(egui::RawInput {
                        screen_rect: Some(screen_rect),
                        time: Some(1.0),
                        ..Default::default()
                    });
                    ctx.root_ui(|ui| {
                        shown = install_banner(&mut app, ui, &Palette::new(ThemeKind::Light), service);
                        app.frame(ui);
                    });
                    let mut output = ctx.end_pass();
                    output.textures_delta.clear();
                    for cs in &output.shapes {
                        let r = cs.shape.visual_bounding_rect();
                        if !r.is_finite() {
                            continue;
                        }
                        assert!(
                            r.left() >= -1.0 && r.right() <= w + 1.0,
                            "forme hors largeur ({:?}, {w}×{h}) : {r:?}",
                            screen
                        );
                    }
                }
                assert!(shown, "bandeau absent pour {service:?} en {w}×{h}");
                assert!(
                    app.modal.is_none(),
                    "le bandeau ne doit pas ouvrir de modale sans clic"
                );
            }
        }
    }

    /// Un outil présent ne déclenche aucun bandeau : l'écran garde ses cartes.
    #[test]
    fn pas_de_bandeau_quand_l_outil_est_installe() {
        use bastion_core::install::{Service, ToolStatus};

        let ctx = egui::Context::default();
        crate::fonts::install(&ctx);
        let cfg = crate::config::AppConfig {
            auto_refresh: false,
            ..Default::default()
        };
        let mut app = GuiApp::build(&ctx, cfg, crate::worker::WorkerHandle::inert());
        app.phase = ConnPhase::Connected;
        app.tools.set(Service::Ufw, ToolStatus::Installed("ufw 0.36.2".into()));
        let p = Palette::new(ThemeKind::Light);
        let mut shown = None;
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(620.0, 900.0));
        ctx.begin_pass(egui::RawInput {
            screen_rect: Some(screen),
            time: Some(1.0),
            ..Default::default()
        });
        ctx.root_ui(|ui| {
            shown = Some(install_banner(&mut app, ui, &p, Service::Ufw));
        });
        let mut output = ctx.end_pass();
        output.textures_delta.clear();
        assert_eq!(shown, Some(false));
    }

}
