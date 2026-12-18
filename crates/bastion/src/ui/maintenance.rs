//! Écran **Entretien** : nettoyage de routine d'un Linux Debian, mesuré.
//!
//! Un seul bloc, qui se lit de haut en bas :
//! 1. **Éléments à nettoyer** — la liste des routines, une ligne cochable par
//!    routine avec sa mesure réelle ; la sélection se règle par pastilles
//!    (*tout cocher*, *recommandée*) et part d'un seul bouton.
//! 2. **Mesures** — jauge de disque et total récupérable, puis le tableau
//!    avant/après dès qu'une passe a eu lieu.
//! 3. **Travail en cours et effectué** — barre de progression et chronologie
//!    (fait + gain mesuré, en cours + chrono, à venir), affichées seulement
//!    pendant et après une passe.
//!
//! Toute action destructive passe par une confirmation qui rappelle ce qui
//! sera supprimé et ce qui ne le sera pas.

use crate::app::{ConfirmData, ConfirmKind, GuiApp, MaintItem, Modal, Pending};
use crate::components::{self, BtnKind, StepState};
use crate::i18n::MaintTr;
use crate::icons;
use crate::theme::{space, text, Palette};
use bastion_core::maintenance::{JournalRetention, MaintDiag, MaintTask};
use egui::{Align, Layout, RichText};
use std::time::Duration;

pub fn render(app: &mut GuiApp, ui: &mut egui::Ui, p: &Palette) {
    if app.phase != crate::app::ConnPhase::Connected {
        components::card_body(ui, p, |ui| {
            if components::need_connection(ui, p, app.tr).clicked() {
                app.screen = crate::app::Screen::Connect;
            }
        });
        return;
    }

    // La sélection vit dans l'écran (plus de fenêtre intermédiaire) : elle
    // survit aux actualisations et repart de la recommandation quand la cible
    // change — corbeille et caches n'existent pas sur une cible distante.
    let local = app.is_local_target();
    if app.maint.sel_local != Some(local) {
        app.maint.sel_local = Some(local);
        app.maint.selected = MaintItem::recommended(local);
    }
    let all = MaintItem::all(local);
    let recommended = MaintItem::recommended(local);
    app.maint.selected.retain(|i| all.contains(i));

    let t = app.maint_tr;
    let selected = app.maint.selected.clone();
    let busy = app.maint.busy();
    let diag_busy = app.pending.values().any(|x| matches!(x, Pending::MaintDiag));
    let diag = app.maint.diag.clone();
    let reclaim = reclaimable(app);
    // En-tête étroit : l'horodatage passe dans le corps pour ne jamais être
    // rogné par la marge de la carte.
    let narrow = ui.available_width() < 760.0;
    let mut run_diag = false;
    let mut clean = false;
    let mut toggle: Option<MaintItem> = None;
    let mut select_all = false;
    let mut select_rec = false;
    let mut retention: Option<JournalRetention> = None;

    components::card(
        ui,
        p,
        t.items_title,
        |ui| {
            if !narrow {
                if let Some(at) = app.maint.diag_at {
                    components::since_label(ui, p, app.tr, at);
                    ui.add_space(4.0);
                }
            }
            if diag_busy {
                ui.add(egui::Spinner::new().size(13.0));
            }
            let label = if diag.is_some() {
                format!("{}  {}", icons::REFRESH, t.diag_run)
            } else {
                format!("{}  {}", icons::MONITOR_HEART, t.diag_run)
            };
            if components::styled_button_en(ui, p, &label, BtnKind::Primary, !busy && !diag_busy)
                .clicked()
            {
                run_diag = true;
            }
        },
        |ui| {
            if narrow {
                if let Some(at) = app.maint.diag_at {
                    components::since_label(ui, p, app.tr, at);
                    ui.add_space(4.0);
                }
            }
            // Pendant une passe, l'écran devient le suivi du travail : la
            // chronologie dit exactement ce qui tourne et ce qui est fait.
            // Les cases seraient inactives, les afficher n'apprendrait rien.
            if busy {
                progress_block(app, ui, p);
                return;
            }

            components::hint(ui, p, t.items_hint);
            ui.add_space(space::S);

            // Mesures de la cible, en bandeau compact : la liste doit venir
            // tout de suite après.
            measures(ui, p, t, diag.as_ref(), reclaim);

            // Liste cochable : une ligne par routine, mesure à droite. En
            // fenêtre large, deux colonnes : la barre d'action reste alors
            // visible sans défiler.
            let fams = families(app);
            if ui.available_width() >= 820.0 {
                let mid = fams.len().div_ceil(2);
                let (left, right) = fams.split_at(mid);
                ui.columns(2, |cols| {
                    family_list(app, &mut cols[0], p, t, left, &selected, busy, &mut toggle, &mut retention);
                    family_list(app, &mut cols[1], p, t, right, &selected, busy, &mut toggle, &mut retention);
                });
            } else {
                family_list(app, ui, p, t, &fams, &selected, busy, &mut toggle, &mut retention);
            }

            // Sélection : pastilles de raccourci et compte, puis l'action.
            let rec_on =
                selected.len() == recommended.len() && recommended.iter().all(|i| selected.contains(i));
            let count = if selected.is_empty() {
                t.items_empty.to_string()
            } else {
                t.items_count(selected.len(), all.len())
            };
            let clean_label = format!("{}  {}", icons::DELETE_SWEEP, t.items_clean_btn);
            let enabled = !selected.is_empty() && !busy;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                if components::chip(ui, p, t.items_all_btn, selected.len() == all.len()).clicked() {
                    select_all = true;
                }
                if components::chip(ui, p, t.items_rec_btn, rec_on).clicked() {
                    select_rec = true;
                }
            });
            ui.add_space(6.0);
            ui.label(RichText::new(&count).size(text::SMALL).color(p.text_secondary));
            ui.add_space(space::S);
            if components::styled_button_en(ui, p, &clean_label, BtnKind::Primary, enabled).clicked()
                && enabled
            {
                clean = true;
            }

            // Effet de la dernière passe : bilan en une ligne, puis le
            // tableau avant/après qui porte le détail chiffré.
            if !app.maint.outcomes.is_empty() {
                ui.add_space(space::M);
                components::hairline(ui, p);
                ui.add_space(space::M);
                done_line(app, ui, p);
            }
            if !busy {
                if let (Some(before), Some(after)) = (&app.maint.before, &app.maint.after) {
                    ui.add_space(space::M);
                    components::hairline(ui, p);
                    ui.add_space(space::M);
                    comparison(ui, p, app, before, after);
                }
            }
        },
    );

    if let Some(item) = toggle {
        if let Some(pos) = app.maint.selected.iter().position(|i| *i == item) {
            app.maint.selected.remove(pos);
        } else {
            app.maint.selected.push(item);
        }
    }
    if select_all {
        app.maint.selected = all;
    }
    if select_rec {
        app.maint.selected = recommended;
    }
    if let Some(r) = retention {
        app.maint.retention = r;
    }
    if run_diag && !busy {
        app.maint_diag_now();
    }
    if clean {
        let data = confirm_selection(app, &app.maint.selected.clone());
        app.modal = Some(Modal::Confirm(data));
    }
}

/// Familles de routines, dans l'ordre d'affichage : (titre, éléments).
///
/// Source unique de la liste : l'écran et la fenêtre « éléments à nettoyer »
/// montrent exactement les mêmes routines, dans le même ordre.
pub(crate) fn families(app: &GuiApp) -> Vec<(&'static str, Vec<MaintItem>)> {
    let t = app.maint_tr;
    let mut v = vec![
        (
            t.cat_system,
            vec![
                MaintItem::Core(MaintTask::AptCache),
                MaintItem::Core(MaintTask::AptOrphans),
                MaintItem::Core(MaintTask::Kernels),
            ],
        ),
        (
            t.cat_logs,
            vec![
                MaintItem::Core(MaintTask::Journal),
                MaintItem::Core(MaintTask::TempFiles),
            ],
        ),
        (
            t.cat_universal,
            vec![
                MaintItem::Core(MaintTask::Snap),
                MaintItem::Core(MaintTask::Flatpak),
                MaintItem::Core(MaintTask::Docker),
            ],
        ),
    ];
    if app.is_local_target() {
        v.push((
            t.cat_user,
            vec![
                MaintItem::Local(crate::maintenance_local::LocalTask::Trash),
                MaintItem::Local(crate::maintenance_local::LocalTask::Caches),
            ],
        ));
    }
    v
}

// ─── Mesures ────────────────────────────────────────────────────────────────
/// Jauge de disque, total récupérable et invitation à mesurer.
///
/// Aucune valeur n'est répétée ailleurs : chaque routine affiche sa propre
/// mesure dans sa ligne, le tableau avant/après dit ce qui a bougé.
fn measures(
    ui: &mut egui::Ui,
    p: &Palette,
    t: &MaintTr,
    diag: Option<&MaintDiag>,
    reclaim: Option<u64>,
) {
    // Sans mesure, une seule ligne : la liste doit rester au-dessus de la
    // ligne de flottaison, même sur un petit écran.
    let Some(d) = diag else {
        components::hint(ui, p, t.diag_empty);
        ui.add_space(space::M);
        components::hairline(ui, p);
        ui.add_space(space::M);
        return;
    };

    // Une ligne de mesure, puis le total : l'explication des mesures tient
    // dans l'infobulle de la jauge, elle n'occupe plus deux lignes d'écran.
    if let (Some(total), Some(free)) = (d.fs_total_bytes, d.fs_free_bytes) {
        let label = format!(
            "{} · {}",
            t.disk_title,
            t.disk_free_of(&t.size(free), &t.size(total))
        );
        components::disk_gauge(ui, p, total, free, &label)
            .on_hover_text(format!("{}\n{}", t.diag_title, t.diag_hint));
        ui.add_space(space::XS);
    }

    if let Some(total) = reclaim {
        ui.horizontal(|ui| {
            ui.label(icons::icon_sz(icons::DELETE_SWEEP, 15.0, p.accent));
            ui.label(
                RichText::new(t.tile_reclaimable)
                    .size(text::SMALL)
                    .color(p.text_secondary),
            );
            ui.label(
                RichText::new(t.size(total))
                    .size(text::BODY)
                    .color(p.accent)
                    .family(egui::FontFamily::Name("SemiBold".into())),
            );
        });
    }

    if !d.has_measures() {
        ui.add_space(space::XS);
        components::hint(ui, p, t.diag_partial);
    }

    ui.add_space(space::M);
    components::hairline(ui, p);
    ui.add_space(space::M);
}

/// Bilan d'une passe terminée : une seule ligne, sans barre (elle serait à
/// 100 % et n'apprendrait rien de plus que le tableau avant/après).
fn done_line(app: &GuiApp, ui: &mut egui::Ui, p: &Palette) {
    let t = app.maint_tr;
    let (done, total) = app.maint.progress();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
        ui.label(icons::icon_sz(icons::CHECK_CIRCLE, 13.0, p.success));
        ui.label(
            RichText::new(t.seq_done)
                .size(text::SMALL)
                .color(p.success),
        );
        ui.label(
            RichText::new(format!("{done}/{total}"))
                .monospace()
                .size(text::MICRO)
                .color(p.text_secondary),
        );
    });
}

/// Lignes cochables d'un ensemble de familles.
///
/// Les clics sont remontés par `toggle` et `retention` : le rendu ne modifie
/// jamais l'état pendant qu'il lit (mêmes règles que le reste de l'écran).
#[allow(clippy::too_many_arguments)]
fn family_list(
    app: &GuiApp,
    ui: &mut egui::Ui,
    p: &Palette,
    t: &MaintTr,
    families: &[(&'static str, Vec<MaintItem>)],
    selected: &[MaintItem],
    busy: bool,
    toggle: &mut Option<MaintItem>,
    retention: &mut Option<JournalRetention>,
) {
    for (title, items) in families {
        // La session utilisateur n'existe qu'en local : le dire en infobulle
        // évite une ligne de plus sous la liste.
        let mut heading = components::section(ui, p, title);
        if items.first().is_some_and(|i| i.is_local()) {
            heading = heading.on_hover_text(t.local_only);
        }
        ui.add_space(6.0);
        for item in items {
            let enabled = item_available(app, *item) && !busy;
            let on = selected.contains(item);
            let (measure, _) = item_measure(app, *item, p);
            let resp =
                components::check_row(ui, p, on, enabled, app.maint_label(*item), &measure);
            if enabled && resp.on_hover_text(app.maint_desc(*item)).clicked() {
                *toggle = Some(*item);
            }
            // Rétention des journaux, au plus près de la ligne.
            if *item == MaintItem::Core(MaintTask::Journal) {
                if let Some(r) = retention_row(ui, p, t, app.maint.retention, !busy) {
                    *retention = Some(r);
                }
            }
            // Contexte utile à la décision, sous la ligne concernée : le
            // noyau qui sera conservé, les révisions Snap visées.
            if *item == MaintItem::Core(MaintTask::Kernels) {
                if let Some(k) = app
                    .maint
                    .diag
                    .as_ref()
                    .and_then(|d| d.running_kernel.as_deref())
                {
                    item_hint(ui, p, &t.running_kernel(k));
                }
            }
            if *item == MaintItem::Core(MaintTask::Snap) {
                if let Some(d) = app.maint.diag.as_ref() {
                    if !d.snap_revisions.is_empty() {
                        let names = d
                            .snap_revisions
                            .iter()
                            .take(4)
                            .map(|r| r.label())
                            .collect::<Vec<_>>()
                            .join(" · ");
                        item_hint(ui, p, &names);
                    }
                }
            }
        }
        ui.add_space(10.0);
    }
}

/// Précision sous une ligne de la liste, alignée sur son libellé.
fn item_hint(ui: &mut egui::Ui, p: &Palette, text: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.add_space(38.0);
        components::hint(ui, p, text);
    });
}

/// Rétention des journaux, posée sous la ligne concernée.
fn retention_row(
    ui: &mut egui::Ui,
    p: &Palette,
    t: &MaintTr,
    current: JournalRetention,
    enabled: bool,
) -> Option<JournalRetention> {
    let mut chosen = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
        // Aligné sur le libellé de `check_row` (case 18 px + marges).
        ui.add_space(38.0);
        ui.label(
            RichText::new(t.retention)
                .size(text::MICRO)
                .color(p.text_secondary)
                .family(egui::FontFamily::Name("Medium".into())),
        );
        for r in JournalRetention::all() {
            let selected = current == r;
            let resp = components::chip(ui, p, &t.days(r.days()), selected);
            if enabled && resp.clicked() && !selected {
                chosen = Some(r);
            }
        }
    });
    chosen
}


fn reclaimable(app: &GuiApp) -> Option<u64> {
    let mut parts: Vec<u64> = Vec::new();
    if let Some(d) = app.maint.diag.as_ref() {
        for v in [
            d.apt_cache_bytes,
            d.journal_bytes,
            d.tmp_bytes,
            d.var_tmp_bytes,
        ]
        .into_iter()
        .flatten()
        {
            parts.push(v);
        }
    }
    if app.is_local_target() {
        parts.push(app.maint.local.trash_bytes);
        parts.push(app.maint.local.cache_bytes);
    }
    (!parts.is_empty()).then(|| parts.iter().sum())
}

/// Écart entre deux mesures : (octets, a augmenté ?, est-ce une bonne
/// nouvelle ?). Une baisse d'occupation est une bonne nouvelle ; pour
/// l'espace libre, c'est la hausse. Aucune variation ⇒ rien à afficher.
fn delta(before: Option<u64>, after: Option<u64>, higher_is_better: bool) -> Option<(u64, bool, bool)> {
    match (before, after) {
        (Some(b), Some(a)) if b != a => {
            let (bytes, increased) = if b > a { (b - a, false) } else { (a - b, true) };
            Some((bytes, increased, increased == higher_is_better))
        }
        _ => None,
    }
}

fn sum_opt(a: Option<u64>, b: Option<u64>) -> Option<u64> {
    match (a, b) {
        (None, None) => None,
        (a, b) => Some(a.unwrap_or(0) + b.unwrap_or(0)),
    }
}

/// Tableau « Avant / Après / Écart » des mesures qui comptent.
fn comparison(
    ui: &mut egui::Ui,
    p: &Palette,
    app: &GuiApp,
    before: &(MaintDiag, crate::maintenance_local::LocalSizes),
    after: &(MaintDiag, crate::maintenance_local::LocalSizes),
) {
    let t = app.maint_tr;
    let (bd, bl) = before;
    let (ad, al) = after;
    // (libellé, avant, après, une hausse est-elle une bonne nouvelle ?)
    let rows: Vec<(&str, Option<u64>, Option<u64>, bool)> = vec![
        (t.tile_apt, bd.apt_cache_bytes, ad.apt_cache_bytes, false),
        (t.tile_journal, bd.journal_bytes, ad.journal_bytes, false),
        (
            t.tile_tmp,
            sum_opt(bd.tmp_bytes, bd.var_tmp_bytes),
            sum_opt(ad.tmp_bytes, ad.var_tmp_bytes),
            false,
        ),
        (t.tile_free, bd.fs_free_bytes, ad.fs_free_bytes, true),
        (
            t.tile_trash,
            Some(bl.trash_bytes),
            Some(al.trash_bytes),
            false,
        ),
        (
            t.tile_caches,
            Some(bl.cache_bytes),
            Some(al.cache_bytes),
            false,
        ),
    ];

    ui.label(
        RichText::new(t.compare_title)
            .size(text::LABEL)
            .color(p.text)
            .family(egui::FontFamily::Name("SemiBold".into())),
    );
    components::hint(ui, p, t.compare_help);

    // Bilan : espace gagné sur le système de fichiers quand il est mesuré,
    // sinon somme des baisses mesurées.
    let reclaimed = match (bd.fs_free_bytes, ad.fs_free_bytes) {
        (Some(b), Some(a)) if a > b => Some(a - b),
        _ => {
            let mut sum = 0u64;
            for (b, a) in [
                (bd.apt_cache_bytes, ad.apt_cache_bytes),
                (bd.journal_bytes, ad.journal_bytes),
                (sum_opt(bd.tmp_bytes, bd.var_tmp_bytes), sum_opt(ad.tmp_bytes, ad.var_tmp_bytes)),
                (Some(bl.trash_bytes), Some(al.trash_bytes)),
                (Some(bl.cache_bytes), Some(al.cache_bytes)),
            ] {
                if let (Some(b), Some(a)) = (b, a) {
                    sum += b.saturating_sub(a);
                }
            }
            (sum > 0).then_some(sum)
        }
    };
    let mut headline = false;
    if let Some(bytes) = reclaimed {
        ui.add_space(space::S);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(t.reclaimed)
                    .size(text::SMALL)
                    .color(p.text_secondary),
            );
            ui.label(
                RichText::new(t.size(bytes))
                    .monospace()
                    .size(text::LABEL)
                    .color(p.success)
                    .family(egui::FontFamily::Name("SemiBold".into())),
            );
        });
        headline = true;
    }
    if headline {
        ui.add_space(space::XS);
    } else {
        ui.add_space(space::S);
    }

    let compact = components::is_compact(ui.available_width());
    egui::Grid::new("maint-before-after")
        .num_columns(4)
        .spacing(egui::vec2(if compact { 10.0 } else { 22.0 }, 7.0))
        .show(ui, |ui| {
            // Quatre colonnes : libellé, avant, après, écart.
            ui.label(components::th(p, ""));
            ui.label(components::th(p, t.before));
            ui.label(components::th(p, t.after));
            ui.label(components::th(p, t.delta));
            ui.end_row();
            for (label, b, a, higher_is_better) in rows {
                ui.label(RichText::new(label).size(text::SMALL).color(p.text_secondary));
                ui.label(
                    RichText::new(b.map(|b| t.size(b)).unwrap_or_else(|| "—".into()))
                        .monospace()
                        .size(text::SMALL)
                        .color(p.text_secondary),
                );
                ui.label(
                    RichText::new(a.map(|b| t.size(b)).unwrap_or_else(|| "—".into()))
                        .monospace()
                        .size(text::SMALL),
                );
                match delta(b, a, higher_is_better) {
                    Some((bytes, increased, good)) => {
                        let (tone, sign) = match (good, increased) {
                            (true, false) => (p.success, "−"),
                            (true, true) => (p.success, "+"),
                            (false, false) => (p.warning, "−"),
                            (false, true) => (p.warning, "+"),
                        };
                        ui.label(
                            RichText::new(format!("{sign}{}", t.size(bytes)))
                                .monospace()
                                .size(text::SMALL)
                                .color(tone),
                        );
                    }
                    None => {
                        ui.label(
                            RichText::new("—")
                                .monospace()
                                .size(text::SMALL)
                                .color(p.text_secondary),
                        );
                    }
                }
                ui.end_row();
            }
        });
}

// ─── Travail en cours et effectué ───────────────────────────────────────────
/// Bandeau de progression d'une passe : étape en cours (roue + chrono) ou
/// bilan de la dernière, barre de progression, et — pendant l'exécution — la
/// chronologie des étapes faites (avec le gain mesuré) et à venir.
///
/// Une fois la passe terminée, la chronologie s'efface : le détail chiffré
/// vit dans le tableau avant/après, plus bas.
fn progress_block(app: &GuiApp, ui: &mut egui::Ui, p: &Palette) {
    let t = app.maint_tr;
    let (done, total) = app.maint.progress();
    if total == 0 {
        return;
    }
    let current = app.maint.current;
    let queue: Vec<MaintItem> = app.maint.queue.iter().copied().collect();
    let elapsed = app.maint.elapsed();

    // Bandeau d'état : étape en cours (roue + chrono) ou bilan de la passe.
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(8.0, 4.0);
        if let Some(item) = current {
            ui.add(egui::Spinner::new().size(13.0).color(p.accent));
            ui.label(
                RichText::new(t.step(done + 1, total))
                    .size(text::SMALL)
                    .color(p.accent)
                    .family(egui::FontFamily::Name("Medium".into())),
            );
            ui.label(
                RichText::new(app.maint_label(item))
                    .size(text::SMALL)
                    .color(p.text),
            );
            ui.label(icons::icon_sz(icons::TIMER, 12.0, p.accent));
            ui.label(
                RichText::new(elapsed_label(elapsed))
                    .monospace()
                    .size(text::MICRO)
                    .color(p.accent),
            );
        } else {
            ui.label(icons::icon_sz(icons::CHECK_CIRCLE, 13.0, p.success));
            ui.label(
                RichText::new(t.seq_done)
                    .size(text::SMALL)
                    .color(p.success),
            );
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(format!("{done}/{total}"))
                    .monospace()
                    .size(text::MICRO)
                    .color(p.text_secondary),
            );
        });
    });
    ui.add_space(4.0);
    components::meter(ui, p, done as f32 / total as f32, p.success, 8.0);
    ui.add_space(space::M);

    // Chronologie : fait, en cours, à venir.
    let mut index = 0usize;
    for o in &app.maint.outcomes {
        index += 1;
        let state = if o.errors.is_empty() {
            StepState::Done
        } else {
            StepState::Failed
        };
        let last = current.is_none() && queue.is_empty() && index == app.maint.outcomes.len();
        components::timeline_step(ui, p, state, index, last, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(app.maint_label(o.item))
                        .size(text::LABEL)
                        .color(p.text)
                        .family(egui::FontFamily::Name("Medium".into())),
                )
                .on_hover_text(&o.summary);
                if let Some(b) = o.freed {
                    components::tag(ui, p, &format!("−{}", t.size(b)), p.success);
                }
                if !o.errors.is_empty() {
                    components::tag(ui, p, t.done, p.danger);
                }
            });
            if let Some(err) = o.errors.first() {
                ui.label(
                    RichText::new(components::ellipsize(err, 110))
                        .size(text::MICRO)
                        .color(p.danger),
                )
                .on_hover_text(err);
            }
        });
    }
    if let Some(item) = current {
        index += 1;
        components::timeline_step(ui, p, StepState::Current, index, false, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(app.maint_label(item))
                        .size(text::LABEL)
                        .color(p.accent)
                        .family(egui::FontFamily::Name("Medium".into())),
                );
                ui.add(egui::Spinner::new().size(12.0).color(p.accent));
                ui.label(
                    RichText::new(elapsed_label(elapsed))
                        .monospace()
                        .size(text::MICRO)
                        .color(p.accent),
                );
            });
            components::hint(ui, p, app.maint_desc(item));
        });
    }
    for item in &queue {
        index += 1;
        components::timeline_step(ui, p, StepState::Pending, index, false, |ui| {
            ui.label(
                RichText::new(app.maint_label(*item))
                    .size(text::LABEL)
                    .color(p.text_secondary),
            );
        });
    }

    ui.add_space(space::M);
    components::hairline(ui, p);
    ui.add_space(space::M);
}

pub(crate) fn item_bytes(app: &GuiApp, item: MaintItem) -> Option<u64> {
    match item {
        MaintItem::Local(crate::maintenance_local::LocalTask::Trash) => {
            Some(app.maint.local.trash_bytes)
        }
        MaintItem::Local(crate::maintenance_local::LocalTask::Caches) => {
            Some(app.maint.local.cache_bytes)
        }
        MaintItem::Core(_) => {
            let d = app.maint.diag.as_ref()?;
            match item {
                MaintItem::Core(MaintTask::AptCache) => d.apt_cache_bytes,
                MaintItem::Core(MaintTask::Journal) => d.journal_bytes,
                MaintItem::Core(MaintTask::TempFiles) => {
                    sum_opt(d.tmp_bytes, d.var_tmp_bytes)
                }
                _ => None,
            }
        }
    }
}

/// Texte de la mesure affichée à droite d'une routine.
pub(crate) fn item_measure(
    app: &GuiApp,
    item: MaintItem,
    p: &Palette,
) -> (String, egui::Color32) {
    let t = app.maint_tr;
    if let Some(bytes) = item_bytes(app, item) {
        return (t.size(bytes), p.text);
    }
    let Some(d) = app.maint.diag.as_ref() else {
        return ("—".into(), p.text_secondary);
    };
    match item {
        MaintItem::Core(MaintTask::Kernels) => {
            let n = d.removable_kernels();
            let label = t.n_kernels(n);
            if d.running_kernel.is_some() {
                (label, p.text)
            } else {
                (t.unavailable.to_string(), p.text_secondary)
            }
        }
        MaintItem::Core(MaintTask::AptOrphans) => match d.apt_removable {
            Some(n) => (t.n_packages(n as usize), p.text),
            None => (t.unavailable.to_string(), p.text_secondary),
        },
        MaintItem::Core(MaintTask::Snap) => {
            if !d.snap_present {
                (t.absent.to_string(), p.text_secondary)
            } else {
                (t.n_revisions(d.snap_revisions.len()), p.text)
            }
        }
        MaintItem::Core(MaintTask::Flatpak) => {
            if d.flatpak_present {
                (t.present.to_string(), p.text_secondary)
            } else {
                (t.absent.to_string(), p.text_secondary)
            }
        }
        MaintItem::Core(MaintTask::Docker) => {
            if d.docker_present {
                (t.present.to_string(), p.text_secondary)
            } else {
                (t.absent.to_string(), p.text_secondary)
            }
        }
        _ => ("—".into(), p.text_secondary),
    }
}

/// Une routine disponible ? (`false` : outil absent de la cible)
pub(crate) fn item_available(app: &GuiApp, item: MaintItem) -> bool {
    if item.is_local() {
        return app.is_local_target();
    }
    let Some(d) = app.maint.diag.as_ref() else {
        // Sans diagnostic, on laisse l'utilisateur essayer : l'erreur de la
        // liste blanche ou du système sera explicite.
        return true;
    };
    match item {
        MaintItem::Core(MaintTask::Snap) => d.snap_present,
        MaintItem::Core(MaintTask::Flatpak) => d.flatpak_present,
        MaintItem::Core(MaintTask::Docker) => d.docker_present,
        _ => true,
    }
}

// ─── Confirmations ──────────────────────────────────────────────────────────
pub(crate) fn plan_line(app: &GuiApp, item: MaintItem) -> Option<String> {
    let t = app.maint_tr;
    match item {
        MaintItem::Local(_) => item_bytes(app, item)
            .map(|b| t.size(b))
            .map(|s| t.will_free(&s)),
        MaintItem::Core(MaintTask::AptCache) => app
            .maint
            .diag
            .as_ref()
            .and_then(|d| d.apt_cache_bytes)
            .map(|b| t.size(b))
            .map(|s| t.will_free(&s)),
        MaintItem::Core(MaintTask::Journal) => app
            .maint
            .diag
            .as_ref()
            .and_then(|d| d.journal_bytes)
            .map(|b| t.size(b))
            .map(|s| t.will_free(&s)),
        MaintItem::Core(MaintTask::TempFiles) => app
            .maint
            .diag
            .as_ref()
            .and_then(|d| sum_opt(d.tmp_bytes, d.var_tmp_bytes))
            .map(|b| t.size(b))
            .map(|s| t.will_free(&s)),
        MaintItem::Core(MaintTask::AptOrphans) => app
            .maint
            .diag
            .as_ref()
            .and_then(|d| d.apt_removable)
            .map(|n| t.will_packages(n as usize)),
        MaintItem::Core(MaintTask::Kernels) => app
            .maint
            .diag
            .as_ref()
            .map(|d| d.removable_kernels())
            .map(|n| t.will_items(n)),
        MaintItem::Core(MaintTask::Snap) => app
            .maint
            .diag
            .as_ref()
            .map(|d| d.snap_revisions.len())
            .map(|n| t.will_items(n)),
        _ => None,
    }
}

pub(crate) fn confirm_selection(app: &GuiApp, items: &[MaintItem]) -> ConfirmData {
    let t = app.maint_tr;
    let mut body = String::from(t.items_hint);
    body.push_str("\n\n");
    for item in items {
        body.push_str("• ");
        body.push_str(app.maint_label(*item));
        if let Some(plan) = plan_line(app, *item) {
            body.push_str(" — ");
            body.push_str(&plan);
        }
        body.push('\n');
    }
    body.push('\n');
    body.push_str(t.confirm_protected);
    ConfirmData {
        title: t.confirm_title.to_string(),
        body,
        confirm_label: t.items_clean_btn.to_string(),
        kind: ConfirmKind::MaintSelection {
            items: items.to_vec(),
        },
    }
}

// ─── Divers ─────────────────────────────────────────────────────────────────
/// Compteur compact : `0:07`, `12:03`, `1:02:09`.
fn elapsed_label(d: Duration) -> String {
    let total = d.as_secs();
    if total >= 3600 {
        format!("{}:{:02}:{:02}", total / 3600, (total / 60) % 60, total % 60)
    } else {
        format!("{}:{:02}", total / 60, total % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::elapsed_label;
    use crate::app::{ConnPhase, GuiApp, MaintItem, MaintOutcome, Screen};
    use crate::config::{AppConfig, ThemeKind};
    use crate::worker::WorkerHandle;
    use bastion_core::maintenance::{MaintDiag, MaintTask};
    use std::time::{Duration, Instant};

    /// Sémantique de l'écart : vert quand la nouvelle est bonne, ambre
    /// sinon (mesures d'occupation à la baisse, espace libre à la hausse).
    #[test]
    fn ecart_avant_apres() {
        use super::delta;
        // Occupation qui baisse (2 Go → 1 Go) : 1 Go libéré, bonne nouvelle.
        assert_eq!(delta(Some(2_000), Some(1_000), false), Some((1_000, false, true)));
        // Occupation qui monte : mauvaise nouvelle.
        assert_eq!(delta(Some(1_000), Some(2_000), false), Some((1_000, true, false)));
        // Espace libre qui monte : bonne nouvelle.
        assert_eq!(delta(Some(1_000), Some(2_000), true), Some((1_000, true, true)));
        // Espace libre qui baisse : mauvaise nouvelle.
        assert_eq!(delta(Some(2_000), Some(1_000), true), Some((1_000, false, false)));
        // Stable ou inconnu : rien à afficher.
        assert_eq!(delta(Some(2_000), Some(2_000), false), None);
        assert_eq!(delta(None, Some(2_000), false), None);
        assert_eq!(delta(Some(2_000), None, false), None);
    }

    #[test]
    fn compteur_compact() {
        assert_eq!(elapsed_label(Duration::from_secs(0)), "0:00");
        assert_eq!(elapsed_label(Duration::from_secs(65)), "1:05");
        assert_eq!(elapsed_label(Duration::from_secs(3725)), "1:02:05");
    }

    fn sample_diag() -> MaintDiag {
        let mb = |n: u64| n * 1024 * 1024;
        MaintDiag {
            apt_cache_bytes: Some(mb(1140)),
            journal_bytes: Some(mb(1600)),
            tmp_bytes: Some(mb(842)),
            var_tmp_bytes: Some(mb(64)),
            fs_total_bytes: Some(mb(460 * 1024)),
            fs_free_bytes: Some(mb(281 * 1024)),
            apt_removable: Some(3),
            running_kernel: Some("6.12.118+deb13-amd64".into()),
            snap_present: true,
            flatpak_present: true,
            docker_present: true,
            ..Default::default()
        }
    }

    /// Rendu complet de l'écran (avec la coquille) : aucune forme ne doit
    /// déborder horizontalement de la fenêtre, ni produire de coordonnée
    /// invalide. C'est le contrôle « interface » automatisé : il attrape les
    /// débordements de marge qui rognent un libellé.
    #[test]
    fn ecran_entretien_tient_dans_la_fenetre() {
        for (w, h) in [(360.0, 780.0), (620.0, 900.0), (1180.0, 860.0)] {
            let ctx = egui::Context::default();
            crate::fonts::install(&ctx);
            let cfg = AppConfig {
                theme: ThemeKind::Light,
                auto_refresh: false,
                ..Default::default()
            };
            let mut app = GuiApp::build(&ctx, cfg, WorkerHandle::inert());
            app.phase = ConnPhase::Connected;
            app.conn_desc = "Local (root)".into();
            app.screen = Screen::Maintenance;
            app.maint.diag = Some(sample_diag());
            app.maint.diag_at = Some(Instant::now() - Duration::from_secs(8));
            app.maint.local = crate::maintenance_local::LocalSizes {
                trash_bytes: 318 * 1024 * 1024,
                cache_bytes: 764 * 1024 * 1024,
            };
            app.maint.before = Some((sample_diag(), app.maint.local));
            let mut after = sample_diag();
            after.apt_cache_bytes = Some(18 * 1024 * 1024);
            app.maint.after = Some((after, app.maint.local));
            app.maint.seq_total = 2;
            app.maint.outcomes = vec![MaintOutcome {
                item: MaintItem::Core(MaintTask::AptCache),
                freed: Some(1024 * 1024 * 1024),
                summary: "ok".into(),
                errors: Vec::new(),
            }];
            app.maint.current = Some(MaintItem::Core(MaintTask::Journal));
            app.maint.started = Some(Instant::now() - Duration::from_secs(12));

            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h));
            // Deux passes : egui dimensionne les zones (Area) à la première.
            for _ in 0..2 {
                ctx.begin_pass(egui::RawInput {
                    screen_rect: Some(screen),
                    time: Some(1.0),
                    ..Default::default()
                });
                ctx.root_ui(|ui| app.frame(ui));
                let mut output = ctx.end_pass();
                output.textures_delta.clear();
                for cs in &output.shapes {
                    let r = cs.shape.visual_bounding_rect();
                    // `Rect::NOTHING` (infini) est la forme vide d'egui : elle
                    // ne peint rien et n'a pas de position significative.
                    if !r.is_finite() {
                        continue;
                    }
                    assert!(
                        r.left() >= -1.0 && r.right() <= w + 1.0,
                        "forme hors largeur en {w}×{h} : {r:?}"
                    );
                }
            }
        }
    }

    /// La confirmation d'une sélection annonce chaque élément retenu et
    /// transmet exactement cette liste.
    #[test]
    fn confirmation_de_selection_annonce_les_elements() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx);
        let mut app = crate::snapshots::sample_app(&ctx, crate::i18n::Lang::Fr, ThemeKind::Light);
        app.screen = Screen::Maintenance;
        let items = vec![
            MaintItem::Core(MaintTask::AptCache),
            MaintItem::Local(crate::maintenance_local::LocalTask::Trash),
        ];
        let data = super::confirm_selection(&app, &items);
        assert!(data.body.contains(app.maint_label(items[0])));
        assert!(data.body.contains(app.maint_label(items[1])));
        assert!(data.body.contains(app.maint_tr.confirm_protected));
        assert_eq!(data.confirm_label, app.maint_tr.items_clean_btn);
        match data.kind {
            crate::app::ConfirmKind::MaintSelection { items: sent } => assert_eq!(sent, items),
            _ => panic!("type de confirmation inattendu"),
        }
    }

    /// Clic sur une ligne de la liste : la case se décoche puis se recoche.
    /// C'est le geste central de l'écran — il doit être vérifié, pas supposé.
    #[test]
    fn clic_sur_une_ligne_bascule_la_selection() {
        use bastion_core::maintenance::MaintTask;

        let ctx = egui::Context::default();
        crate::fonts::install(&ctx);
        let mut app = crate::snapshots::sample_app(&ctx, crate::i18n::Lang::Fr, ThemeKind::Light);
        app.screen = Screen::Maintenance;
        // Fenêtre haute : la liste entière est visible, donc cliquable.
        let frame = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1180.0, 2000.0));
        let label = app.maint_label(MaintItem::Core(MaintTask::Kernels));

        // 1) Deux passes pour connaître la position de la ligne.
        let mut target = None;
        for pass in 0..2 {
            ctx.begin_pass(egui::RawInput {
                screen_rect: Some(frame),
                time: Some(pass as f64 * 0.25),
                ..Default::default()
            });
            ctx.root_ui(|ui| app.frame(ui));
            let mut output = ctx.end_pass();
            output.textures_delta.clear();
            if pass == 1 {
                for cs in &output.shapes {
                    if let egui::Shape::Text(ts) = &cs.shape {
                        if ts.galley.text() == label {
                            target = Some(ts.pos + ts.galley.size() * 0.5);
                        }
                    }
                }
            }
        }
        let pos = target.expect("ligne « Anciens noyaux » introuvable");
        assert!(
            !app.maint.selected.contains(&MaintItem::Core(MaintTask::Kernels)),
            "les noyaux ne font pas partie de la sélection recommandée"
        );

        // 2) Le clic coche la ligne.
        let click = |app: &mut crate::app::GuiApp, time: f64, ctx: &egui::Context| {
            ctx.begin_pass(egui::RawInput {
                screen_rect: Some(frame),
                time: Some(time),
                events: vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::default(),
                    },
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::default(),
                    },
                ],
                ..Default::default()
            });
            ctx.root_ui(|ui| app.frame(ui));
            ctx.end_pass().textures_delta.clear();
        };
        click(&mut app, 0.6, &ctx);
        assert!(
            app.maint.selected.contains(&MaintItem::Core(MaintTask::Kernels)),
            "le clic doit cocher la ligne"
        );

        // 3) Un second clic la décoche : l'état est bien basculé, pas ajouté.
        click(&mut app, 0.9, &ctx);
        assert!(
            !app.maint.selected.contains(&MaintItem::Core(MaintTask::Kernels)),
            "un second clic doit décocher la ligne"
        );
    }

    /// Sans diagnostic, l'écran affiche l'invitation et reste dans la fenêtre.
    #[test]
    fn etat_vide_sans_diagnostic() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx);
        let cfg = AppConfig {
            auto_refresh: false,
            ..Default::default()
        };
        let mut app = GuiApp::build(&ctx, cfg, WorkerHandle::inert());
        app.phase = ConnPhase::Connected;
        app.conn_desc = "Local (root)".into();
        app.screen = Screen::Maintenance;
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(620.0, 900.0));
        ctx.begin_pass(egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        });
        ctx.root_ui(|ui| app.frame(ui));
        let mut output = ctx.end_pass();
        output.textures_delta.clear();
        assert!(!output.shapes.is_empty(), "l'écran doit être peint");
    }
}
