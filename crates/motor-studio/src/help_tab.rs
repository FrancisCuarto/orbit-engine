//! "Ayuda" tab: quick reference for Studio. The step-by-step tutorial comes later.

use egui::RichText;

const SHORTCUTS: [(&str, &str); 7] = [
    ("Ctrl+Z", "Deshacer"),
    ("Ctrl+Shift+Z / Ctrl+Y", "Rehacer"),
    ("Ctrl+S", "Guardar"),
    ("WASD / flechas", "Mover al jugador (en Play)"),
    ("Espacio", "Saltar (en Play)"),
    (
        "Arrastrar en la vista",
        "Girar (3D) o desplazar (2D) la cámara",
    ),
    ("Rueda del ratón", "Acercar / alejar"),
];

pub fn ui(ui: &mut egui::Ui) {
    ui.heading("Cómo usar AIFENGINE Studio");
    ui.add_space(6.0);

    section(
        ui,
        "Pestañas",
        &[
            "Escena: la vista del juego, la lista de entidades y el inspector para editarlas.",
            "Ideas: el tablero donde anotas qué quieres que tenga el juego.",
            "Ayuda: esta página.",
        ],
    );
    section(
        ui,
        "Editar la escena",
        &[
            "Haz clic en una entidad (en la vista o en la lista) para seleccionarla.",
            "Cambia su posición, tamaño, color o comportamiento en el inspector.",
            "➕ Añadir crea entidades listas para usar: jugador, plataforma móvil, meta, peligro…",
            "En «Reglas del juego» decides qué pasa al tocar la meta, un peligro o al caerse.",
            "Todo cambio se puede deshacer con ↩ Deshacer o Ctrl+Z.",
        ],
    );
    section(
        ui,
        "Probar el juego",
        &[
            "▶ Play arranca el juego; mientras juegas no se puede editar.",
            "⟲ Reset vuelve la escena exactamente a como estaba antes de Play.",
            "⏭ Paso avanza un instante, útil para ver un choque en detalle.",
        ],
    );
    section(
        ui,
        "Guardar",
        &[
            "💾 Guardar (o Ctrl+S) escribe el archivo .dsl. El * indica cambios sin guardar.",
            "Si alguien (por ejemplo un agente de IA) cambia el archivo, Studio lo recarga solo. \
             Si tienes cambios sin guardar, te pregunta antes.",
        ],
    );
    section(
        ui,
        "Hablar con la IA",
        &[
            "📌 Nota para la IA (en el inspector) deja un comentario sobre una entidad.",
            "En la pestaña Ideas, «Exportar» guarda el tablero para que la IA lo lea.",
            "Las notas se guardan junto al archivo de escena (pin_feedback.json, intent.ir.txt).",
        ],
    );

    ui.add_space(8.0);
    ui.label(RichText::new("Atajos").strong());
    egui::Grid::new("help_shortcuts")
        .striped(true)
        .num_columns(2)
        .show(ui, |ui| {
            for (keys, action) in SHORTCUTS {
                ui.monospace(keys);
                ui.label(action);
                ui.end_row();
            }
        });

    ui.add_space(8.0);
    ui.label("Guía completa: docs/studio.md en la carpeta del proyecto.");
}

fn section(ui: &mut egui::Ui, title: &str, lines: &[&str]) {
    ui.add_space(6.0);
    ui.label(RichText::new(title).strong());
    for line in lines {
        ui.label(format!("• {line}"));
    }
}
