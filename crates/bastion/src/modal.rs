//! Modales : confirmations destructrices, rapport, journaux système,
//! validation de la clé de serveur SSH (TOFU). L'ajout de règle est
//! inline dans l'écran Pare-feu (pas de popin).

use crate::app::{ConfirmKind, ConnPhase, GuiApp, HostKeyCtx, Modal, Pending};
use crate::components;
use crate::theme::Palette;
use bastion_core::op::{Op, ServiceAction};
use egui::{Align, Color32, Layout, RichText};

/// Ce que le rendu d'une modale apprend à l'appelant.
struct ModalView {
    /// Vrai si l'utilisateur a cliqué dans le fond (fermeture demandée).
    backdrop_clicked: bool,
    /// Rectangle réellement occupé (largeur bornée à la fenêtre).
    rect: egui::Rect,
}

/// Rend une modale centrée (fond assombri, clic extérieur = annulation).
///
/// La largeur demandée est bornée à l'écran : les monospace longs ne doivent
/// jamais pousser la modale hors de la fenêtre. Les rangées d'actions du corps
/// doivent, elles, passer par `ui.horizontal` (voir la modale de clé d'hôte) :
/// une rangée horizontale centrée posée seule dans le flux vertical réclame
/// toute la hauteur libre et fait grandir la modale à chaque image.
fn show_modal(
    ctx: &egui::Context,
    p: &Palette,
    id: &str,
    title: &str,
    min_width: f32,
    body: impl FnOnce(&mut egui::Ui),
) -> ModalView {
    let max = (ctx.input(|i| i.viewport_rect().width()) - 48.0).max(280.0);
    let width = min_width.min(max);
    let resp = egui::Modal::new(egui::Id::unique(id))
        .frame(components::modal_frame(p))
        .backdrop_color(Color32::from_black_alpha(170))
        .show(ctx, |ui| {
            ui.set_min_width(width);
            ui.set_max_width(width);
            components::modal_title(ui, p, title);
            body(ui);
        });
    ModalView {
        backdrop_clicked: resp.backdrop_response.clicked(),
        rect: resp.response.rect,
    }
}

/// Retourne le rectangle occupé par la modale (largeur bornée à la fenêtre),
/// ou [`egui::Rect::NOTHING`] si rien n'a été dessiné.
pub fn render(app: &mut GuiApp, ctx: &egui::Context, p: &Palette, modal: Modal) -> egui::Rect {
    match modal {
        Modal::Confirm(data) => {
            let mut close = false;
            let title = data.title.clone();
            let body = data.body.clone();
            let confirm_label = data.confirm_label.clone();
            // Une installation n'est pas une action destructrice : bouton
            // d'accent plutôt que rouge.
            let constructive = matches!(data.kind, ConfirmKind::Install { .. });
            let view = show_modal(ctx, p, "confirm", &title, 440.0, |ui| {
                ui.label(RichText::new(body).size(crate::theme::text::BODY));
                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    if components::ghost_button(ui, p, app.tr.cancel_btn).clicked() {
                        close = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let clicked = if constructive {
                            components::primary_button(ui, p, &confirm_label).clicked()
                        } else {
                            components::danger_button(ui, p, &confirm_label).clicked()
                        };
                        if clicked {
                            apply_confirm(app, &data.kind);
                            close = true;
                        }
                    });
                });
            });
            if !close && !view.backdrop_clicked {
                app.modal = Some(Modal::Confirm(data));
            }
            view.rect
        }

        Modal::ResetFw { mut typed } => {
            let mut close = false;
            let t = app.tr;
            let view = show_modal(ctx, p, "reset-fw", t.reset_title, 460.0, |ui| {
                ui.label(t.reset_body);
                ui.add_space(10.0);
                ui.label(
                    RichText::new(t.reset_type_prompt)
                        .size(12.5)
                        .color(p.text_secondary),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut typed)
                        .font(egui::TextStyle::Monospace)
                        .desired_width(260.0),
                );
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if components::ghost_button(ui, p, t.cancel_btn).clicked() {
                        close = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let enabled = typed.trim().to_uppercase() == t.reset_word;
                        if components::styled_button_en(
                            ui,
                            p,
                            t.reset_btn.trim_end_matches('…'),
                            crate::components::BtnKind::Danger,
                            enabled,
                        )
                        .clicked()
                        {
                            app.send_op(Pending::Reset, Op::UfwReset);
                            close = true;
                        }
                    });
                });
            });
            if !close && !view.backdrop_clicked {
                app.modal = Some(Modal::ResetFw { typed });
            }
            view.rect
        }

        Modal::Report(text) => {
            let mut close = false;
            let t = app.tr;
            let view = show_modal(
                ctx,
                p,
                "report",
                &format!("{} — ufw show listening", t.report_btn),
                720.0,
                |ui| {
                    egui::ScrollArea::both()
                        .max_height(420.0)
                        .min_scrolled_height(420.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| ui.monospace(&text));
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if components::styled_button(
                            ui,
                            p,
                            &format!("{}  {}", crate::icons::COPY, t.copy_btn),
                            crate::components::BtnKind::Ghost,
                        )
                        .clicked()
                        {
                            ui.ctx().copy_text(text.clone());
                            app.toasts.info(t.journal_copied_toast.to_string());
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if components::primary_button(ui, p, t.close_btn).clicked() {
                                close = true;
                            }
                        });
                    });
                },
            );
            if !close && !view.backdrop_clicked {
                app.modal = Some(Modal::Report(text));
            }
            view.rect
        }

        Modal::Logs { title, text } => {
            let mut close = false;
            let t = app.tr;
            let view = show_modal(ctx, p, "sys-logs", &title, 760.0, |ui| {
                egui::ScrollArea::both()
                    .max_height(440.0)
                    .min_scrolled_height(440.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| ui.monospace(&text));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if components::styled_button(
                        ui,
                        p,
                        &format!("{}  {}", crate::icons::COPY, t.copy_btn),
                        crate::components::BtnKind::Ghost,
                    )
                    .clicked()
                    {
                        ui.ctx().copy_text(text.clone());
                        app.toasts.info(t.journal_copied_toast.to_string());
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if components::primary_button(ui, p, t.close_btn).clicked() {
                            close = true;
                        }
                    });
                });
            });
            if !close && !view.backdrop_clicked {
                app.modal = Some(Modal::Logs { title, text });
            }
            view.rect
        }

        Modal::HostKey(HostKeyCtx { host, fingerprint, old, params }) => {
            let t = app.tr;
            if fingerprint.is_empty() {
                // En attente du résultat de connexion.
                app.modal = Some(Modal::HostKey(HostKeyCtx { host, fingerprint, old, params }));
                return egui::Rect::NOTHING;
            }
            let mut close = false;
            let title = if old.is_some() { t.hk_changed_title } else { t.hk_unknown_title };
            let view = show_modal(ctx, p, "hostkey", title, 540.0, |ui| {
                if let Some(old_fp) = &old {
                    ui.colored_label(p.danger, t.hk_mitm_warning);
                    ui.add_space(8.0);
                    ui.label(RichText::new(t.hk_stored_fp).size(11.5).color(p.text_secondary));
                    ui.monospace(old_fp);
                    ui.label(RichText::new(t.hk_new_fp).size(11.5).color(p.text_secondary));
                    ui.monospace(&fingerprint);
                } else {
                    ui.label(t.first_time_key(&host));
                    ui.add_space(6.0);
                    ui.label(RichText::new(t.hk_fp_label).size(11.5).color(p.text_secondary));
                    ui.monospace(&fingerprint);
                    ui.add_space(6.0);
                    components::hint(ui, p, t.hk_verify_hint);
                }
                ui.add_space(14.0);
                // Rangée d'actions dans un `horizontal` : la hauteur de la
                // rangée reste celle des boutons. Un `with_layout` seul, posé
                // dans le flux vertical, réclamerait toute la hauteur libre et
                // ferait grandir la modale à chaque image.
                ui.horizontal(|ui| {
                    if components::ghost_button(ui, p, t.cancel_btn).clicked() {
                        close = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if components::primary_button(ui, p, t.hk_trust_btn).clicked() {
                            app.cfg.remember_host(&host, params.port, &fingerprint);
                            let mut p2 = params.clone();
                            p2.expected_fingerprint = Some(fingerprint.clone());
                            app.phase = ConnPhase::Connecting;
                            app.worker.send(crate::worker::Job::ConnectSsh { params: p2 });
                            close = true;
                        }
                    });
                });
            });
            if !close && !view.backdrop_clicked {
                app.modal = Some(Modal::HostKey(HostKeyCtx { host, fingerprint, old, params }));
            }
            view.rect
        }
    }
}

fn apply_confirm(app: &mut GuiApp, kind: &ConfirmKind) {
    match kind {
        ConfirmKind::ClearJournal => app.journal.clear(),
        ConfirmKind::DisableFw => app.send_op(Pending::Disable, Op::UfwDisable),
        ConfirmKind::DeleteRule { index } => {
            app.send_op(Pending::DeleteRule, Op::UfwDeleteRule { index: *index });
        }
        ConfirmKind::StopF2b => app.send_op(
            Pending::Service(ServiceAction::Stop),
            Op::F2bServiceAction { action: ServiceAction::Stop },
        ),
        ConfirmKind::RestartF2b => app.send_op(
            Pending::Service(ServiceAction::Restart),
            Op::F2bServiceAction { action: ServiceAction::Restart },
        ),
        ConfirmKind::StopUfw => app.send_op(
            Pending::UfwService(ServiceAction::Stop),
            Op::UfwServiceAction { action: ServiceAction::Stop },
        ),
        ConfirmKind::RestartUfw => app.send_op(
            Pending::UfwService(ServiceAction::Restart),
            Op::UfwServiceAction { action: ServiceAction::Restart },
        ),
        ConfirmKind::MaintSelection { items } => app.maint_start_items(items.clone()),
        ConfirmKind::Install { service } => app.install_start(*service),
        ConfirmKind::F2bPolicy => app.f2b_policy_apply(),
        ConfirmKind::StopClamav { unit } => app.send_op(
            Pending::ClamService {
                unit: unit.clone(),
                action: ServiceAction::Stop,
            },
            Op::ClamServiceAction {
                unit: unit.clone(),
                action: ServiceAction::Stop,
            },
        ),
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{HostKeyCtx, Modal};
    use crate::config::{AppConfig, ThemeKind};
    use crate::worker::WorkerHandle;
    use bastion_core::ssh::{SshAuth, SshParams};
    use egui::Vec2;

    fn hostkey_modal() -> Modal {
        let params = SshParams {
            host: "vps.exemple.org".into(),
            port: 22,
            user: "admin".into(),
            auth: SshAuth::Password("secret".into()),
            expected_fingerprint: None,
            use_sudo: true,
            sudo_password: None,
        };
        Modal::HostKey(HostKeyCtx {
            host: params.host.clone(),
            fingerprint: "SHA256:Zx9Q2mK4pLw8Tn3vB6cYd1sFgH0jRlE7uA5oPxNiMk".into(),
            old: None,
            params,
        })
    }

    /// La modale de clé d'hôte doit tenir dans la fenêtre et garder la même
    /// taille d'une image à l'autre. Sa rangée d'actions, posée directement
    /// dans le flux vertical, réclamait toute la hauteur libre : la modale
    /// grandissait alors de ~40 px par image jusqu'à remplir l'écran.
    #[test]
    fn modale_cle_hote_tient_dans_la_fenetre() {
        for (w, h) in [(1130.0, 898.0), (620.0, 900.0), (480.0, 360.0)] {
            let ctx = egui::Context::default();
            crate::fonts::install(&ctx);
            let p = Palette::new(ThemeKind::Light);
            let mut app = GuiApp::build(&ctx, AppConfig::default(), WorkerHandle::inert());
            let mut rects: Vec<egui::Rect> = Vec::new();
            for i in 0..6 {
                ctx.begin_pass(egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(w, h),
                    )),
                    time: Some(i as f64 * 0.25),
                    ..Default::default()
                });
                let modal = hostkey_modal();
                let rect = render(&mut app, &ctx, &p, modal);
                let mut output = ctx.end_pass();
                output.textures_delta.clear();
                rects.push(rect);
            }

            // Les deux premières images servent à egui de passe de
            // dimensionnement (la zone apparaît avec une taille estimée).
            let stable = &rects[2..];
            let first = stable[0].size();
            for r in stable {
                assert!(
                    (r.height() - first.y).abs() < 0.5 && (r.width() - first.x).abs() < 0.5,
                    "taille de modale instable en {w}×{h} : {first:?} puis {:?}",
                    r.size()
                );
            }
            let r = *stable.last().unwrap();
            assert!(
                r.top() >= 0.0 && r.bottom() <= h && r.left() >= 0.0 && r.right() <= w,
                "modale hors fenêtre en {w}×{h} : {r:?}"
            );
            assert!(
                r.height() < h - 60.0,
                "modale trop haute en {w}×{h} : {:?} pour une fenêtre de {h} px",
                r.size()
            );
        }
    }
}
