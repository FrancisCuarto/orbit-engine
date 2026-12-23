# Orbit Engine demo "Nova": the title screen. Walk right into the portal to start.
scene inicio mode=2d bg=#18244f
use elementos.dsl

# --- Sky and parallax background
e cielo :cielo at(0,0,-10)
e nubes :nubes at(0,3.2,-9) @rect(48,4)
e montanas :montanas at(0,0.075,-8) @rect(48,10)
e colinas :colinas at(0,-0.425,-7) @rect(48,10)
e bosque :bosque at(0,-0.9,-6) @rect(48,10)

# --- Ground
e suelo1 :pasto at(-14,6.5) @rect(4,1)
e bajo1 :tierra at(-14,1.75) @rect(4,8.5)
e suelo2 :pasto at(1,-0.5) @rect(26,1)
e bajo2 :tierra at(1,-1.75) @rect(26,1.5)
e suelo3 :pasto at(16,6.5) @rect(4,1)
e bajo3 :tierra at(16,1.75) @rect(4,8.5)
e titulo :panel at(0,4.6,-0.6) @rect(11,4.5) img(titulo.png)
e controles :panel at(-8.5,3.2,-0.6) @rect(6,2) img(controles.png)
e arbol1 :arbol at(-11,2,-1)
e arbol_rosa1 :arbol_rosa at(7,2,-1)
e arbusto1 :arbusto at(-2.5,0.5,-0.6)
e hongo1 :hongo at(3.5,0.5,-0.5)
e cartel_flecha1 :cartel_flecha at(8.5,0.5,-0.5)
e hierba1 :hierba at(1,0.25,0.5) @rect(3,0.5)
e entrada :portal at(11.5,1.5,-0.3) img(portal_on.png frames=4 fps=8) +goal

# --- Nova
e nova :nova at(-3,0.5)

on goal -> goto(nivel1)
