use std::path::Path;

use egui::{Color32, Pos2, Rect, Sense, Stroke, Vec2};

use crate::i18n::{t, tf};
use crate::theme;

/// Category of an intent card on the planning board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardKind {
    Entidad,
    Regla,
    Estética,
}

impl CardKind {
    pub const ALL: [CardKind; 3] = [CardKind::Entidad, CardKind::Regla, CardKind::Estética];

    pub fn label(self) -> &'static str {
        match self {
            CardKind::Entidad => t("Entity", "Entidad"),
            CardKind::Regla => t("Rule", "Regla"),
            CardKind::Estética => t("Style", "Estética"),
        }
    }

    pub fn color(self) -> Color32 {
        match self {
            CardKind::Entidad => theme::IDEA_ENTIDAD,
            CardKind::Regla => theme::IDEA_REGLA,
            CardKind::Estética => theme::IDEA_ESTETICA,
        }
    }
}

/// A single node on the Intent Board.
#[derive(Debug, Clone, PartialEq)]
pub struct IntentCard {
    pub id: String,
    pub title: String,
    pub description: String,
    pub kind: CardKind,
    pub pos: [f32; 2],
}

/// Directed connection between two intent cards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntentLink {
    pub from: String,
    pub to: String,
}

/// Interactive 2D node board for authoring game intent and exporting compact IR.
#[derive(Debug, Clone)]
pub struct IntentBoard {
    pub cards: Vec<IntentCard>,
    pub links: Vec<IntentLink>,
    pub pan: [f32; 2],
    pub zoom: f32,
    pub linking_from: Option<String>,
    next_id: usize,
    new_title: String,
    new_description: String,
    new_kind: CardKind,
    last_status: Option<String>,
}

impl Default for IntentBoard {
    fn default() -> Self {
        Self::new()
    }
}

impl IntentBoard {
    /// Creates an `IntentBoard` pre-populated with starter cards so the board is immediately usable.
    pub fn new() -> Self {
        Self {
            cards: vec![
                IntentCard {
                    id: "c1".to_string(),
                    title: "Player".to_string(),
                    description: t(
                        "Jumps and moves across platforms",
                        "Salta y se mueve en plataformas",
                    )
                    .to_string(),
                    kind: CardKind::Entidad,
                    pos: [24.0, 30.0],
                },
                IntentCard {
                    id: "c2".to_string(),
                    title: t("Goal", "Meta").to_string(),
                    description: t(
                        "Reach the goal without falling",
                        "Alcanzar objetivo sin caer",
                    )
                    .to_string(),
                    kind: CardKind::Regla,
                    pos: [240.0, 120.0],
                },
            ],
            links: vec![IntentLink {
                from: "c1".to_string(),
                to: "c2".to_string(),
            }],
            pan: [0.0, 0.0],
            zoom: 1.0,
            linking_from: None,
            next_id: 3,
            new_title: String::new(),
            new_description: String::new(),
            new_kind: CardKind::Entidad,
            last_status: None,
        }
    }

    /// Creates an empty `IntentBoard`.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn empty() -> Self {
        Self {
            cards: Vec::new(),
            links: Vec::new(),
            pan: [0.0, 0.0],
            zoom: 1.0,
            linking_from: None,
            next_id: 1,
            new_title: String::new(),
            new_description: String::new(),
            new_kind: CardKind::Entidad,
            last_status: None,
        }
    }

    /// Adds a new card and returns its generated ID.
    pub fn add_card(
        &mut self,
        title: String,
        description: String,
        kind: CardKind,
        pos: [f32; 2],
    ) -> String {
        let id = format!("c{}", self.next_id);
        self.next_id += 1;
        self.cards.push(IntentCard {
            id: id.clone(),
            title,
            description,
            kind,
            pos,
        });
        id
    }

    /// Deletes a card by ID along with any connected links.
    pub fn delete_card(&mut self, id: &str) {
        self.cards.retain(|c| c.id != id);
        self.links.retain(|l| l.from != id && l.to != id);
        if self.linking_from.as_deref() == Some(id) {
            self.linking_from = None;
        }
    }

    /// Adds a directed link if both endpoints exist, are distinct, and the link is not a duplicate.
    pub fn add_link(&mut self, from: &str, to: &str) -> bool {
        if from == to {
            return false;
        }
        let has_from = self.cards.iter().any(|c| c.id == from);
        let has_to = self.cards.iter().any(|c| c.id == to);
        if !has_from || !has_to {
            return false;
        }
        if self.links.iter().any(|l| l.from == from && l.to == to) {
            return false;
        }
        self.links.push(IntentLink {
            from: from.to_string(),
            to: to.to_string(),
        });
        true
    }

    /// Serializes the board into a compact, deterministic Intermediate Representation (IR).
    pub fn export_ir(&self) -> String {
        let mut out = String::new();
        for card in &self.cards {
            let title = sanitize_inline(&card.title);
            let desc = sanitize_inline(&card.description);
            out.push_str(&format!(
                "CARD {} [{}] \"{}\": {}\n",
                card.id,
                card.kind.label(),
                title,
                desc
            ));
        }
        for link in &self.links {
            out.push_str(&format!("LINK {} -> {}\n", link.from, link.to));
        }
        out
    }

    /// Writes `export_ir()` to `path`.
    pub fn export_ir_to_file(&self, path: impl AsRef<Path>) -> std::io::Result<()> {
        std::fs::write(path, self.export_ir())
    }

    /// Renders the interactive Intent Board inside the given `egui::Ui`.
    pub fn ui(&mut self, ui: &mut egui::Ui, export_path: &Path) {
        ui.heading(t("Idea board", "Tablero de Intención"));
        ui.separator();

        // Card creation bar
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("intent_new_kind")
                .selected_text(self.new_kind.label())
                .width(86.0)
                .show_ui(ui, |ui| {
                    for kind in CardKind::ALL {
                        ui.selectable_value(&mut self.new_kind, kind, kind.label());
                    }
                });

            ui.add(
                egui::TextEdit::singleline(&mut self.new_title)
                    .hint_text(t("Title...", "Título..."))
                    .desired_width(120.0),
            );
        });

        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.new_description)
                    .hint_text(t("Short description...", "Descripción breve..."))
                    .desired_width(150.0),
            );
            if ui.button(t("+ Card", "+ Tarjeta")).clicked() {
                let title = if self.new_title.trim().is_empty() {
                    format!("{} {}", self.new_kind.label(), self.next_id)
                } else {
                    self.new_title.trim().to_string()
                };
                let desc = self.new_description.trim().to_string();
                let offset = (self.cards.len() as f32) * 24.0;
                let pos = [-self.pan[0] + 30.0 + offset, -self.pan[1] + 30.0 + offset];
                self.add_card(title, desc, self.new_kind, pos);
                self.new_title.clear();
                self.new_description.clear();
            }
        });

        ui.horizontal(|ui| {
            if ui
                .button(t("Export ideas (IR)", "Exportar Intención (IR)"))
                .clicked()
            {
                match self.export_ir_to_file(export_path) {
                    Ok(()) => {
                        self.last_status = Some(tf!(
                            "Exported to {}",
                            "Exportado a {}",
                            export_path.display()
                        ));
                    }
                    Err(err) => {
                        self.last_status = Some(format!("Error: {err}"));
                    }
                }
            }
            if ui.button(t("Center", "Centrar")).clicked() {
                self.pan = [0.0, 0.0];
                self.zoom = 1.0;
            }
        });

        if let Some(src) = self.linking_from.clone() {
            ui.horizontal(|ui| {
                ui.colored_label(
                    theme::BRAND,
                    tf!(
                        "Connecting from {src} — click the target",
                        "Conectando desde {src} — clic en destino"
                    ),
                );
                if ui.small_button(t("Cancel", "Cancelar")).clicked() {
                    self.linking_from = None;
                }
            });
        } else if let Some(status) = &self.last_status {
            ui.small(status);
        }

        ui.separator();

        // Interactive 2D canvas
        let avail = ui.available_size();
        let canvas_size = Vec2::new(avail.x.max(120.0), avail.y.max(160.0));
        let (canvas_rect, canvas_response) =
            ui.allocate_exact_size(canvas_size, Sense::click_and_drag());

        let painter = ui.painter_at(canvas_rect);
        painter.rect_filled(canvas_rect, 4.0, theme::SUNKEN);
        painter.rect_stroke(
            canvas_rect,
            4.0,
            Stroke::new(1.0_f32, theme::LINE),
            egui::StrokeKind::Inside,
        );

        // Zoom with scroll wheel when hovering canvas
        if canvas_response.hovered() {
            let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll_y.abs() > 0.0 {
                let factor = (1.0 + scroll_y * 0.0015).clamp(0.8, 1.25);
                self.zoom = (self.zoom * factor).clamp(0.4, 2.5);
            }
        }

        // Pan by dragging the canvas background
        if canvas_response.dragged() {
            let delta = canvas_response.drag_delta();
            self.pan[0] += delta.x / self.zoom;
            self.pan[1] += delta.y / self.zoom;
        }

        let card_base_size = Vec2::new(165.0, 82.0);
        let zoom = self.zoom;
        let origin = canvas_rect.min;
        let pan = Vec2::new(self.pan[0], self.pan[1]);

        let world_to_screen = |p: [f32; 2]| -> Pos2 {
            origin + Vec2::new((p[0] + pan.x) * zoom, (p[1] + pan.y) * zoom)
        };

        // Draw existing links behind cards
        for link in &self.links {
            let from_card = self.cards.iter().find(|c| c.id == link.from);
            let to_card = self.cards.iter().find(|c| c.id == link.to);
            if let (Some(a), Some(b)) = (from_card, to_card) {
                let a_center = world_to_screen(a.pos) + card_base_size * (0.5 * zoom);
                let b_center = world_to_screen(b.pos) + card_base_size * (0.5 * zoom);
                draw_arrow(&painter, a_center, b_center, theme::MUTED);
            }
        }

        // Draw preview arrow while linking
        if let Some(src_id) = &self.linking_from {
            if let Some(src_card) = self.cards.iter().find(|c| &c.id == src_id) {
                if let Some(pointer) = ui.input(|i| i.pointer.hover_pos()) {
                    let a_center = world_to_screen(src_card.pos) + card_base_size * (0.5 * zoom);
                    draw_arrow(&painter, a_center, pointer, theme::BRAND);
                }
            }
        }

        // Render and interact with each card
        let mut delete_id: Option<String> = None;
        let mut complete_link_to: Option<String> = None;
        let mut start_link_from: Option<String> = None;

        for card in &mut self.cards {
            let top_left = world_to_screen(card.pos);
            let size = card_base_size * zoom;
            let card_rect = Rect::from_min_size(top_left, size);

            if !canvas_rect.intersects(card_rect) {
                continue;
            }

            let card_resp = ui.interact(
                card_rect,
                ui.make_persistent_id(format!("intent_card_{}", card.id)),
                Sense::click_and_drag(),
            );

            if card_resp.dragged() {
                let d = card_resp.drag_delta();
                card.pos[0] += d.x / zoom;
                card.pos[1] += d.y / zoom;
            }

            if card_resp.clicked() && self.linking_from.is_some() {
                complete_link_to = Some(card.id.clone());
            }

            let is_source = self.linking_from.as_deref() == Some(card.id.as_str());
            let accent = card.kind.color();
            let bg = theme::SURFACE;
            let border = if is_source {
                Stroke::new(2.0_f32, theme::BRAND)
            } else {
                Stroke::new(1.5_f32, accent)
            };

            painter.rect_filled(card_rect, 6.0 * zoom, bg);
            painter.rect_stroke(card_rect, 6.0 * zoom, border, egui::StrokeKind::Inside);

            // Header strip
            let header_h = 20.0 * zoom;
            let header_rect = Rect::from_min_size(top_left, Vec2::new(size.x, header_h));
            painter.rect_filled(header_rect, 4.0 * zoom, accent.gamma_multiply(0.12));

            let font_small = egui::FontId::proportional((11.0 * zoom).max(8.0));
            let font_body = egui::FontId::proportional((10.5 * zoom).max(8.0));

            painter.text(
                top_left + Vec2::new(6.0 * zoom, 3.0 * zoom),
                egui::Align2::LEFT_TOP,
                format!("[{}] {}", card.kind.label(), card.id),
                font_small.clone(),
                theme::INK,
            );

            painter.text(
                top_left + Vec2::new(6.0 * zoom, header_h + 4.0 * zoom),
                egui::Align2::LEFT_TOP,
                &card.title,
                egui::FontId::proportional((12.5 * zoom).max(9.0)),
                theme::INK,
            );

            if !card.description.is_empty() {
                painter.text(
                    top_left + Vec2::new(6.0 * zoom, header_h + 22.0 * zoom),
                    egui::Align2::LEFT_TOP,
                    truncate_chars(&card.description, 26),
                    font_body,
                    theme::MUTED,
                );
            }

            // Card action buttons (Link & Delete) in bottom-right corner
            let btn_h = 18.0 * zoom;
            let btn_w = 22.0 * zoom;
            let del_rect = Rect::from_min_size(
                Pos2::new(
                    card_rect.max.x - btn_w - 4.0 * zoom,
                    card_rect.max.y - btn_h - 4.0 * zoom,
                ),
                Vec2::new(btn_w, btn_h),
            );
            let link_rect = Rect::from_min_size(
                Pos2::new(del_rect.min.x - btn_w - 4.0 * zoom, del_rect.min.y),
                Vec2::new(btn_w, btn_h),
            );

            let link_resp = ui.interact(
                link_rect,
                ui.make_persistent_id(format!("intent_link_btn_{}", card.id)),
                Sense::click(),
            );
            painter.rect_filled(link_rect, 3.0, theme::SUNKEN);
            painter.text(
                link_rect.center(),
                egui::Align2::CENTER_CENTER,
                "->",
                font_small.clone(),
                theme::INK,
            );
            if link_resp.clicked() {
                if self.linking_from.is_some() {
                    complete_link_to = Some(card.id.clone());
                } else {
                    start_link_from = Some(card.id.clone());
                }
            }

            let del_resp = ui.interact(
                del_rect,
                ui.make_persistent_id(format!("intent_del_btn_{}", card.id)),
                Sense::click(),
            );
            painter.rect_filled(del_rect, 3.0, theme::DANGER);
            painter.text(
                del_rect.center(),
                egui::Align2::CENTER_CENTER,
                "X",
                font_small,
                theme::SURFACE,
            );
            if del_resp.clicked() {
                delete_id = Some(card.id.clone());
            }
        }

        if let Some(to_id) = complete_link_to {
            if let Some(from_id) = self.linking_from.take() {
                self.add_link(&from_id, &to_id);
            }
        } else if let Some(from_id) = start_link_from {
            self.linking_from = Some(from_id);
        }

        if let Some(id) = delete_id {
            self.delete_card(&id);
        }
    }
}

fn sanitize_inline(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let prefix: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{prefix}…")
    } else {
        prefix
    }
}

fn draw_arrow(painter: &egui::Painter, from: Pos2, to: Pos2, color: Color32) {
    let stroke = Stroke::new(1.8_f32, color);
    painter.line_segment([from, to], stroke);

    let dir = (to - from).normalized();
    if dir.length_sq() > 0.0 {
        let perp = Vec2::new(-dir.y, dir.x);
        let tip = to - dir * 10.0;
        let head_len = 8.0;
        let head_w = 4.5;
        painter.line_segment([tip, tip - dir * head_len + perp * head_w], stroke);
        painter.line_segment([tip, tip - dir * head_len - perp * head_w], stroke);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_ir_is_compact_and_deterministic() {
        let mut board = IntentBoard::empty();
        let c1 = board.add_card(
            "Player".to_string(),
            "Jumper\nwith  gravity".to_string(),
            CardKind::Entidad,
            [0.0, 0.0],
        );
        let c2 = board.add_card(
            "Goal".to_string(),
            "Win on touch".to_string(),
            CardKind::Regla,
            [120.0, 40.0],
        );
        let _c3 = board.add_card(
            "Neon".to_string(),
            "Dark background".to_string(),
            CardKind::Estética,
            [240.0, 80.0],
        );
        assert!(board.add_link(&c1, &c2));
        // Duplicate or self-link is rejected
        assert!(!board.add_link(&c1, &c2));
        assert!(!board.add_link(&c1, &c1));

        let ir1 = board.export_ir();
        let ir2 = board.export_ir();
        assert_eq!(ir1, ir2);

        let expected = "\
CARD c1 [Entidad] \"Player\": Jumper with gravity
CARD c2 [Regla] \"Goal\": Win on touch
CARD c3 [Estética] \"Neon\": Dark background
LINK c1 -> c2
";
        assert_eq!(ir1, expected);
    }
}
