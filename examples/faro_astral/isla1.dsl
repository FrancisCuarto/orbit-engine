# Faro Astral — Isla 1: Muelle de las Estrellas.
# Recolecta 3 fragmentos astrales, activa el interruptor runico (E) para bajar la barrera y cruza el portal.
scene isla1 mode=3d bg=#060a1c music=bgm_islands.ogg vol=0.7
use elements.dsl
var Fragmentos=0 max=9
var Sellos=0 max=1
cam principal follow=jugador dist=10.5 height=2.2 yaw=0 pitch=-30 smooth=0.14 orbit

# --- Muelle de partida (Y_top = 0)
e muelle_a :isla at(0,-0.6,0)
e farol_ini_w :farol at(-1.6,0.65,1.5)
e farol_ini_e :farol at(1.6,0.65,1.5)
e pilar_ini_w :pilar at(-1.6,1.16,-1.6)
e pilar_ini_e :pilar at(1.6,1.16,-1.6)

# --- Piedras flotantes de avance (-Z)
e paso1 :bloque at(0,-0.3,-4.8)
e frag1_1 :fragmento at(0,1.1,-4.8)
e paso2 :bloque at(0,0.1,-8.6)

# --- Plaza central (Y_top = 1.0)
e plaza1 :isla at(0,0.4,-12.4)
e farol_plaza_w :farol at(-1.6,1.65,-10.8)
e farol_plaza_e :farol at(1.6,1.65,-10.8)

# --- Balcon oeste: fragmento #3 (Y_top = 1.4)
e terraza_oeste :bloque at(-4.6,0.9,-12.4)
e frag1_3 :fragmento at(-4.6,2.3,-12.4)
e farol_oeste :farol at(-5.2,2.05,-13.1)

# --- Ala este: fragmento #2 e interruptor runico (Y_top = 1.0 -> 1.3)
e puente_este :bloque at(4.4,0.5,-12.4)
e frag1_2 :fragmento at(4.4,1.9,-12.4)
e terraza_sello :isla at(8.8,0.7,-12.4)
e sello1 :interruptor at(8.8,1.675,-12.4) +sello1
e pilar_este_n :pilar at(10.3,2.46,-13.9)
e pilar_este_s :pilar at(10.3,2.46,-10.9)
e farol_este :farol at(8.8,1.95,-13.8)

# --- Isla del portal (Y_top = 1.2)
e isla_portal1 :isla at(0,0.6,-18.2)
e barrera1 :barrera at(0,2.7,-16.6)
e pilar_gate_w :pilar @box(0.8,3.2,0.8) at(-1.6,2.8,-16.6) mdl(ruin_pillar.glb fit=stretch)
e pilar_gate_e :pilar @box(0.8,3.2,0.8) at(1.6,2.8,-16.6) mdl(ruin_pillar.glb fit=stretch)
e portal1 :portal at(0,2.5,-19.2)

# --- Protagonista Lumen
e jugador :lumen at(0,0.5,0.8)

on touch(:lumen :fragmento) -> sound(sfx_shard.wav vol=0.85), add(Fragmentos 1), destroy(other)
on touch(:lumen :corazon) -> sound(sfx_heal.wav vol=0.85), heal(self 1), destroy(other)
on interact(:lumen +sello1) -> p(other mdl(rune_switch_on.glb) -sello1), add(Sellos 1), destroy(barrera1), p(portal1 +goal), sound(sfx_switch.wav vol=0.9), sound(sfx_gate_open.wav vol=0.85), shake(0.18)
on touch(:lumen +hazard) -> shake(0.28)
on goal -> sound(sfx_portal.wav vol=0.9), goto(isla2)
on oob -> hurt(self 1), shake(0.22), respawn
on dead(:lumen) -> lose
