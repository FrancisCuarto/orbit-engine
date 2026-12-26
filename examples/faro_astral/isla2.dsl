# Faro Astral — Isla 2: Engranajes del Vacio.
# Activa ambos interruptores runicos (ala oeste y balcon este) para desbloquear el portal.
scene isla2 mode=3d bg=#090d24 music=bgm_islands.ogg vol=0.7
use elements.dsl
var Fragmentos=0 max=9
var Sellos=0 max=2
cam principal follow=jugador dist=10.5 height=2.2 yaw=0 pitch=-30 smooth=0.14 orbit

# --- Plaza central (Y_top = 0)
e plaza_central :isla at(0,-0.6,0)
e farol_hub_w :farol at(-1.6,0.65,1.6)
e farol_hub_e :farol at(1.6,0.65,1.6)

# --- Ala oeste: puente movil horizontal, espinas y sello oeste (Y_top = 0)
e puente_oeste :puente at(-3.5,-0.225,0) +patrol(-3.5,-0.225,0..-7.5,-0.225,0 v=2.2)
e isla_oeste :isla at(-11.2,-0.6,0)
e espinas_oeste :espinas at(-10.2,0.25,1)
e frag2_1 :fragmento at(-11.2,0.9,-1)
e sello_oeste :interruptor at(-12.2,0.375,-0.6) +sello_oeste
e pilar_oeste :pilar at(-12.6,1.16,1.4)
e farol_oeste :farol at(-12.6,0.65,-1.6)

# --- Ala este: dron centinela, ascensor vertical y balcon superior (Y_top = 0 -> 2.5)
e paso_este :isla at(5.6,-0.6,0)
e dron_este :centinela at(5.6,1,-1.2) +patrol(5.6,1,-1.2..5.6,1,1.4 v=2)
e frag2_2 :fragmento at(5.6,0.9,0)
e ascensor_este :puente at(9.2,-0.225,0) +patrol(9.2,-0.225,0..9.2,2.275,0 v=1.6)
e balcon_este :isla at(12.8,1.9,0)
e corazon_este :corazon at(11.6,3.35,1.2)
e frag2_3 :fragmento at(12.8,3.4,-1.2)
e sello_este :interruptor at(13.6,2.875,0) +sello_este
e pilar_balcon_n :pilar at(14.3,3.66,-1.5)
e pilar_balcon_s :pilar at(14.3,3.66,1.5)

# --- Isla norte del portal (Y_top = 0.25 -> 0.5)
e puente_norte :bloque at(0,-0.25,-4.4)
e isla_portal2 :isla at(0,-0.1,-8.8)
e barrera2 :barrera at(0,2,-7.2)
e pilar_norte_w :pilar @box(0.8,3.2,0.8) at(-1.6,2.1,-7.2) mdl(ruin_pillar.glb fit=stretch)
e pilar_norte_e :pilar @box(0.8,3.2,0.8) at(1.6,2.1,-7.2) mdl(ruin_pillar.glb fit=stretch)
e portal2 :portal at(0,1.8,-9.8)

# --- Protagonista Lumen
e jugador :lumen at(0,0.5,0.6)

on touch(:lumen :fragmento) -> sound(sfx_shard.wav vol=0.85), add(Fragmentos 1), destroy(other)
on touch(:lumen :corazon) -> sound(sfx_heal.wav vol=0.85), heal(self 1), destroy(other)
on interact(:lumen +sello_oeste) -> p(other mdl(rune_switch_on.glb) -sello_oeste), add(Sellos 1), sound(sfx_switch.wav vol=0.9), shake(0.15)
on interact(:lumen +sello_este) -> p(other mdl(rune_switch_on.glb) -sello_este), add(Sellos 1), sound(sfx_switch.wav vol=0.9), shake(0.15)
on var(Sellos>=2) -> destroy(barrera2), p(portal2 +goal), sound(sfx_gate_open.wav vol=0.9), shake(0.22)
on touch(:lumen +hazard) -> shake(0.28)
on goal -> sound(sfx_portal.wav vol=0.9), goto(isla3)
on oob -> hurt(self 1), shake(0.22), respawn
on dead(:lumen) -> lose
