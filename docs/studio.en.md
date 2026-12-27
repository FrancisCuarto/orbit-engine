# Orbit Engine Studio guide

*[En español](studio.md)*

Orbit Engine Studio is the desktop app for making and testing games with Orbit Engine. You build a
scene with the mouse, try it right away and ask an AI to make changes for you. You do not need to
know how to program.

## Install

Download the installer for your system from
[the Orbit Engine page](https://ivorbitgames.online/herramientas/orbit-engine):

- **Windows:** open `OrbitEngine-Windows-Setup.exe`. It does not ask for administrator rights. If
  Windows says it does not know the program, press **More info** and then **Run anyway**.
- **macOS:** open `OrbitEngine-macOS.dmg` and drag **Orbit Engine Studio** to Applications. If macOS
  does not let you open it the first time, go to **System Settings → Privacy & Security** and press
  **Open Anyway**.
- **Linux:** on Ubuntu or Debian, install `OrbitEngine-Linux.deb`. On other distributions, make
  `OrbitEngine-Linux.AppImage` executable and open it.

The first time, Studio creates the **Orbit Engine** folder in your documents. It suggests saving your
games there, and it puts the **Examples** there for you to change freely. To play the demo, press
**Nova (nova)** among the examples in the list of [projects](#projects). Uninstalling Orbit Engine does not delete that
folder.

If you build from source, open Studio with `cargo run -p motor-studio -- examples/minigame.dsl`.
Without a file, Studio shows the list of [projects](#projects).

### Language

Studio is in English and Spanish. The first time it follows your computer's language; change it
whenever you like with the menu in the top bar. The example games are in Spanish.

## Projects

When Studio opens, you see the games on your computer. A project is a folder with a `proyecto.orbit`
file. Each row shows the game's name, its folder and when it last changed. The ones you opened
recently come first.

- **Open a game:** double-click it, or select it and press **Open** or Enter. It opens in its start
  scene.
- **Search:** type part of the name or the folder. The down arrow takes you to the list.
- **New project…** creates a folder with an empty first scene, in 2D or 3D.
- **Open scene…** opens any `.dsl` file, even if it is not in a project.
- **Add folder…** adds a project by hand. If the folder is not a project, Studio looks inside it, now
  and the next times.
- **Remove from the list** only hides it: it never deletes files. To see it again, use **Add folder…**
  or open one of its scenes.
- **Demo scene** opens a scene to try things in, without a file.
- The **examples** that come with Studio are at the bottom.

To come back from the editor, press **Projects** in the top bar. If you have unsaved changes, Studio
asks first. If you open a `.dsl` file with a double click or from a terminal, Studio goes straight to
that scene.

### How Studio looks for projects

Studio searches by itself, without slowing the window down, and remembers the list for the next time.
**Search again** repeats it whenever you want.

- It looks in your personal folder and the connected disks, up to 8 folders deep. If a game is deeper
  than that, use **Add folder…**.
- It only reads: it changes nothing, and nothing leaves your computer.
- It does not enter hidden or system folders, network disks, links, or folders of generated files such
  as `node_modules` or `target`. It does not list games that were already exported either.
- On **macOS**, the system asks for permission to read the Desktop, Documents, Downloads and external
  disks. That is why Studio only looks there if you press **Search in more places**.

| If you see… | What it means |
| --- | --- |
| "The folder is not there" | The game was moved or deleted, or it is on a disk that is not connected. Connect the disk, or remove it from the list. |
| "Its proyecto.orbit file is damaged" | Studio cannot tell which scene it starts in. Use **Open scene…** to open one of its scenes. |

If you use git: a game that is in several copies of the same repository made with `git worktree` is
listed only once, the one in the main folder. If it is only in the copies, the one that changed last is
listed. A copy you opened or added by hand always has its own row. Separate clones count as different
projects.

## The tabs

| Tab | What it is for |
| --- | --- |
| **Scene** | See the game, pick entities and edit them. You spend most of your time here. |
| **Elements** | Your game's characters and objects (hero, enemies, coins…) and their images. |
| **Ideas** | A board to note what you want the game to have (characters, rules, style). |
| **Agents** | Connect the AIs the assistant can use. |
| **Help** | A summary of how Studio works, the list of shortcuts and the version you have. |

The toolbar is at the top. The status bar at the bottom tells you whether you are **Editing** or
**Playing**, the current moment of the game (tick), how many entities there are and the last message
(for example "Saved: level1.dsl").

## Edit a scene

A scene is made of **entities**: the ground, the player, a platform, the goal…

1. **Pick an entity:** click it in the view or in the list on the left. The selected entity looks
   lighter. Click an empty space to let it go.
2. **Change it in the inspector:**
   - **Size, position and rotation:** drag the numbers left or right, or click and type a value.
     Rotation is in degrees.
   - **Color:** click the color box.
   - **Behavior:**
     - *Fixed*: never moves (floors, walls).
     - *With gravity*: falls and collides.
     - *Solid*: other things collide with it.
     - *Controlled by the player*: moves with WASD or the arrows and jumps with Space.
     - *Patrol*: goes back and forth between two points (*From* and *To*) at the *Speed* you choose.
   - **Tags:** words that give the entity a meaning. `goal` makes it a goal and `hazard` makes it a
     hazard. You can invent your own (`enemy`, `coin`…), without spaces.
   - **🗑 Delete entity:** removes it from the scene (you can undo it).
3. **Add entities:** the **➕ Add** button lists the **Game elements** (see
   [Elements and images](#elements-and-images)) and, below, ready-made **Basic pieces**: Box, Sphere,
   Rectangle, Circle, Player, Moving platform, Goal and Hazard. The new entity appears where the
   camera is looking and stays selected so you can adjust it.
4. **Game rules** and **Variables** (at the end of the panel): what happens in your game. See
   [Game rules](#game-rules).
5. **Game scenes**: your game's levels and screens. See [Several scenes](#several-scenes).

### Undo

Every change, made by hand or by the AI, can be undone:

- **↩ Undo** or **Ctrl+Z**.
- **↪ Redo** or **Ctrl+Shift+Z** / **Ctrl+Y**.

Dragging a number counts as a single step, however far you move it. Studio remembers up to 100 steps.

## Try the game

- **▶ Play** starts the game. Move the player with **WASD** or the **arrows**, jump with **Space** and
  interact with **E**. A **gamepad** works too: stick or D-pad to move, **A** to jump. You can change
  every key in [Controls](#controls).
- **⏸ Pause** stops it without losing its place.
- **⏭ Step** advances one instant, useful to look at a collision in detail.
- The game's music and sounds are heard with **▶ Play** and **▶ Play game**. **⏸ Pause** stops them and
  ▶ Play goes on with them; **⏭ Step** makes no noise. If your computer has no sound, the game works
  just the same, in silence.
- **⟲ Reset** puts the scene back **exactly as it was before Play**, including edits you have not
  saved. It does not delete saved games.

You cannot edit while playing: the inspector is grayed out and says "Press ⟲ Reset to edit". If the
rules make you win or lose, the view shows a large sign and the game stops until you press Reset.

In a **2D** game the camera **follows the player** while you play: it moves smoothly, does not bounce
with every jump and does not show what is outside the level (at the sides or under the lowest floor).
Reset puts the camera back where you had it for editing.

If the scene has **its own cameras**, Play and **⏭ Step** show the game from them, in 2D and in 3D:
one can follow the player and another can stay still and show a place. A rule can **switch camera**
(at once or over a few seconds) and **shake the camera** (in 3D, only if the scene has one). While
the game runs, dragging in the view does not move them, unless the camera lets the player turn it:
then you turn it by dragging with the **right button**. In 3D the player walks according to what you
see: forward is into the screen. You create and adjust them in
[Cameras](#cameras).
There are two examples in `examples/camaras/`: `escena.dsl` (3D) and `lateral.dsl` (2D). A **3D**
scene without cameras is seen from where you left the view while editing.

The game's **score display** is at the top left of the view: the player's hearts (if it has health)
and each variable with its value, for example **Coins 1/3** (the `/3` is the variable's maximum).
Names are written as in the scene, capitalized and with spaces instead of `_`.

## Game rules

Rules say what happens while the game is being played. They read as sentences:

> When any hero touches any coin: delete the touched one, add 1 to coins

They are at the end of the **Scene** panel. Each rule has **✏** to edit it and **×** to delete it.
Everything can be undone with **Ctrl+Z**.

### Create a rule

1. Press **Add rule**.
2. Choose **when** it happens:
   - **At the start** of the game.
   - **When something touches something**: choose who and what. It can be one entity, every copy of an
     element ("any coin") or everything with a tag ("something tagged spikes"). It happens once, when
     they start touching.
   - **When someone interacts (E key)**: the player presses **E** near something (less than 1 unit
     away), for example to open a chest or talk to someone.
   - **When a control is pressed**: the player uses an action, for example **attack** or one of yours,
     such as **run** (see [Controls](#controls)). In the actions, **it** is the player.
   - **When a variable reaches a value**, for example "coins ≥ 3".
   - **After … seconds** (once) or **Every … seconds**.
   - **When something runs out of health**.
   - **On touching the goal**, **On touching a hazard** or **On falling out**.
3. Choose **what to do**. You can have several actions with **Add action**: win, lose, go back to the
   start, add to a variable or set it to a value, delete something, create a copy of an element, take
   or give health, change something (for example `-col`, so a door is no longer solid), **go to another
   scene** (see [Several scenes](#several-scenes)), **save the game**, **load the game** (see
   [Save and load a game](#save-and-load-a-game)), **play a sound** (see
   [Sound and music](#sound-and-music)), **start again** (goes back to the beginning without keeping
   anything) and **quit the game** (runs Reset in Studio).
4. Press **Save rule**.

In the actions, **it** is whatever triggered the rule (the one that touches, that interacts, that ran
out of health) and **the touched one** is the other thing.

There is one rule for each "when": saving another with the same one replaces it.

### Variables

Variables are the game's numbers: coins, keys, time… Type a name in **Variables** and press **Add
variable**. Each variable has its **value at the start** and, if you want, a **maximum**. Rules change
them while you play and **⟲ Reset** puts them back to their first value.

You cannot delete a variable, an element or an entity that a rule uses: change or delete that rule
first.

### Health

Tick **Health** in the inspector to let something take damage, and choose how much it has. Touching a
**hazard** takes away 1, followed by one second in which nothing can hurt it. At 0, the rule "When …
runs out of health" is triggered.

While you play, the bar at the bottom shows the variables and the player's health, for example
`coins 2 · health 3/3`.

There are two example scenes in `examples/logica/`: `monedas.dsl` (2D, with a chest, a door and a
clock) and `vista_superior.dsl` (3D seen from above, without jumps).

## Controls

**Controls**, in the **Scene** panel, lists the player's **actions** with the keys, mouse buttons and
gamepad buttons for each one:

| Action | Default |
| --- | --- |
| left / right | A / D, arrows, D-pad or stick |
| forward / back (3D) | W / S, arrows, D-pad or stick |
| jump | Space, Gamepad A |
| attack | J, left click, Gamepad X |
| interact | E, Gamepad Y |
| pause | Esc, Gamepad Start |

- **+** adds a key: press the key or gamepad button you want, or click on the scene for a mouse
  button. **Cancel** stops waiting.
- Click a key with **×** to remove it (each action keeps at least one).
- **Restore** gives a built-in action its default keys back.
- Type a name in **new action** (for example `run`) and press **Add action**, then press the key you
  want. Use it in a **When a control is pressed** rule. **Delete** removes it, if no rule uses it.

Controls are saved in the scene and everything can be undone with **Ctrl+Z**. While you type in a text
field, the keys do not move the player.

## Cameras

In **Cameras**, in the **Scene** panel, below Controls, you choose where the game is seen from.
**➕ Add camera** creates one that follows the player or, if there is no player, a still one that shows
what the view shows at that moment. Each camera says what it does ("Follows player", "Still, looking
at lighthouse") and the first one says **at the start**: the scene starts with it. Open it to change
it:

- **Follows** chooses whom it follows. In 3D you adjust the **Distance**, the **Turn** around it, the
  **Tilt** (negative looks down) and the **Angle**, which is how much it takes in. In 2D you adjust the
  **Zoom**. In both, the **Height** it looks at and the **Smoothness**: the seconds it takes to catch
  up (0 = locked).
- **Still** stays in its **Position**. In 3D it **looks at** a point or an entity, even if it moves.
- **The player can turn it with the right button** (3D) lets them look around while playing.
- **See from this camera** takes the view to where it is. It changes nothing in the game.
- **Use the current view** puts a still camera where the view is: move the view until you like it and
  press it.
- **Use at the start** makes it the first and **Delete** removes it, if no rule uses it.

To switch between them while playing, use a [rule](#game-rules): for example, "When player touches
lever: switch to camera lighthouse". Everything can be undone with **Ctrl+Z**.

## Several scenes

A game can have several scenes: levels, rooms, an ending screen. Each is a `.dsl` file and they all go
**in the same folder**, with a single `assets/` folder for the images. Each scene can still be opened
and tried on its own.

**Game scenes**, at the end of the **Scene** panel, shows the scenes in the folder. The one you are
editing is highlighted and the game's first one says **(start)**.

- **New scene…**: type a name (without spaces, for example `level2`) and press **Create**. Studio
  creates it empty, with the same 2D or 3D view, and opens it. The first time it also creates the
  game's file, `proyecto.orbit`, with the current scene as the start.
- Click a scene to open it. If you have unsaved changes, Studio asks whether to **Save and open**,
  **Open without saving** or **Cancel**.
- **Use as start**: the game will start in the scene you are editing.
- **When the scene changes, keep**: tick the variables (for example `coins`) and **the player's
  health** that carry over to the next scene. What you do not tick starts again in each scene. If a
  scene does not have that variable, its value waits for the next one that does.
- If something will not work (a rule goes to a scene that does not exist, or to a place that scene does
  not have), an orange warning appears.

These settings are saved **right away** in `proyecto.orbit` and Undo does not revert them.

To change scenes, create a rule with the action **go to another scene**: choose the scene and, if you
want, type the name of something in that scene in **appear at** (for example `entrance`). The player
appears there, and comes back there after a fall.

- **▶ Play** follows scene changes: the bar at the bottom says "Now in scene …". **⟲ Reset** goes back
  to the scene you were editing.
- **▶ Play game** (in the top bar, when the game has a `proyecto.orbit`) plays from the start scene.
  Your open scene does not change.

There is an example with three scenes in `examples/proyecto/`: a 2D level, a 3D level seen from above
that you enter through a door, and an ending screen.

In `examples/sonido/` there is a two-level game with music and sounds: open it with
`cargo run -p motor-studio -- examples/sonido/nivel1.dsl`.

**Nova** (`examples/nova/`) is the complete demo game: a 2D pixel-art platformer with a title screen, a
long level and an ending. Open it with `cargo run -p motor-studio -- examples/nova/title.dsl` and
press **Play game**.

**Faro Astral** (`examples/faro_astral/`, in Spanish) is the **3D** example: a short game on floating
islands with models, cameras, music and sounds. Open it with
`cargo run -p motor-studio -- examples/faro_astral/title.dsl`, or from the examples in the list of
projects, and press **▶ Play game**. You move with **WASD**, jump with **Space**, use the switches
with **E** and turn the camera by dragging with the right button.

## Save and load a game

You can save the player's progress (which scene they are in, where everything is, how many coins they
have, how much health is left and what they already collected) to continue later, for example on
touching a campfire or after a fall.

- **Actions in the rules:** in the rule editor choose **save the game** or **load the game**. The
  **slot** field is optional: empty uses slot `1`; type another name (such as `2` or `auto`) to have
  several saves.
- **Automatic saving:** in **Game scenes**, tick **Save the game when the scene changes** to save in the
  `auto` slot each time the game enters another scene. The setting is saved right away in
  `proyecto.orbit`. Bring that save back with a rule that does **load the game** from slot `auto`.
- **Try it in Studio:** **▶ Play** and **▶ Play game** really save and load, and the status bar tells you
  what happens ("Game saved (slot 1)", "Game loaded (slot 1, scene level2)"). Save the scene before you
  can save games; if you have unsaved changes, saved games use the version on disk and Studio tells you.
  **⟲ Reset** goes back to the scene you were editing and does **not** delete your saved games.
- **Delete saved games:** the end of **Game scenes** shows which slots are saved ("Saved games: 1, auto")
  and the **Delete saved games** button, to try your game from scratch.
- **Where they are:** outside the game's folder, in your user data folder, so they do not mix with your
  scenes:
  - **Linux:** `~/.local/share/OrbitEngine/games/<your_game>/saves/`
  - **macOS:** `~/Library/Application Support/OrbitEngine/games/<your_game>/saves/`
  - **Windows:** `%APPDATA%\OrbitEngine\games\<your_game>\saves\`

There is an example in `examples/guardado/`: a campfire that saves when you touch it, a pit that loads
the last save if you fall, and a second scene with automatic saving.

## Shared elements

A game's elements (the hero, the coin, the spikes) can be defined **once** for all its scenes. Change
the coin's color and it changes in every level.

- In the **Elements** tab, choose an element and press **Share with all scenes**. From then on it says
  **Shared with all the game's scenes**, and the list shows "· shared". When you save, Studio writes it
  in `elements.dsl`, next to the scene (`elementos.dsl` in games that already have it).
- In another scene that does not use them yet, press **Use the game's shared elements** (above the list
  of Elements). If that scene had an element with the same name, it takes the shared version; each copy
  keeps its own settings.
- New scenes made with **New scene…** already use the shared elements.
- Each copy can still be different: the coin in the example is a circle in the 2D level and a box in the
  3D level.
- You cannot delete a shared element while another scene has copies: Studio tells you which scenes, so
  you can delete the copies there first.
- If a scene has its own element with the name of a shared one, Studio does not save it and asks you to
  share it (it replaces the shared one) or rename it.

Sharing is a change to the scene like any other: **Undo** reverts it before you save. For now, a shared
element cannot go back to belonging to one scene; if you want a different version, create another
element.

## Open and save

- **📂 Open…** opens another scene. Type the path of the `.dsl` file or press **Browse…** to choose it in
  a file window. If the current scene has unsaved changes, Studio warns you and the button says **Open
  without saving**. If the file cannot be read, the current scene stays as it was.
- You can also double-click a `.dsl` file if your system opens it with Studio, or give the path when you
  start Studio from a terminal (`motor-studio my-scene.dsl`).
- **💾 Save** or **Ctrl+S** writes the scene to its `.dsl` file. If it has no file yet, Studio asks for a
  path (for example `levels/level1.dsl`).
- A **\*** on the button (`Save*`) means there are unsaved changes.
- If you save while playing, Studio saves the scene from before Play, not the positions of the running
  game.
- If you close the window with unsaved changes, Studio asks first: *Save and quit*, *Quit without saving*
  or *Cancel*.

### When something else changes the file

An AI agent (or you, with a text editor) can change the `.dsl` file while Studio is open:

- Without unsaved changes, Studio **reloads the scene by itself**.
- With unsaved changes, a yellow notice appears: **Reload** (discards your changes and loads the file's)
  or **Keep my changes** (ignores this version of the file; the next time you save, it is overwritten).

Reloading clears the undo history, because the scene in the file becomes the new starting point.

## Export the game

**📦 Export game…**, in the top bar, makes a file that anyone can open and play without Orbit Engine,
the internet or an account.

1. Write the game's **Name** and, if you like, choose an **Icon** (a PNG image, best if square).
2. Choose the **System** of the person who will play: Windows, macOS or Linux. You can export for the
   three from any of them; export once for each.
3. Choose the **Folder**. Studio suggests `Exported games`, inside your **Orbit Engine** folder.
4. Press **Export**. If there are unsaved changes, the button says **Save and export**.

The result is a `.zip`, for example `My game-Windows.zip`: send that file. If you export for your own
system, the extracted game is left next to it and you can press **Try the game**.

- **What it carries:** every scene of your game and only the images, models and sounds they use. It **never**
  carries your keys, your notes for the AI, your ideas or the paths of your computer.
- **It plays like Play:** same rules, same controls and gamepad, same music and sounds. **Esc** opens the pause menu (continue,
  full screen, start again and quit) and **F11** switches to full screen.
- **Saved games** stay on the player's computer. If you export a new version of the same game, with the
  same name, it finds them. For that, Studio keeps `exportar.orbit` next to your scenes: do not delete it.
- **If you already exported it there**, Studio asks before replacing it. It never touches files it did
  not make.
- **The first time it opens**, Windows and macOS warn that they do not know the game, because it is not
  signed. The `.zip` has a `README` file that says what to press. On Windows with *Smart App Control*
  turned on, it cannot be opened.
- On Linux the icon shows in the game's window, but not on the file.

If an image, a sound or a scene is missing, Studio says which one and where it is used, and does not export a
broken game.

## Elements and images

An **element** is a kind of thing in your game: the hero, a bat, a coin. You define it once (shape,
image, behavior, tags) and then put as many **copies** as you want in the scene. Change the element and
all its copies change.

To see a finished example:

```bash
cargo run -p motor-studio -- examples/sprites/escena.dsl
```

### 1. Bring your images

Images live in the **`assets/`** folder, next to the scene's file (for `levels/level1.dsl` it is
`levels/assets/`). So **save the scene first**: until then Studio does not know where that folder is.

In the **Elements** tab, the **Files (assets/)** list is at the bottom left:

- **Import…** opens the file picker and copies the PNGs you choose to `assets/`.
- **📂 Folder** opens `assets/` in the file manager: you can also copy PNGs there by hand. Studio sees
  them by itself within a second.
- On Windows, macOS and Linux with X11 you can also **drop PNG files on the window**. (On Linux with
  Wayland that does not work yet; use Import….)

Images have to be **PNG**. If the name has spaces or symbols, Studio changes it to one the engine
accepts (`Final Hero (1).PNG` → `Final_Hero__1_.png`). If there is already a different image with that
name, the new one is saved as `name-2.png`. Importing is the one thing Ctrl+Z does not undo: if you make a
mistake, delete the file from the folder.

**Animations:** an animation is a strip of frames of the same width, side by side (a horizontal *sprite
sheet*). For example, a 64×16 image is 4 frames of 16×16.

### 2. Create an element

There are two ways:

- Next to an image in the list, press **Create element**. Studio creates an element with that image and,
  if it is a strip, guesses how many frames it has.
- Type a name in the field at the top and press **+ New** to start from scratch.

When you choose an element from the list, the right side shows its (animated) preview and lets you change
it:

- **Image:** which PNG it uses, how many **frames** it has and the **speed** of the animation (frames per
  second). *(none)* removes the image.
- **Size:** how much space it takes in the game. The image is stretched to fill it, so use the proportions
  of one frame (16×16 frames → size 1×1).
- **Color (when there is no image):** the color it is drawn with if it has no image or the image is
  missing.
- **Behavior** and **Tags:** the same as in the Scene tab.

The **×N** in the list says how many copies there are in the scene.

### 3. Place copies

- In **Elements**, press **Place in the scene**: it adds a copy where the camera is looking and takes you
  to the Scene tab with the copy selected.
- In **Scene**, the **➕ Add** menu shows your elements under **Game elements**.

A copy has its own position, rotation and patrol. The scene's list shows it like this: `🎮  p1 · hero` (the
copy `p1` of the element `hero`).

### 4. Copies that differ from the original

When you select a copy, the inspector shows **Copy of “hero”** and two buttons:

- **See element** takes you to the element in the Elements tab.
- **Same as the element** clears that copy's differences (not its position).

If you change something in a copy's inspector (the color, the size, a tag…), only that copy changes: it is
a **difference**. When you change the element later, the copy gets everything new but keeps its
differences.

**🗑 Delete element** (in the Elements tab) asks first. The copies do not disappear: they stay in the scene
as separate entities that look the same. You can undo it.

### Backgrounds, tiles and depth

Three image options help a 2D game look professional. They are written in the scene (or you ask the
assistant for them), for example `img(grass.png tile=2)`:

- **`tile`**: the image **repeats** instead of stretching. With `tile=2` each copy is 2 wide, so a long
  floor is a single entity.
- **`parallax`**: background layers that move **slower** than the level (mountains at `0.15`, a forest at
  `0.6`). With `0` the image stays still on the screen, like a sky.
- **Depth**: the third coordinate of `at(x,y,z)` decides what is drawn in front. Backgrounds go at a
  negative `z` (`-8`), decoration slightly behind (`-1`), and anything in front of the player at a positive
  `z`.

The hero only animates while walking: the first frame is standing, the last is in the air and the ones in
between are the steps. After taking damage it blinks while nothing can hurt it.

### 5. If an image is missing

If you delete or rename a PNG the scene uses, nothing breaks: those entities are drawn with their shape and
color, and the status bar says **⚠ Missing assets/hero.png**. If you edit a PNG with another program, Studio
reloads it by itself.

### 6. Save it in git

The scene (with its elements) is text and the images are in `assets/`: commit both. Orbit Engine's
`.gitignore` ignores loose PNGs (captures) but **not** those inside an `assets/` folder.

### 7. 3D models

Besides images, an entity can be shown as a **3D model** (`.glb`). The model is only the looks: the **body**
is still its shape (box, sphere…), and that is what collides, rests on things or touches the goal.

- **Bring your models:** the same as images. **Import…** accepts `.glb` files, and you can also copy them to
  `assets/` or drop them on the window. Export from Blender (or another program) as *glTF binary (.glb)*.
- **Create an element:** next to a model in the list, press **Create element**. Studio uses the model's
  measurements for the size of the body.
- **Choose the model:** in the inspector (of the Scene or of an element), **3D model** says which model is
  shown and how it fits:
  - **Inside the body:** it grows or shrinks, keeping its proportions, until it fits in the body.
  - **Stretched to the body:** it stretches to fill it exactly.
  - **Original size:** the model's own measurements, in meters.
- **Fit the body to the model** (in the Scene's inspector) gives the body the model's proportions, keeping
  its height.
- **Let the AI make it:** if you do not have a model, ask the assistant (*"make me a wooden house"*). It
  builds it with **Sculta** and saves it in `assets/`. The **Agents** tab says whether Sculta is installed;
  if it is not, the AI builds objects from shapes.

If a model is missing or broken, the entity is drawn with its image or color, as with images. Commit the
`.glb` files in `assets/` to git together with the scene.

## Sound and music

Sounds live in `assets/`, like images.

- **Bring sounds:** **Import…** accepts `.ogg` (Vorbis) and `.wav` files; you can also drop them on
  the window, or copy them to `assets/` if their name has no spaces or parentheses. If Studio says that one cannot be used, save it in your audio
  program as `.wav` or as `.ogg` (Vorbis). `.mp3` files are not accepted.
- **Listen:** press **▶** next to a sound in the **Files (assets/)** list or in the scene. To stop it, press
  **⏸** there or in the bar at the bottom. Listening does not change your scene.
- **Set the music:** in the **Scene** tab, under Controls, there is **Music**. Choose a file and its volume.
  The music repeats while you are in that scene. If the next scene has the same one, it goes on without a
  cut; if it has another, it changes. *(none)* removes it.

- **Sounds of an entity:** in the inspector (of the Scene or of an element), **Sounds** shows what is heard
  without any rule: **When jumping** if the player controls it and it has gravity, **When landing** if it has gravity and **When
  losing health** if it has health. They share one volume. In a copy it is its own setting: **Same as the
  element** removes it, with the copy's other ones.
- **Everything else, with rules:** the action **play a sound** plays a file once, with its volume. For example:
  when the hero touches a coin, destroy the coin and play `coin.wav`.

For long music use `.ogg`: it is much smaller. If a sound is missing, the game goes on in silence and the
status bar says so when you press Play.

## AI assistant

You can ask an AI for changes without leaving Studio: "add three coins above the platform", "make the bat
patrol", "can this level be won?". The AI **can only touch your game**: the open scene, its elements, its
images (look at them, not make them), testing the level and looking at the view. It cannot open or save
files, or use your computer. **Saving is always up to you.**

### Use your account, without keys

If you already pay for a Claude or ChatGPT plan, you can use it in Studio without copying any key. Studio
works with each one's official program, installed on your computer:

| Account | Program |
| --- | --- |
| Claude | **Claude Code**, by Anthropic |
| ChatGPT | **Codex**, by OpenAI (preview) |

Open the **Agents** tab. Under **Use your account**, each program tells you how it stands and what is missing:

| What you see | What to do |
| --- | --- |
| "… is not installed on this computer." | Copy the line shown, paste it in a terminal and press **Check again**. Studio installs nothing by itself. |
| "It is installed. You only have to sign in…" | Press **Sign in**: the maker's page opens in your browser. Finish there and come back to Studio. |
| "Ready" | Press **Use …**. You can now open the **Assistant**. |
| "Your session ended." | Press **Sign in again**. |
| "Your … is too old for Studio." | Copy the line shown, paste it in a terminal and press **Check again**. |

What you ask for counts towards your plan's limits. If your program uses a key or a company service, it is
charged there, and Studio tells you. If that key is in Claude Code's own settings, Studio does not load it:
sign in with your account or add the key under **Other ways**.

Studio never sees your password or your session: the program keeps them. **Stop using it** removes it from
the assistant but does not sign you out of the program.

While it works for Studio, the program **only gets Orbit Engine's tools**: it cannot use the terminal, your
files or the internet, and it does not load your other settings, plugins or MCP servers.

### Connect an AI with a key or a local model

Studio uses **your own account** with the service you choose. The service charges for its use at its own
prices (Studio charges nothing on top); models that run on your computer cost nothing.

1. Open the **Agents** tab and, under **Other ways**, press **Add connection**.
2. Choose the **service**:

   | Service | What you need |
   | --- | --- |
   | Claude (Anthropic) | A key: press **Get a key**. |
   | ChatGPT (OpenAI) | A key: press **Get a key**. |
   | Gemini (Google) | A key: press **Get a key**. |
   | OpenRouter | A key: press **Get a key**. |
   | Ollama (on your computer) | Ollama open, with a model downloaded. |
   | LM Studio (on your computer) | LM Studio open, with its server on. |
   | Other, OpenAI-compatible | The service's address and, if it asks for one, its key. |

3. Paste the key (it is hidden as you type) and press **Test and save**.
4. If it works, choose the **model** from the list (you can search it) and press **Done**. If the service
   gives no list, type the model's name and press **Save connection**.

The **This AI can see images** box lets Studio send it captures of the view.

In the same tab you can **Test**, **Edit** or **Remove** each connection. Removing it deletes its key.

**Your key** is stored in your system's keychain (Keychain on macOS, Credential Manager on Windows, the
desktop's keyring on Linux). It is not written to your files or shown again. If your system has no keychain,
Studio tells you and the key only lasts while it is open.

### What is sent

The AI gets your messages and what it needs from your game: the scene's text, your notes and ideas,
the names and folder of your images and models, test results and captures of the view (only if the AI
can see images). Where they go depends on the connection:

- **With your own account**: to Anthropic (Claude Code), OpenAI (Codex) or the company service your
  program is set up with. The program also sends its maker its usual data, such as your account's
  details. Claude Code keeps its conversations on your computer, including those with Studio.
- **With a key or another service**: to the service you choose, together with your key if it has one.
- **With a model that runs on your computer** (Ollama or LM Studio): nothing leaves it. Ollama also
  offers models that run in the cloud: with those, what you send does go to the internet.

### Ask for changes

1. Press **Assistant** in the top bar: the panel appears to the right of the scene.
2. Choose the **AI** and the **Model** at the top of the panel.
3. Type your request and press **Send** (or **Enter**). **Shift+Enter** starts a new line.

While the AI works you see the scene change live and one line for each thing it does ("Read the scene",
"Changed the scene: coin2"). Until it finishes you cannot edit by hand, undo, play or open another scene;
**Save** does work.

- **Stop** halts it at once. What it already changed stays.
- **Undo these changes** removes everything that reply did in one go. If you made other changes afterwards,
  use **Ctrl+Z** to go back step by step.
- **New conversation** clears the chat (the scene does not change). Changing the AI or the model, opening
  another scene or reloading it from disk also starts a new conversation.
- If you are playing, press **⟲ Reset** before asking for changes.

### Notes for the AI

- **📌 Note for the AI** (in the inspector): write what you want to change about that entity and press *Save
  note*. It also works during the game, which is when you notice problems.
- **Ideas → Export ideas (IR):** saves the board in a format the AI can read.

Both are saved next to the scene's file (`pin_feedback.json` and `intent.ir.txt`). The assistant reads them
when you ask ("read my notes") and does not delete them.

### If something fails

| What Studio says | What to do |
| --- | --- |
| "The key does not work. Check it in Agents." | Copy the key again in **Agents → Edit**. |
| "Your … account has no credit." | Add credit on the service's website. |
| "… is very busy. Try again in a while." | Studio already retried by itself; wait a few minutes. |
| "No connection to …" | Check your internet; for local models, open Ollama or LM Studio. |
| "That model is not available for your key." | Choose another model. |
| "That model cannot edit the scene." | Choose another model: that one cannot use tools. |
| "The conversation is too long." | Press **New conversation**. |
| "You reached the limit of your … plan." | Wait the time shown, or choose another AI. |
| "Your … session ended…" | Press **Open Agents** and sign in again. |
| "… is not installed…" or "Your … is too old…" | Press **Open Agents** and follow the step shown. |
| "… closed before finishing." | Ask again. What it already changed stays, and you can undo it. |
| "The AI did not want to do this." | Ask in another way. |
| "I took many steps in a row and stopped…" | Check what it did and tell it to go on. |

For any other error, **Copy details** copies the technical information (without your key) for support.

### External agents (for programmers)

You can also use an agent outside Studio over MCP (see the [README](../README.md)): it works on the `.dsl`
file and Studio reloads it by itself.

## Shortcuts

| Shortcut | Action |
| --- | --- |
| Ctrl+Z | Undo |
| Ctrl+Shift+Z / Ctrl+Y | Redo |
| Ctrl+S | Save |
| WASD / arrows | Move the player (in Play) |
| Space | Jump (in Play) |
| E | Interact with what is near you (in Play) |
| Gamepad | Play with the stick or D-pad, and A to jump (in Play) |
| Drag in the view | Turn the camera (3D) or pan it (2D) |
| Mouse wheel | Zoom in / out |

Shortcuts do nothing while you type in a text field.

## Coming soon

- **Idea board** for teams: a kanban and a whiteboard saved in the project.
- **Interactive tutorial**, step by step, inside Studio.
