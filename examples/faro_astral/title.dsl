# Faro Astral — Portada 3D jugable: Santuario Estelar.
# Camina hacia adelante (W / flecha arriba) para cruzar el portal hacia la Isla 1.
scene title mode=3d bg=#050714 music=bgm_title.ogg vol=0.7
use elements.dsl
var Fragmentos=0 max=9
cam portada at(0,4.6,10.4) look(0,2.6,-3.5) fov=48

# --- Terraza principal (Y_top = 0)
e isla_izq :isla at(-2,-0.6,0)
e isla_der :isla at(2,-0.6,0)
e entrada :bloque at(0,-0.5,3)
e isla_portal :isla at(0,-0.6,-4)

# --- Arquitectura y faroles
e pilar_nw :pilar at(-3.4,1.16,-1.4)
e pilar_ne :pilar at(3.4,1.16,-1.4)
e pilar_sw :pilar at(-3.4,1.16,1.4)
e pilar_se :pilar at(3.4,1.16,1.4)
e farol_sw :farol at(-1.6,0.65,1.2)
e farol_se :farol at(1.6,0.65,1.2)
e farol_nw :farol at(-1.6,0.65,-2.4)
e farol_ne :farol at(1.6,0.65,-2.4)

# --- Islas decorativas en el horizonte
e deco_izq :bloque at(-7.5,1.2,-7.5)
e deco_pilar_izq :pilar at(-7.5,2.86,-7.5)
e deco_der :bloque at(7.5,1.6,-8.2)
e deco_farol_der :farol at(7.5,2.75,-8.2)

# --- Cartel de portada y portal
e cartel_titulo @rect(6.6,3.3) at(0,4.85,-4.4) img(title_banner.png)
e portal_inicio :portal at(0,1.3,-4.2) +goal

# --- Protagonista Lumen
e jugador :lumen at(0,0.5,1.6)

on goal -> sound(sfx_portal.wav vol=0.9), goto(isla1)
on oob -> respawn
