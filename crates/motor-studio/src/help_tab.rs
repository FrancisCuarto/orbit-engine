//! "Ayuda" tab: quick reference for Studio. The step-by-step tutorial comes later.

use egui::RichText;

use crate::i18n::t;

fn shortcuts() -> [(&'static str, &'static str); 10] {
    [
        ("Ctrl+Z", t("Undo", "Deshacer")),
        ("Ctrl+Shift+Z / Ctrl+Y", t("Redo", "Rehacer")),
        ("Ctrl+S", t("Save", "Guardar")),
        (
            t("WASD / arrows", "WASD / flechas"),
            t("Move the player (in Play)", "Mover al jugador (en Play)"),
        ),
        (
            t("Space", "Espacio"),
            t("Jump (in Play)", "Saltar (en Play)"),
        ),
        (
            "E",
            t(
                "Interact with what is near you (in Play)",
                "Interactuar con lo que tienes cerca (en Play)",
            ),
        ),
        (
            t("Gamepad", "Mando"),
            t(
                "Stick or D-pad to move, A to jump (in Play)",
                "Palanca o cruceta para moverte, A para saltar (en Play)",
            ),
        ),
        (
            t("Drag in the view", "Arrastrar en la vista"),
            t(
                "Turn (3D) or pan (2D) the camera",
                "Girar (3D) o desplazar (2D) la cámara",
            ),
        ),
        (
            t(
                "Drag with the right button",
                "Arrastrar con el botón derecho",
            ),
            t(
                "Turn the game's camera, if the game allows it (in Play)",
                "Girar la cámara del juego, si el juego lo permite (en Play)",
            ),
        ),
        (
            t("Mouse wheel", "Rueda del ratón"),
            t("Zoom in / out", "Acercar / alejar"),
        ),
    ]
}

pub fn ui(ui: &mut egui::Ui) {
    ui.heading(t(
        "How to use Orbit Engine Studio",
        "Cómo usar Orbit Engine Studio",
    ));
    ui.add_space(6.0);

    section(
        ui,
        t("Tabs", "Pestañas"),
        &[
            t(
                "Scene: the view of the game, the list of entities and the inspector to edit them.",
                "Escena: la vista del juego, la lista de entidades y el inspector para editarlas.",
            ),
            t(
                "Elements: your game's characters and objects, and their images.",
                "Elementos: los personajes y objetos de tu juego y sus imágenes.",
            ),
            t(
                "Ideas: the board where you note what you want the game to have.",
                "Ideas: el tablero donde anotas qué quieres que tenga el juego.",
            ),
            t(
                "Agents: the AIs the assistant can use.",
                "Agentes: las IA que puede usar el asistente.",
            ),
            t("Help: this page.", "Ayuda: esta página."),
        ],
    );
    section(
        ui,
        t("Editing the scene", "Editar la escena"),
        &[
            t("Click an entity (in the view or in the list) to select it.", "Haz clic en una entidad (en la vista o en la lista) para seleccionarla."),
            t("Change its position, size, color or behavior in the inspector.", "Cambia su posición, tamaño, color o comportamiento en el inspector."),
            t("➕ Add creates ready-made entities: player, moving platform, goal, hazard…", "➕ Añadir crea entidades listas para usar: jugador, plataforma móvil, meta, peligro…"),
            t("Every change can be undone with ↩ Undo or Ctrl+Z.", "Todo cambio se puede deshacer con ↩ Deshacer o Ctrl+Z."),
        ],
    );
    section(
        ui,
        t("Game rules", "Reglas del juego"),
        &[
            t("Rules say what happens in the game: “When hero touches a coin: delete the touched one, add 1 to coins”.", "Las reglas dicen qué pasa en el juego: «Cuando el héroe toque una moneda: borrar lo tocado, sumar 1 a monedas»."),
            t("“Add rule” chooses when (at the start, on touching something, on pressing E near someone, every few seconds, when a variable reaches a value…) and what to do.", "«Añadir regla» elige cuándo (al empezar, al tocar algo, al pulsar E cerca de alguien, cada tantos segundos, cuando una variable llega a un valor…) y qué hacer."),
            t("Variables hold the game's numbers, such as coins or keys. Create them in “Variables” and use them in the rules.", "Las variables guardan números del juego, como monedas o llaves. Créalas en «Variables» y úsalas en las reglas."),
            t("“Health” in the inspector lets something take damage. Hazards take away 1.", "«Vida» en el inspector hace que algo pueda recibir daño. Los peligros le quitan 1."),
            t("While you play, the bar at the bottom shows the variables and your health.", "Mientras juegas, la barra de abajo muestra las variables y tu vida."),
        ],
    );
    section(
        ui,
        t("Several scenes", "Varias escenas"),
        &[
            t("A game can have several scenes (levels, rooms, an ending screen). They all live in the same folder and share assets/.", "Un juego puede tener varias escenas (niveles, habitaciones, una pantalla final). Van todas en la misma carpeta y comparten assets/."),
            t("In “Game scenes”, “New scene…” creates another one and opens it. Click a scene to open it.", "En «Escenas del juego», «Nueva escena…» crea otra y la abre. Haz clic en una escena para abrirla."),
            t("The rule “go to another scene” switches to that scene. “Appear at” puts the player on something in the other scene, for example a door.", "La regla «ir a otra escena» pasa a esa escena. «Aparecer en» pone al jugador sobre algo de la otra escena, por ejemplo una puerta."),
            t("Tick what is kept when the scene changes: variables such as coins, or the player's health.", "Marca qué se conserva al cambiar de escena: variables como monedas, o la vida del jugador."),
            t("“Use as start” chooses the game's first scene. “▶ Play game” plays from there; Reset goes back to the scene you were editing.", "«Usar como inicio» elige la primera escena del juego. «▶ Probar juego» juega desde ahí; Reset vuelve a la escena que editabas."),
            t("These settings are saved right away in proyecto.orbit and Undo does not revert them.", "Estos ajustes se guardan al instante en proyecto.orbit y no se deshacen con Deshacer."),
        ],
    );
    section(
        ui,
        t("Controls", "Controles"),
        &[
            t("Controls (in the Scene panel) shows the keys, mouse and gamepad buttons for each action: move, jump, attack, interact and pause.", "En Controles (panel de Escena) ves las teclas, el ratón y el mando de cada acción: moverse, saltar, atacar, interactuar y pausa."),
            t("+ adds a key: press the one you want, a gamepad button, or click on the scene. A key with × can be removed; Restore goes back to the defaults.", "+ añade una tecla: pulsa la que quieras, un botón del mando o haz clic sobre la escena. Una tecla con × se quita; Restablecer vuelve a las de siempre."),
            t("Create your own actions (run, shoot…) with “Add action” and use them in the rule “When a control is pressed”.", "Crea acciones tuyas (correr, disparar…) con «Añadir acción» y úsalas en la regla «Al pulsar un control»."),
        ],
    );
    section(
        ui,
        t("Cameras", "Cámaras"),
        &[
            t("Cameras (in the Scene panel) say where the game is seen from. One can follow the player and another can stay still and show a place.", "En Cámaras (panel de Escena) eliges desde dónde se ve el juego. Una puede seguir al jugador y otra quedarse quieta enseñando un lugar."),
            t("The scene starts with the first one. A rule can switch camera or shake it.", "La escena empieza con la primera. Una regla puede cambiar de cámara o temblarla."),
        ],
    );
    section(
        ui,
        t("Saving and loading a game", "Guardar y cargar partida"),
        &[
            t("In the rules, “save the game” and “load the game” store and bring back the player's progress. You can leave the slot empty (it uses slot 1) or type another name, such as 2 or auto.", "En las reglas, «guardar la partida» y «cargar la partida» guardan y recuperan el progreso del jugador. Puedes dejar la ranura vacía (usa la ranura 1) o escribir otro nombre, como 2 o auto."),
            t("In “Game scenes”, tick “Save the game when the scene changes” so the game saves by itself in the auto slot each time you enter another scene.", "En «Escenas del juego», marca «Guardar la partida al cambiar de escena» para que el juego guarde solo en la ranura auto cada vez que entras en otra escena."),
            t("▶ Play and ▶ Play game really save and load (save the scene first). ⟲ Reset goes back to the scene you were editing and does not delete saved games.", "▶ Play y ▶ Probar juego guardan y cargan de verdad (guarda la escena antes). ⟲ Reset vuelve a la escena que editabas y no borra las partidas guardadas."),
            t("In “Game scenes” you can see which slots are saved, and press “Delete saved games” to try from scratch.", "En «Escenas del juego» ves qué ranuras están guardadas y puedes pulsar «Borrar partidas guardadas» para probar desde cero."),
            t("Saved games go in your user data folder (OrbitEngine/games/<your_game>/saves), never next to your game's files.", "Las partidas se guardan en tu carpeta de datos de usuario (OrbitEngine/games/<tu_juego>/saves), nunca junto a los archivos de tu juego."),
        ],
    );
    section(
        ui,
        t("Shared elements", "Elementos compartidos"),
        &[
            t("In Elements, “Share with all scenes” saves the element in a file (elements.dsl), next to the scene. A change to it shows up in every level.", "En Elementos, «Compartir con todas las escenas» guarda el elemento en elementos.dsl, junto a la escena. Un cambio en él se ve en todos los niveles."),
            t("In another scene, “Use the game's shared elements” brings them in. New scenes already use them.", "En otra escena, «Usar los elementos compartidos del juego» los trae. Las escenas nuevas ya los usan."),
            t("Each copy keeps its own settings, as always.", "Cada copia conserva sus propios ajustes, como siempre."),
            t("A shared element used by other scenes cannot be deleted until you remove its copies there.", "Un elemento compartido que usan otras escenas no se borra hasta que quites allí sus copias."),
        ],
    );
    section(
        ui,
        t("Elements and images", "Elementos e imágenes"),
        &[
            t("An element (hero, enemy, coin…) is defined once and placed many times: every copy follows the element's changes.", "Un elemento (héroe, enemigo, moneda…) se define una vez y se coloca muchas veces: cada copia sigue los cambios del elemento."),
            t("Save the scene first: images go in the assets/ folder next to it.", "Guarda la escena primero: las imágenes van en la carpeta assets/ junto a ella."),
            t("Import… copies PNG images to assets/. A strip of equal frames is an animation.", "Importar… copia imágenes PNG a assets/. Una tira de cuadros iguales es una animación."),
            t("“Create element” next to an image creates an element that uses it.", "«Crear elemento» junto a una imagen crea un elemento que la usa."),
            t("“Place in the scene” (or ➕ Add → Game elements) adds a copy.", "«Colocar en la escena» (o ➕ Añadir → Elementos del juego) agrega una copia."),
            t("What you change in a copy is only its own; “Same as the element” reverts it.", "Lo que cambies en una copia es solo suyo; «Igual que el elemento» lo deshace."),
            t("If an image is missing, the entity is drawn with its color and the status bar tells you.", "Si falta una imagen, la entidad se dibuja con su color y la barra de estado avisa."),
        ],
    );
    section(
        ui,
        t("3D models", "Modelos 3D"),
        &[
            t("Import… also accepts .glb 3D models; “Create element” next to a model uses it.", "Importar… también acepta modelos 3D .glb; «Crear elemento» junto a un modelo lo usa."),
            t("In the inspector, “3D model” chooses which model is shown. The body is still the shape: that is what collides and rests on things.", "En el inspector, «Modelo 3D» elige qué modelo se ve. El cuerpo sigue siendo la figura: con ella choca y se apoya."),
            t("“Fit the body to the model” gives the body the model's proportions.", "«Ajustar el cuerpo al modelo» le da al cuerpo las proporciones del modelo."),
            t("If you do not have a model, ask the assistant: it makes one with Sculta (if installed) and saves it in assets/.", "Si no tienes un modelo, pídeselo al asistente: lo crea con Sculta y lo guarda en assets/."),
        ],
    );
    section(
        ui,
        t("Sound and music", "Sonido y música"),
        &[
            t("Import… also accepts .ogg and .wav sounds. ▶ next to a sound plays it.", "Importar… también acepta sonidos .ogg y .wav. ▶ junto a un sonido lo reproduce."),
            t("“Music”, in the Scene tab, is what plays over and over while you are in that scene.", "«Música», en la pestaña Escena, es lo que suena una y otra vez mientras estás en esa escena."),
            t("“Sounds”, in the inspector, are what something makes by itself when it jumps, lands or loses health. For the rest, use a rule: “play a sound”.", "«Sonidos», en el inspector, es lo que algo hace sonar al saltar, caer al suelo o perder vida. Para lo demás usa una regla: «reproducir un sonido»."),
        ],
    );
    section(
        ui,
        t("Try the game", "Probar el juego"),
        &[
            t(
                "▶ Play starts the game; you cannot edit while playing.",
                "▶ Play arranca el juego; mientras juegas no se puede editar.",
            ),
            t(
                "⟲ Reset puts the scene back exactly as it was before Play.",
                "⟲ Reset vuelve la escena exactamente a como estaba antes de Play.",
            ),
            t(
                "⏭ Step advances one instant, useful to look at a collision in detail.",
                "⏭ Paso avanza un instante, útil para ver un choque en detalle.",
            ),
            t(
                "The music and sounds are heard with ▶ Play. ⏸ Pause stops them and ⏭ Step makes no noise.",
                "La música y los sonidos se oyen con ▶ Play. ⏸ Pausa los detiene y ⏭ Paso no hace ruido.",
            ),
        ],
    );
    section(
        ui,
        t("Opening and saving", "Abrir y guardar"),
        &[
            t("📂 Open… opens another scene (.dsl). If you have unsaved changes, it warns you first.", "📂 Abrir… abre otra escena (.dsl). Si tienes cambios sin guardar, te avisa antes."),
            t("💾 Save (or Ctrl+S) writes the .dsl file. The * means there are unsaved changes.", "💾 Guardar (o Ctrl+S) escribe el archivo .dsl. El * indica cambios sin guardar."),
            t("If someone (an AI agent, for example) changes the file, Studio reloads it by itself. If you have unsaved changes, it asks first.", "Si alguien (por ejemplo un agente de IA) cambia el archivo, Studio lo recarga solo. Si tienes cambios sin guardar, te pregunta antes."),
        ],
    );
    section(
        ui,
        t("Exporting your game", "Exportar tu juego"),
        &[
            t("📦 Export game… makes a .zip for Windows, macOS or Linux. Whoever receives it plays without Orbit Engine.", "📦 Exportar juego… crea un .zip para Windows, macOS o Linux. Quien lo reciba juega sin Orbit Engine."),
            t("It never carries your keys, notes for the AI or ideas.", "Nunca lleva tus claves, tus notas para la IA ni tus ideas."),
        ],
    );
    section(
        ui,
        t("AI assistant", "Asistente de IA"),
        &[
            t("In Agents, “Add connection” connects an AI with your own key (the service charges for its use) or one that runs on your computer.", "En Agentes, «Agregar conexión» conecta una IA con tu propia clave (el servicio cobra el uso) o una que corre en tu computadora."),
            t("The “Assistant” button opens the panel: type your request and press Send.", "El botón «Asistente» abre el panel: escribe tu pedido y pulsa Enviar."),
            t("The AI can only touch your game. “Stop” halts it and “Undo these changes” removes what it did. Saving is always up to you.", "La IA solo puede tocar tu juego. «Detener» la frena y «Deshacer estos cambios» quita lo que hizo. Guardar siempre lo haces tú."),
            t("📌 Note for the AI (in the inspector) leaves a comment about an entity.", "📌 Nota para la IA (en el inspector) deja un comentario sobre una entidad."),
            t("In the Ideas tab, “Export” saves the board so the AI can read it.", "En la pestaña Ideas, «Exportar» guarda el tablero para que la IA lo lea."),
            t("Notes are saved next to the scene file (pin_feedback.json, intent.ir.txt).", "Las notas se guardan junto al archivo de escena (pin_feedback.json, intent.ir.txt)."),
        ],
    );

    ui.add_space(8.0);
    ui.label(RichText::new(t("Shortcuts", "Atajos")).strong());
    egui::Grid::new("help_shortcuts")
        .striped(true)
        .num_columns(2)
        .show(ui, |ui| {
            for (keys, action) in shortcuts() {
                ui.monospace(keys);
                ui.label(action);
                ui.end_row();
            }
        });

    ui.add_space(8.0);
    ui.label(crate::VERSION);
    ui.hyperlink_to(
        t("Full guide", "Guía completa"),
        t(
            "https://github.com/FrancisCuarto/orbit-engine/blob/main/docs/studio.en.md",
            "https://github.com/FrancisCuarto/orbit-engine/blob/main/docs/studio.md",
        ),
    );
}

fn section(ui: &mut egui::Ui, title: &str, lines: &[&str]) {
    ui.add_space(6.0);
    ui.label(RichText::new(title).strong());
    for line in lines {
        ui.label(format!("• {line}"));
    }
}
