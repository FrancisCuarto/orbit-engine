# Orbit Engine demo "Nova": the ship is repaired. Walk to it to finish.
scene fin mode=2d bg=#18244f
use elementos.dsl
var estrellas=0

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
e victoria :panel at(0,4.9,-0.6) @rect(15,4) img(victoria.png)
e salida :portal at(-10,1.5,-0.3)
e arbol_rosa1 :arbol_rosa at(-6,2,-1)
e arbol1 :arbol at(11.5,2,-1)
e arbusto1 :arbusto at(2,0.5,-0.6)
e hongo1 :hongo at(-3,0.5,-0.5)
e cohete :cohete at(7,2,-0.3)

# --- Nova
e nova :nova at(-8.5,0.5)

on touch(:nova cohete) -> win
