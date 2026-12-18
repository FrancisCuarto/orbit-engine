# Ejemplo de Orbit Engine: elementos con imágenes animadas.
# Las imágenes están en assets/, al lado de esta escena.
scene sprites mode=2d bg=#1d2b3a
def suelo @rect(1,1) col(#3a5a40) +static +col
def heroe @rect(1,1) col(#4cc9f0) img(heroe.png frames=4) +dyn +col +ctrl_basic
def murcielago @rect(1,1) col(#7b2cbf) img(murcielago.png frames=2 fps=6) +hazard
def moneda @circle(0.4) col(#ffd166) img(moneda.png frames=2 fps=4) +goal
e piso :suelo at(0,-0.5) @rect(12,1)
e plataforma :suelo at(3.5,1.5) @rect(3,0.5)
e jugador :heroe at(-5,0.5)
e bat1 :murcielago at(-2.5,0.6) +patrol(-2.5,0.6,0..0.5,0.6,0 v=1.5)
e moneda1 :moneda at(4,2.6)
on goal -> win
on hazard -> respawn
on oob -> respawn
