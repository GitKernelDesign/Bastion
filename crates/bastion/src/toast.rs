//! Notifications éphémères (toasts) : succès, erreur, information.
//! Les erreurs restent affichées jusqu'à fermeture manuelle.
//!
//! Les toasts sont ancrés au-dessus de la barre d'état et de la navigation
//! basse : ils ne recouvrent jamais un contrôle.
//!
//! Un message fermé par l'utilisateur est **mémorisé** : une actualisation
//! automatique qui reproduit la même erreur (programme absent, cible
//! injoignable) ne le réaffiche pas. Les notifications sont réarmées par une
//! action explicite — actualisation demandée, reconnexion, changement de
//! langue — ou par la prochaine erreur de nature différente.

use crate::theme::Palette;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Error,
    Info,
}

/// Action réversible proposée dans un toast (« Annuler »).
#[derive(Debug, Clone)]
pub enum ToastAction {
    Reban { jail: String, ip: String },
    Reunban { jail: String, ip: String },
}

pub struct Toast {
    kind: ToastKind,
    text: String,
    action: Option<ToastAction>,
    born: Instant,
    closed: bool,
    /// Fermé par l'utilisateur (croix ou action), par opposition à
    /// l'expiration automatique d'un succès.
    closed_by_user: bool,
}

/// Nombre de messages « fermés » mémorisés au maximum.
const MUTED_CAP: usize = 12;

#[derive(Default)]
pub struct Toasts {
    items: Vec<Toast>,
    /// Messages fermés par l'utilisateur : ils ne sont plus réaffichés à
    /// l'identique tant qu'un événement ne réarme pas les notifications
    /// (reconnexion, actualisation demandée, changement de langue).
    muted: Vec<String>,
}

impl Toasts {
    fn push(&mut self, kind: ToastKind, text: String, action: Option<ToastAction>) {
        // Pas d'empilement d'un message déjà affiché : une erreur de fond
        // relancée par l'actualisation automatique ne doit pas produire une
        // pile de doublons.
        if self.items.iter().any(|t| t.text == text) {
            return;
        }
        self.items.push(Toast {
            kind,
            text,
            action,
            born: Instant::now(),
            closed: false,
            closed_by_user: false,
        });
        // Les toasts s'empilent : on garde au plus 4 entrées lisibles.
        while self.items.len() > 4 {
            self.items.remove(0);
        }
    }

    /// Erreur remontée par une actualisation automatique : silencieuse si
    /// l'utilisateur a déjà fermé ce message. Retourne `true` si un toast a
    /// été ajouté.
    pub fn error_refresh(&mut self, text: impl Into<String>) -> bool {
        let text = text.into();
        if self.muted.contains(&text) {
            return false;
        }
        let before = self.items.len();
        self.push(ToastKind::Error, text, None);
        self.items.len() > before
    }

    /// Ferme toutes les notifications visibles (Échap) comme le ferait la
    /// croix : les messages sont ensuite mémorisés.
    /// Retourne `true` si au moins une notification était affichée.
    pub fn dismiss_all(&mut self) -> bool {
        let any = !self.items.is_empty();
        for t in &mut self.items {
            t.closed = true;
            t.closed_by_user = true;
        }
        self.retain_closed();
        any
    }

    /// Ne réaffiche plus `text` (fermeture manuelle).
    fn mute(&mut self, text: &str) {
        if self.muted.iter().any(|m| m == text) {
            return;
        }
        self.muted.push(text.to_string());
        while self.muted.len() > MUTED_CAP {
            self.muted.remove(0);
        }
    }

    /// Réarme toutes les notifications (l'état va être réexaminé).
    pub fn unmute_all(&mut self) {
        self.muted.clear();
    }

    #[cfg(test)]
    pub fn is_muted(&self, text: &str) -> bool {
        self.muted.iter().any(|m| m == text)
    }

    /// Nombre de toasts affichés (tests et captures).
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Texte du toast le plus récent.
    #[cfg(test)]
    pub fn last_text(&self) -> Option<&str> {
        self.items.last().map(|t| t.text.as_str())
    }

    /// Memoise les messages fermés par l'utilisateur, puis retire les toasts
    /// clos. Les succès expirés ne sont pas mémorisés : seul un geste
    /// explicite fait taire un message.
    fn retain_closed(&mut self) {
        let closed: Vec<String> = self
            .items
            .iter()
            .filter(|t| t.closed && t.closed_by_user)
            .map(|t| t.text.clone())
            .collect();
        for text in closed {
            self.mute(&text);
        }
        self.items.retain(|t| !t.closed);
    }

    pub fn success(&mut self, text: impl Into<String>) {
        self.push(ToastKind::Success, text.into(), None);
    }

    pub fn info(&mut self, text: impl Into<String>) {
        self.push(ToastKind::Info, text.into(), None);
    }

    pub fn error(&mut self, text: impl Into<String>) {
        self.push(ToastKind::Error, text.into(), None);
    }

    pub fn success_undo(&mut self, text: impl Into<String>, action: ToastAction) {
        self.push(ToastKind::Success, text.into(), Some(action));
    }

    /// Affiche la pile de toasts (bas-droite, au-dessus de `bottom_inset`) et
    /// gère l'expiration. Retourne les actions « Annuler » cliquées.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        p: &Palette,
        t: &crate::i18n::Tr,
        bottom_inset: f32,
    ) -> Vec<ToastAction> {
        // Expiration : succès/info disparaissent après 5 s.
        for toast in &mut self.items {
            if toast.closed {
                continue;
            }
            if matches!(toast.kind, ToastKind::Success | ToastKind::Info)
                && toast.born.elapsed() >= Duration::from_secs(5)
            {
                toast.closed = true;
            }
        }
        self.retain_closed();

        let mut actions: Vec<ToastAction> = Vec::new();

        if !self.items.is_empty() {
            let viewport = ctx.input(|i| i.viewport_rect());
            egui::Area::new(egui::Id::unique("toasts"))
                .anchor(
                    egui::Align2::RIGHT_BOTTOM,
                    egui::vec2(-16.0, -(bottom_inset + 12.0)),
                )
                .constrain_to(viewport)
                .order(egui::Order::Foreground)
                .interactable(true)
                .show(ctx, |ui| {
                    ui.set_max_width((viewport.width() - 32.0).clamp(240.0, 400.0));
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                    for toast in self.items.iter_mut().rev() {
                        render_toast(ui, p, t, toast, &mut actions);
                    }
                });
            self.retain_closed();
        }
        actions
    }
}

fn render_toast(
    ui: &mut egui::Ui,
    p: &Palette,
    t: &crate::i18n::Tr,
    toast: &mut Toast,
    actions: &mut Vec<ToastAction>,
) {
    let (tone, icon) = match toast.kind {
        ToastKind::Success => (p.success, crate::icons::CHECK_CIRCLE),
        ToastKind::Error => (p.danger, crate::icons::ERROR),
        ToastKind::Info => (p.accent, crate::icons::INFO),
    };

    let frame = egui::Frame::NONE
        .fill(p.card)
        .stroke(egui::Stroke::new(1.0, p.border))
        .corner_radius(egui::CornerRadius::same(11))
        .inner_margin(egui::Margin::same(12))
        .shadow(egui::Shadow {
            offset: [0, 4],
            blur: 18,
            spread: 0,
            color: egui::Color32::from_black_alpha(if p.dark { 110 } else { 45 }),
        });
    frame.show(ui, |ui| {
        ui.set_width((ui.ctx().input(|i| i.viewport_rect()).width() - 56.0).clamp(200.0, 360.0));
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 4.0);
                ui.horizontal(|ui| {
                    ui.label(crate::icons::icon_sz(icon, 15.0, tone));
                    ui.label(
                        egui::RichText::new(&toast.text)
                            .size(13.0)
                            .color(p.text)
                            .family(egui::FontFamily::Name("Medium".into())),
                    );
                });
                if let Some(action) = toast.action.clone() {
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(format!("↺  {}", t.undo_btn))
                                    .size(12.0)
                                    .color(p.accent)
                                    .family(egui::FontFamily::Name("Medium".into())),
                            )
                            .frame(false),
                        )
                        .on_hover_text(t.undo_tooltip)
                        .clicked()
                    {
                        actions.push(action);
                        toast.closed = true;
                        toast.closed_by_user = true;
                    }
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                if ui
                    .add(
                        egui::Button::new(
                            crate::icons::icon_sz(
                                crate::icons::CLOSE,
                                13.0,
                                p.text_secondary,
                            )
                            .family(egui::FontFamily::Name("Icon".into())),
                        )
                        .frame(false),
                    )
                    .clicked()
                {
                    toast.closed = true;
                    toast.closed_by_user = true;
                }
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn erreur_identique_non_empilee() {
        // Deux cycles d'actualisation qui échouent de la même façon : un seul
        // toast, même si l'erreur est relancée toutes les 5 s.
        let mut ts = Toasts::default();
        assert!(ts.error_refresh("programme « fail2ban-client » introuvable"));
        assert!(!ts.error_refresh("programme « fail2ban-client » introuvable"));
        assert_eq!(ts.len(), 1);
    }

    #[test]
    fn erreur_fermee_ne_revient_pas() {
        // Le scénario du rapport : l'utilisateur ferme la notification, puis
        // l'actualisation automatique reproduit la même erreur.
        let mut ts = Toasts::default();
        ts.error_refresh("programme « fail2ban-client » introuvable");
        ts.dismiss_all();
        assert!(ts.is_empty(), "le toast doit disparaître");
        assert!(ts.is_muted("programme « fail2ban-client » introuvable"));

        for _ in 0..20 {
            assert!(!ts.error_refresh("programme « fail2ban-client » introuvable"));
        }
        assert!(ts.is_empty(), "aucun retour après fermeture");
    }

    #[test]
    fn actualisation_demandee_rearme_les_notifications() {
        let mut ts = Toasts::default();
        ts.error_refresh("cible injoignable");
        ts.dismiss_all();
        assert!(!ts.error_refresh("cible injoignable"));

        ts.unmute_all();
        assert!(ts.error_refresh("cible injoignable"));
    }

    #[test]
    fn une_erreur_differente_est_toujours_notifiee() {
        let mut ts = Toasts::default();
        ts.error_refresh("programme « fail2ban-client » introuvable");
        ts.dismiss_all();
        assert!(!ts.is_muted("programme « ufw » introuvable"));
        assert!(ts.error_refresh("programme « ufw » introuvable"));
    }

    #[test]
    fn expiration_automatique_ne_rend_pas_muet() {
        // Un succès qui expire tout seul ne doit pas être mémorisé : sinon un
        // même message de succès ne s'afficherait plus jamais.
        let mut ts = Toasts::default();
        ts.success("règle ajoutée");
        ts.items[0].closed = true; // expiration, sans geste utilisateur
        ts.retain_closed();
        assert!(ts.is_empty());
        assert!(!ts.is_muted("règle ajoutée"));
        ts.success("règle ajoutée");
        assert_eq!(ts.len(), 1);
    }

    #[test]
    fn liste_des_messages_fermes_est_bornee() {
        let mut ts = Toasts::default();
        for i in 0..(MUTED_CAP * 3) {
            let msg = format!("erreur {i}");
            ts.error(msg.clone());
            ts.dismiss_all();
        }
        assert_eq!(ts.muted.len(), MUTED_CAP);
        // Les plus récents sont conservés, les plus anciens oubliés.
        assert!(ts.is_muted(&format!("erreur {}", MUTED_CAP * 3 - 1)));
        assert!(!ts.is_muted("erreur 0"));
    }

    #[test]
    fn ordre_conserve_le_dernier_message() {
        let mut ts = Toasts::default();
        ts.error("a");
        ts.error("b");
        assert_eq!(ts.last_text(), Some("b"));

        // Échap (ou la croix) ferme tout et mémorise chaque message.
        ts.dismiss_all();
        assert!(ts.is_empty());
        assert!(ts.is_muted("a") && ts.is_muted("b"));
    }
}
