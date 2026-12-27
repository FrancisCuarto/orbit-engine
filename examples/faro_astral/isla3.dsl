# Faro Astral — Isla 3: Cumbre del Faro Astral.
# Asciende hasta la explanada superior, abre la barrera y enciende el Faro Astral en el Altar Maestro (E).
scene isla3 mode=3d bg=#0e0922 music=bgm_summit.ogg vol=0.75
use elements.dsl
var Fragmentos=0 max=9
var Faro=0 max=1
cam principal follow=jugador dist=10.5 height=2.2 yaw=0 pitch=-28 smooth=0.14 orbit
cam vista_faro at(0,6.6,-9.6) look(0,5.5,-21.2) fov=48

# --- Nivel 1: Plataforma de llegada (Y_top = 0)
e base3 :isla at(0,-0.6,0)
e farol_b3_w :farol at(-1.6,0.65,1.5)
e farol_b3_e :farol at(1.6,0.65,1.5)

# --- Nivel 2: Puente movil sincronizado y fragmento #7 (Y_top = 0.8)
e puente3 :puente at(0,0.575,-4.6) +patrol(-1.8,0.575,-4.6..1.8,0.575,-4.6 v=1.6)
e frag3_1 :fragmento at(0,1.7,-4.6)

# --- Nivel 3: Terraza custodiada, interruptor intermedio y fragmento #8 (Y_top = 1.4)
e terraza3 :isla at(0,0.8,-9.4)
e dron3 :centinela at(-1.6,2.4,-9.9) +patrol(-1.6,2.4,-9.9..1.6,2.4,-9.9 v=2.2)
e espinas3 :espinas at(1.05,1.65,-8.1)
e corazon3 :corazon at(-1.4,2.25,-8.3)
e frag3_2 :fragmento at(0,2.3,-10.7)
e ala_sello3 :bloque at(-4.4,1.3,-9.4)
e sello3 :interruptor at(-4.4,2.175,-9.4) +sello3
e farol_sello3 :farol at(-5.15,2.45,-10.15)

# --- Nivel 4: Escalon hacia la cumbre y fragmento #9 (Y_top = 2.2)
e escalon3 :bloque at(0,1.7,-14)
e frag3_3 :fragmento at(0,3.1,-14)

# --- Nivel 5: Explanada de la Cumbre (8x8, Y_top = 3.0)
e cumbre_nw :isla at(-2,2.4,-22.4)
e cumbre_ne :isla at(2,2.4,-22.4)
e cumbre_sw :isla at(-2,2.4,-18.4)
e cumbre_se :isla at(2,2.4,-18.4)
e barrera3 :barrera at(0,4.5,-16.8)
e pilar_gate3_w :pilar @box(0.8,3.2,0.8) at(-1.8,4.6,-16.8) mdl(ruin_pillar.glb fit=stretch)
e pilar_gate3_e :pilar @box(0.8,3.2,0.8) at(1.8,4.6,-16.8) mdl(ruin_pillar.glb fit=stretch)
e pilar_c_sw :pilar @box(0.8,3.2,0.8) at(-2.6,4.6,-16.8) mdl(ruin_pillar.glb fit=stretch)
e pilar_c_sw2 :pilar @box(0.8,3.2,0.8) at(-3.4,4.6,-16.8) mdl(ruin_pillar.glb fit=stretch)
e pilar_c_se :pilar @box(0.8,3.2,0.8) at(2.6,4.6,-16.8) mdl(ruin_pillar.glb fit=stretch)
e pilar_c_se2 :pilar @box(0.8,3.2,0.8) at(3.4,4.6,-16.8) mdl(ruin_pillar.glb fit=stretch)

# --- Gran Faro Astral, Altar Maestro y Placa conmemorativa
e faro :faro_torre at(0,5.6,-21.8)
e altar_maestro :interruptor at(0,3.375,-19.4)
e placa_cumbre @rect(3.6,1.8) at(-3.7,6.55,-20.8) rot(0,22,0) img(summit_plaque.png)
e pilar_c_nw :pilar at(-3.4,4.16,-23.6)
e pilar_c_ne :pilar at(3.4,4.16,-23.6)
e farol_c_w :farol at(-1.8,3.65,-19.2)
e farol_c_e :farol at(1.8,3.65,-19.2)
e farol_c_nw :farol at(-2,3.65,-22.8)
e farol_c_ne :farol at(2,3.65,-22.8)

# --- Temporizador oculto en el interior del Faro (1.7 s tras encenderlo antes de win)
e chispa_victoria @box(0.2,0.2,0.2) at(0,3.8,-21.8) col(#ffd75e)
e meta_victoria @box(0.4,0.4,0.4) at(0,7.2,-21.8) col(#ffd75e)

# --- Protagonista Lumen
e jugador :lumen at(0,0.5,1)

on touch(:lumen :fragmento) -> sound(sfx_shard.wav vol=0.85), add(Fragmentos 1), destroy(other)
on touch(:lumen :corazon) -> sound(sfx_heal.wav vol=0.85), heal(self 1), destroy(other)
on interact(:lumen +sello3) -> p(other mdl(rune_switch_on.glb) -sello3), destroy(barrera3), p(altar_maestro +altar_maestro), sound(sfx_switch.wav vol=0.9), sound(sfx_gate_open.wav vol=0.85), shake(0.18)
on interact(:lumen +altar_maestro) -> p(other mdl(rune_switch_on.glb) -altar_maestro), p(faro mdl(lighthouse_lit.glb)), set(Faro 1), camera(vista_faro 0.9), shake(0.35), sound(sfx_switch.wav vol=0.9), sound(sfx_victory.wav), p(chispa_victoria +patrol(0,3.8,-21.8..0,7.2,-21.8 v=2))
on touch(chispa_victoria meta_victoria) -> win
on touch(:lumen +hazard) -> shake(0.28)
on oob -> hurt(self 1), shake(0.22), respawn
on dead(:lumen) -> lose
