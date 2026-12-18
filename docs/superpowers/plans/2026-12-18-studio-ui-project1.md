# Studio UI — Proyecto 1 (pestañas + edición de escena) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Reorganizar Orbit Engine Studio en pestañas (Escena, Ideas, Ayuda) y permitir editar la escena a mano —lista de entidades, inspector, reglas— con deshacer/rehacer y guardar, pasando toda edición por `apply_patch`.

**Architecture:** La lógica sin GPU vive en módulos puros y testeables de `motor-studio` (`edit.rs`: sesión de edición con historial y foto de Play; `patches.rs`: generación de líneas DSL; `templates.rs`: plantillas de entidades). La UI egui (`app.rs`, `scene_panel.rs`, `help_tab.rs`) solo llama a esos módulos. El núcleo gana `p <id> @shape(...)` y helpers públicos de formato.

**Tech Stack:** Rust 2021, egui/egui-wgpu/egui-winit 0.31, winit 0.30, wgpu 24, motor-core.

**Spec:** `docs/superpowers/specs/2026-12-18-studio-ui-design.md`

## Global Constraints

- Textos de la interfaz en español; guía de usuario `docs/studio.md` en español; README y referencia técnica en inglés.
- Toda modificación de la escena desde la UI pasa por `motor_core::apply_patch` (nunca mutar entidades directamente desde el inspector).
- Historial de deshacer: máximo **100** pasos.
- Atajos: Ctrl+Z deshacer; Ctrl+Shift+Z y Ctrl+Y rehacer; Ctrl+S guardar. No se disparan si un campo de texto tiene el foco (`ctx.wants_keyboard_input()`).
- Pestañas visibles en este proyecto: exactamente `Escena`, `Ideas`, `Ayuda` (Agentes llega en el proyecto 2).
- Opciones de regla en la UI: `nada | ganar | perder | reaparecer` para Meta (`goal`), Peligro (`hazard`), Caída (`oob`).
- Plantillas del menú `+`: Caja, Esfera, Rectángulo, Círculo, Jugador, Plataforma móvil, Meta, Peligro.
- Sin dependencias nuevas (sin diálogo de archivos nativo: la ruta se escribe en un campo de texto).
- No hacer commits salvo que el usuario lo pida; los "checkpoints" son `cargo test` en verde.
- CI exige `cargo fmt --all -- --check` y `cargo clippy --workspace --all-targets -- -D warnings`.

## Review Focus

- **Guardar durante una sesión de Play** debe escribir la escena previa a Play, no las posiciones simuladas → test `save_during_play_uses_pre_play_scene` (Task 2).
- **Etiquetas/ids con espacios o paréntesis** romperían el DSL → se rechazan con error legible → test `tag_with_whitespace_is_rejected` (Task 3).
- **Recargar del disco** debe vaciar deshacer/rehacer (es una nueva base) y dejar la sesión sin cambios pendientes → test `replace_world_clears_history` (Task 2).
- **Entidad seleccionada que deja de existir** (borrada, deshecha, recargada) no debe causar pánico: la selección se limpia → test `selection_cleared_when_entity_missing` (Task 2).
- **Tamaños cero o negativos** en el inspector: los campos de tamaño/radio tienen mínimo `0.01` y el generador de parches lo aplica → test `shape_patch_clamps_min_size` (Task 3).

---

### Task 1: Núcleo — cambiar forma por parche y helpers de formato públicos

**Files:**
- Modify: `crates/motor-core/src/dsl.rs`, `crates/motor-core/src/patch.rs`, `crates/motor-core/src/lib.rs`, `docs/dsl-spec.md`
- Test: `crates/motor-core/tests/gameplay_tests.rs`

**Interfaces:**
- Produces (re-exportados en `motor_core`): `pub fn fmt_f32(v: f32) -> String`, `pub fn format_hex_color(c: [f32; 4]) -> String`, `pub fn format_shape(shape: &Shape) -> String` (devuelve p. ej. `@box(1,2,1)`), y el comando de parche `p <id> @box(w,h,d)|@sphere(r)|@rect(w,h)|@circle(r)`.

- [ ] **Step 1: Write the failing test** `patch_can_change_shape` en `gameplay_tests.rs`:
  - `apply_patch(&mut w, "p goal @box(1,1,1)")` → `w.get_entity("goal").unwrap().shape == Shape::Box { size: Vec3::ONE }`.
  - `apply_patch(&mut w, "p goal @cone(1)")` → `Err`, y el mundo no cambia.
  - `format_shape(&Shape::Sphere { radius: 0.5 }) == "@sphere(0.5)"`.
- [ ] **Step 2: Run** `cargo test -p motor-core --test gameplay_tests patch_can_change_shape` → FAIL (no compila: `format_shape` no existe).
- [ ] **Step 3: Implement.** Extraer el `match` de forma de `format_entity` a `pub fn format_shape`; hacer `pub` `fmt_f32` y `format_hex_color`; `parse_shape` pasa a `pub(crate)`; en `apply_entity_patch` aceptar tokens que empiezan con `@` usando `parse_shape`. Re-exportar los tres helpers en `lib.rs`. Documentar `p <id> @shape(...)` en `docs/dsl-spec.md` §4.
- [ ] **Step 4: Run** `cargo test -p motor-core` → PASS.

---

### Task 2: Sesión de edición (historial, vista previa, foto de Play, recarga)

**Files:**
- Create: `crates/motor-studio/src/edit.rs` (tests unitarios dentro)
- Modify: `crates/motor-studio/src/main.rs` (`mod edit;`)

**Interfaces:**
- Consumes: `motor_core::{apply_patch, World}`.
- Produces:
  ```rust
  pub struct EditSession { /* world, undo: Vec<World>, redo: Vec<World>, preview_base: Option<World>, play_snapshot: Option<World>, dirty: bool */ }
  impl EditSession {
      pub const MAX_HISTORY: usize = 100;
      pub fn new(world: World) -> Self;
      pub fn world(&self) -> &World;
      pub fn world_mut(&mut self) -> &mut World;      // solo para la simulación
      pub fn apply(&mut self, patch: &str) -> Result<String, String>;   // confirma vista previa pendiente, guarda foto, limpia rehacer, dirty=true
      pub fn preview(&mut self, patch: &str) -> Result<String, String>; // aplica sin historial; guarda la base la 1ª vez
      pub fn commit_preview(&mut self);               // empuja la base de la vista previa al historial (si hubo)
      pub fn undo(&mut self) -> bool;
      pub fn redo(&mut self) -> bool;
      pub fn can_edit(&self) -> bool;                 // false durante sesión de Play
      pub fn start_play(&mut self);                   // guarda foto si no hay
      pub fn reset_play(&mut self);                   // restaura foto y la descarta
      pub fn is_play_session(&self) -> bool;
      pub fn scene_to_save(&self) -> &World;          // foto de Play si existe, si no world
      pub fn mark_saved(&mut self);
      pub fn is_dirty(&self) -> bool;
      pub fn replace_world(&mut self, world: World);  // recarga: nueva base, vacía historial, dirty=false, sin foto
  }
  pub fn valid_selection(world: &World, selected: Option<&str>) -> Option<String>;
  #[derive(Debug, PartialEq, Eq)] pub enum ReloadAction { Nothing, Reload, AskUser }
  pub fn reload_action(disk_changed: bool, dirty: bool) -> ReloadAction;
  ```

- [ ] **Step 1: Write the failing tests** (en `edit.rs`), escena base `"scene t\ne a @box(1,1,1) at(0,0,0)"`:
  - `apply_then_undo_redo`: `apply("p a at(1,0,0)")` → x=1; `undo()` → x=0 y `true`; `redo()` → x=1; `undo(); undo()` → segundo devuelve `false`.
  - `new_edit_clears_redo`: apply, undo, apply otro → `redo() == false`.
  - `history_is_capped`: 150 `apply` → como mucho 100 `undo()` devuelven `true`.
  - `failed_apply_does_not_touch_history`: `apply("p nope at(0,0,0)")` es `Err`, `is_dirty()==false`, `undo()==false`.
  - `preview_counts_as_one_step`: `preview("p a at(1,0,0)")`, `preview("p a at(2,0,0)")`, `commit_preview()` → x=2; un `undo()` → x=0.
  - `play_snapshot_and_reset`: `start_play()`, mutar `world_mut()` (mover `a` a x=5), `can_edit()==false`, `reset_play()` → x=0 y `can_edit()==true`.
  - `save_during_play_uses_pre_play_scene`: tras `start_play()` y mover a x=5, `scene_to_save()` tiene x=0.
  - `replace_world_clears_history`: apply, `replace_world(otro)` → `undo()==false`, `is_dirty()==false`, `is_play_session()==false`.
  - `selection_cleared_when_entity_missing`: `valid_selection(w, Some("a")) == Some("a")`, `valid_selection(w, Some("zz")) == None`.
  - `reload_decision`: `(false,_)→Nothing`, `(true,false)→Reload`, `(true,true)→AskUser`.
- [ ] **Step 2: Run** `cargo test -p motor-studio edit::` → FAIL (módulo vacío / no compila).
- [ ] **Step 3: Implement** `edit.rs` con las firmas de arriba. `undo`/`redo` devuelven `false` (sin efecto) cuando `!can_edit()`. `apply`/`preview` devuelven `Err("detén el juego (Reset) para editar")` si `!can_edit()`. Los errores de `apply_patch` se convierten con `to_string()`.
- [ ] **Step 4: Run** `cargo test -p motor-studio edit::` → PASS.

---

### Task 3: Generador de parches y plantillas de entidades

**Files:**
- Create: `crates/motor-studio/src/patches.rs`, `crates/motor-studio/src/templates.rs` (tests dentro)
- Modify: `crates/motor-studio/src/main.rs`

**Interfaces:**
- Consumes: `motor_core::{fmt_f32, format_hex_color, format_shape, Shape, Patrol, SceneMode, World, RuleEvent, RuleAction, parse_dsl}`.
- Produces (`patches.rs`):
  ```rust
  pub const MIN_SIZE: f32 = 0.01;
  pub fn pos_patch(id: &str, p: Vec3) -> String;            // "p id at(x,y,z)"
  pub fn rot_patch(id: &str, r: Vec3) -> String;            // "p id rot(x,y,z)"
  pub fn color_patch(id: &str, c: [f32; 4]) -> String;      // "p id col(#rrggbb)"
  pub fn shape_patch(id: &str, s: &Shape) -> String;        // dimensiones con max(MIN_SIZE)
  pub fn component_patch(id: &str, comp: &str, on: bool) -> String; // "p id +dyn" / "p id -dyn"
  pub fn patrol_patch(id: &str, p: &Patrol) -> String;      // "p id +patrol(x,y,z..x,y,z v=s)"
  pub fn tag_patch(id: &str, tag: &str, on: bool) -> Result<String, String>; // valida
  pub fn delete_patch(id: &str) -> String;                  // "d id"
  pub fn rule_patch(event: RuleEvent, action: Option<RuleAction>) -> String; // "on goal -> win" / "on goal -> none"
  ```
  (`templates.rs`):
  ```rust
  #[derive(Clone, Copy, Debug, PartialEq, Eq)]
  pub enum EntityTemplate { Box, Sphere, Rect, Circle, Player, MovingPlatform, Goal, Hazard }
  impl EntityTemplate {
      pub const ALL: [EntityTemplate; 8];
      pub fn label(self) -> &'static str;     // "Caja", "Esfera", "Rectángulo", "Círculo", "Jugador", "Plataforma móvil", "Meta", "Peligro"
      pub fn id_prefix(self) -> &'static str; // "box","sphere","rect","circle","player","plat","goal","hazard"
      pub fn add_patch(self, id: &str, at: Vec3) -> String; // línea "e ..."
  }
  pub fn next_free_id(world: &World, prefix: &str) -> String; // prefix1, prefix2, ... primer libre
  ```

- [ ] **Step 1: Write the failing tests:**
  - `patches_roundtrip_through_apply_patch`: sobre una escena con `e a @box(1,1,1) at(0,0,0)`, aplicar `pos_patch("a", Vec3::new(1.5,2.0,0.0))`, `rot_patch`, `color_patch("a",[1.0,0.0,0.0,1.0])`, `component_patch("a","dyn",true)`, `patrol_patch(...)` y verificar el estado resultante con `apply_patch` real; `pos_patch("a", Vec3::new(1.5,2.0,0.0)) == "p a at(1.5,2,0)"`.
  - `shape_patch_clamps_min_size`: `shape_patch("a", &Shape::Box{size: Vec3::new(0.0,-1.0,2.0)}) == "p a @box(0.01,0.01,2)"`.
  - `tag_with_whitespace_is_rejected`: `tag_patch("a","mi tag",true)` es `Err`; también `"x(y"`, `""` y tags que empiezan con `+`/`-`; `tag_patch("a","enemigo",true) == Ok("p a +enemigo")`.
  - `rule_patch_lines`: `rule_patch(RuleEvent::Goal, Some(RuleAction::Win)) == "on goal -> win"`; `rule_patch(RuleEvent::Oob, None) == "on oob -> none"`.
  - `templates_are_valid_dsl`: para cada `EntityTemplate::ALL`, `apply_patch` de `add_patch("x1", Vec3::ZERO)` sobre un mundo vacío es `Ok`; Jugador tiene `controller`, Meta tiene tag `goal`, Peligro tag `hazard`, Plataforma móvil tiene `patrol`.
  - `next_free_id_skips_taken`: con `box1` y `box2` existentes → `"box3"`; mundo vacío → `"box1"`.
- [ ] **Step 2: Run** `cargo test -p motor-studio patches:: templates::` → FAIL.
- [ ] **Step 3: Implement** ambos módulos con las firmas y valores de arriba. Valores de plantillas a criterio (tamaños ~1, colores distintos por tipo; Jugador `+dyn +col +ctrl_basic`; Plataforma móvil `+col +patrol` de `at` a `at + (3,0,0)` con `v=2`; Meta `@sphere(0.5) +static +col +goal`; Peligro `+hazard`).
- [ ] **Step 4: Run** `cargo test -p motor-studio` → PASS.

---

### Task 4: Carcasa de la app — pestañas, barra de herramientas, atajos, guardar, aviso de recarga, Ayuda

**Files:**
- Modify: `crates/motor-studio/src/app.rs`
- Create: `crates/motor-studio/src/help_tab.rs`
- Modify: `crates/motor-studio/src/main.rs`

**Interfaces:**
- Consumes: `EditSession`, `reload_action`, `ReloadAction` (Task 2); `IntentBoard::ui(&mut self, ui, export_path: &Path)` (existente).
- Produces: `enum Tab { Escena, Ideas, Ayuda }` en `app.rs`; `StudioState { session: EditSession, selected: Option<String>, tab: Tab, save_dialog: Option<String>, reload_prompt: bool, .. }` reemplazando `world`/`initial_world`; `pub fn help_tab::ui(ui: &mut egui::Ui)`.

- [ ] **Step 1: Reemplazar** `world`/`initial_world` por `session: EditSession`. Play → `session.start_play()` + `playing=true`; Pausa → `playing=false`; Paso → `start_play()` + un `step`; Reset → `session.reset_play()` (sin archivo: igual) y `playing=false`. La simulación usa `session.world_mut()`.
- [ ] **Step 2: Barra superior**: pestañas (`selectable_label`), ▶/⏸, ⏭ Paso, ⟲ Reset, ↶ ↷ (deshabilitados si no aplica), 💾 Guardar con `*` si `is_dirty()`, modo 2D/3D, estado de partida. Barra inferior: `scene_status`, tick, "Editando"/"Jugando".
- [ ] **Step 3: Atajos** (solo si `!ctx.wants_keyboard_input()`): Ctrl+Z, Ctrl+Shift+Z, Ctrl+Y, Ctrl+S. WASD/Espacio siguen igual.
- [ ] **Step 4: Guardar**: con `scene_path` → `std::fs::write(path, serialize_dsl(session.scene_to_save()))`, `mark_saved()`, actualizar `last_mtime` con el mtime nuevo (para que no dispare recarga). Sin ruta → ventana "Guardar como" con campo de texto (por defecto `escena.dsl`), Guardar/Cancelar; al guardar fija `scene_path`.
- [ ] **Step 5: Recarga**: `poll_hot_reload` usa `reload_action(disk_changed, session.is_dirty())`; `AskUser` muestra una franja "El archivo cambió en disco" con botones **Recargar** (→ `replace_world`) y **Mantener mis cambios** (→ actualiza `last_mtime` y oculta). Recarga exitosa llama `replace_world`; errores de parseo mantienen la escena y muestran el error.
- [ ] **Step 6: Pestañas Ideas y Ayuda**: Ideas muestra `IntentBoard::ui` en el panel central completo. `help_tab::ui` muestra: qué es cada pestaña, cómo editar/jugar/guardar, tabla de atajos (los de Global Constraints + WASD/flechas/Espacio), y la ruta `docs/studio.md`.
- [ ] **Step 7: Run** `cargo build -p motor-studio && cargo test -p motor-studio` → compila y PASS. (La pestaña Escena todavía usa el viewport actual; el panel lateral llega en Task 5.)

---

### Task 5: Pestaña Escena — lista de entidades, inspector, reglas, selección

**Files:**
- Create: `crates/motor-studio/src/scene_panel.rs`
- Modify: `crates/motor-studio/src/app.rs`, `crates/motor-studio/src/main.rs`

**Interfaces:**
- Consumes: `EditSession` (Task 2), `patches::*`, `EntityTemplate`, `next_free_id` (Task 3), `valid_selection` (Task 2), `PinFeedback::append_to_file` (existente).
- Produces: `pub fn scene_panel::ui(ui: &mut egui::Ui, session: &mut EditSession, selected: &mut Option<String>, status: &mut String, pin_path: &Path)`.

- [ ] **Step 1: Lista de entidades** (panel izquierdo, `SidePanel::left`, ~300 px, con scroll): filtro por texto (id o etiqueta), menú `+` con `EntityTemplate::ALL` → `apply(add_patch(next_free_id(..), Vec3::ZERO))` y selecciona la nueva. Al inicio de cada frame: `*selected = valid_selection(session.world(), selected.as_deref())`.
- [ ] **Step 2: Inspector** de la entidad seleccionada: id y tipo de forma (solo lectura), dimensiones (`DragValue` con `range(MIN_SIZE..=1000.0)`), posición y rotación (`DragValue`), color (`color_edit_button_rgb`), casillas static/dyn/col/ctrl_basic, patrulla (inicio, fin, velocidad; casilla para activar/quitar), etiquetas (chips con ✕ + campo para añadir; errores de `tag_patch` van a `status`), botón **📌 Nota para la IA** (campo de texto + Guardar → `PinFeedback::append_to_file(pin_path)`), botón **🗑 Borrar**. Si `!session.can_edit()`, todo deshabilitado (`ui.add_enabled_ui(false, ..)`) con la leyenda "Pulsa Reset para editar".
- [ ] **Step 3: Edición continua**: cambios de `DragValue` mientras `response.dragged()` → `session.preview(..)`; al soltar (`drag_stopped()`) o al cambiar por teclado → `session.commit_preview()` / `session.apply(..)`. Errores van a `status`.
- [ ] **Step 4: Reglas del juego** (al pie del panel): tres filas Meta/Peligro/Caída con `ComboBox` `nada|ganar|perder|reaparecer` → `apply(rule_patch(..))`.
- [ ] **Step 5: Viewport**: clic (sin arrastre) selecciona con `pick_entity`, clic en vacío deselecciona; quitar el popup de pin. Resaltar la seleccionada renderizando un clon del mundo con su color aclarado (`c + (1-c)*0.45`) solo si hay selección.
- [ ] **Step 6: Run** `cargo build -p motor-studio && cargo test --workspace` → PASS. Verificación manual: `cargo run -p motor-studio -- examples/minigame.dsl`; añadir una Caja, moverla arrastrando, Ctrl+Z la devuelve en un paso, cambiar regla Meta a "perder", Play/Reset conserva las ediciones, Ctrl+S escribe el archivo y no aparece el aviso de recarga.

---

### Task 6: Documentación y verificación final

**Files:**
- Create: `docs/studio.md`
- Modify: `README.md`

- [ ] **Step 1: Escribir `docs/studio.md`** (español): qué es Studio; pestañas; editar una escena (lista, inspector, plantillas, reglas); jugar (Play/Paso/Reset, controles, "Reset vuelve a como estaba antes de Play"); guardar y recarga automática (incluido el aviso con cambios sin guardar); deshacer/rehacer; notas para la IA (pins) e Ideas (`intent.ir.txt`) y dónde se guardan; tabla de atajos; "Próximamente": Agentes, tablero de ideas, tutorial.
- [ ] **Step 2: README**: enlazar `docs/studio.md` en la sección Documentation y en la de Studio.
- [ ] **Step 3: Run** `cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` → todo en verde.
