//! "Ayuda" tab: quick reference for Studio. The step-by-step tutorial comes later.

use egui::RichText;

const SHORTCUTS: [(&str, &str); 9] = [
    ("Ctrl+Z", "Deshacer"),
    ("Ctrl+Shift+Z / Ctrl+Y", "Rehacer"),
    ("Ctrl+S", "Guardar"),
    ("WASD / flechas", "Mover al jugador (en Play)"),
    ("Espacio", "Saltar (en Play)"),
    ("E", "Interactuar con lo que tienes cerca (en Play)"),
    (
        "Mando",
        "Palanca o cruceta para moverte, A para saltar (en Play)",
    ),
    (
        "Arrastrar en la vista",
        "Girar (3D) o desplazar (2D) la cámara",
    ),
    ("Rueda del ratón", "Acercar / alejar"),
];

pub fn ui(ui: &mut egui::Ui) {
    ui.heading("Cómo usar Orbit Engine Studio");
    ui.add_space(6.0);

    section(
        ui,
        "Pestañas",
        &[
            "Escena: la vista del juego, la lista de entidades y el inspector para editarlas.",
            "Elementos: los personajes y objetos de tu juego y sus imágenes.",
            "Ideas: el tablero donde anotas qué quieres que tenga el juego.",
            "Agentes: las IA que puede usar el asistente.",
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
            "Todo cambio se puede deshacer con ↩ Deshacer o Ctrl+Z.",
        ],
    );
    section(
        ui,
        "Reglas del juego",
        &[
            "Las reglas dicen qué pasa en el juego: «Cuando el héroe toque una moneda: borrar \
             lo tocado, sumar 1 a monedas».",
            "«Añadir regla» elige cuándo (al empezar, al tocar algo, al pulsar E cerca de \
             alguien, cada tantos segundos, cuando una variable llega a un valor…) y qué hacer.",
            "Las variables guardan números del juego, como monedas o llaves. Créalas en \
             «Variables» y úsalas en las reglas.",
            "«Vida» en el inspector hace que algo pueda recibir daño. Los peligros le quitan 1.",
            "Mientras juegas, la barra de abajo muestra las variables y tu vida.",
        ],
    );
    section(
        ui,
        "Varias escenas",
        &[
            "Un juego puede tener varias escenas (niveles, habitaciones, una pantalla final). \
             Van todas en la misma carpeta y comparten assets/.",
            "En «Escenas del juego», «Nueva escena…» crea otra y la abre. Haz clic en una \
             escena para abrirla.",
            "La regla «ir a otra escena» pasa a esa escena. «Aparecer en» pone al jugador sobre \
             algo de la otra escena, por ejemplo una puerta.",
            "Marca qué se conserva al cambiar de escena: variables como monedas, o la vida del \
             jugador.",
            "«Usar como inicio» elige la primera escena del juego. «▶ Probar juego» juega desde \
             ahí; Reset vuelve a la escena que editabas.",
            "Estos ajustes se guardan al instante en proyecto.orbit y no se deshacen con Deshacer.",
        ],
    );
    section(
        ui,
        "Controles",
        &[
            "En Controles (panel de Escena) ves las teclas, el ratón y el mando de cada acción: \
             moverse, saltar, atacar, interactuar y pausa.",
            "＋ añade una tecla: pulsa la que quieras, un botón del mando o haz clic sobre la \
             escena. Una tecla con × se quita; Restablecer vuelve a las de siempre.",
            "Crea acciones tuyas (correr, disparar…) con «Añadir acción» y úsalas en la regla \
             «Al pulsar un control».",
        ],
    );
    section(
        ui,
        "Guardar y cargar partida",
        &[
            "En las reglas, «guardar la partida» y «cargar la partida» guardan y recuperan el \
             progreso del jugador. Puedes dejar la ranura vacía (usa la ranura 1) o escribir \
             otro nombre, como 2 o auto.",
            "En «Escenas del juego», marca «Guardar la partida al cambiar de escena» para que \
             el juego guarde solo en la ranura auto cada vez que entras en otra escena.",
            "▶ Play y ▶ Probar juego guardan y cargan de verdad (guarda la escena antes). \
             ⟲ Reset vuelve a la escena que editabas y no borra las partidas guardadas.",
            "En «Escenas del juego» ves qué ranuras están guardadas y puedes pulsar «Borrar \
             partidas guardadas» para probar desde cero.",
            "Las partidas se guardan en tu carpeta de datos de usuario \
             (OrbitEngine/games/<tu_juego>/saves), nunca junto a los archivos de tu juego.",
        ],
    );
    section(
        ui,
        "Elementos compartidos",
        &[
            "En Elementos, «Compartir con todas las escenas» guarda el elemento en elementos.dsl, \
             junto a la escena. Un cambio en él se ve en todos los niveles.",
            "En otra escena, «Usar los elementos compartidos del juego» los trae. Las escenas \
             nuevas ya los usan.",
            "Cada copia conserva sus propios ajustes, como siempre.",
            "Un elemento compartido que usan otras escenas no se borra hasta que quites allí \
             sus copias.",
        ],
    );
    section(
        ui,
        "Elementos e imágenes",
        &[
            "Un elemento (héroe, enemigo, moneda…) se define una vez y se coloca muchas veces: \
             cada copia sigue los cambios del elemento.",
            "Guarda la escena primero: las imágenes van en la carpeta assets/ junto a ella.",
            "Importar… copia imágenes PNG a assets/. Una tira de cuadros iguales es una animación.",
            "«Crear elemento» junto a una imagen crea un elemento que la usa.",
            "«Colocar en la escena» (o ➕ Añadir → Elementos del juego) agrega una copia.",
            "Lo que cambies en una copia es solo suyo; «Igual que el elemento» lo deshace.",
            "Si falta una imagen, la entidad se dibuja con su color y la barra de estado avisa.",
        ],
    );
    section(
        ui,
        "Modelos 3D",
        &[
            "Importar… también acepta modelos 3D .glb; «Crear elemento» junto a un modelo lo usa.",
            "En el inspector, «Modelo 3D» elige qué modelo se ve. El cuerpo sigue siendo la \
             figura: con ella choca y se apoya.",
            "«Ajustar el cuerpo al modelo» le da al cuerpo las proporciones del modelo.",
            "Si no tienes un modelo, pídeselo al asistente: lo crea con Sculta y lo guarda en \
             assets/.",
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
        "Abrir y guardar",
        &[
            "📂 Abrir… abre otra escena (.dsl). Si tienes cambios sin guardar, te avisa antes.",
            "💾 Guardar (o Ctrl+S) escribe el archivo .dsl. El * indica cambios sin guardar.",
            "Si alguien (por ejemplo un agente de IA) cambia el archivo, Studio lo recarga solo. \
             Si tienes cambios sin guardar, te pregunta antes.",
        ],
    );
    section(
        ui,
        "Asistente de IA",
        &[
            "En Agentes, «Agregar conexión» conecta una IA con tu propia clave (el servicio \
             cobra el uso) o una que corre en tu computadora.",
            "El botón «Asistente» abre el panel: escribe tu pedido y pulsa Enviar.",
            "La IA solo puede tocar tu juego. «Detener» la frena y «Deshacer estos cambios» \
             quita lo que hizo. Guardar siempre lo haces tú.",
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
