# Orbit Engine demo "Nova": the elements every scene of the game shares (16 px = 1 unit).
# Characters and pick-ups
def nova @rect(0.75,1) col(#f3f0ff) img(nova.png frames=6 fps=10) +dyn +col +ctrl_basic +hp(5)
def estrella @circle(0.375) col(#ffd75e) img(estrella.png frames=4 fps=8)
def nucleo @rect(1,1) col(#7eeaff) img(nucleo.png frames=4 fps=6)
def corazon @rect(0.75,0.75) col(#c9344d) img(corazon.png frames=2 fps=3)
def slime @rect(1,0.75) col(#9b3fb3) img(slime.png frames=2 fps=3) +hazard
def murcielago @rect(1,0.75) col(#3c2f5c) img(murcielago.png frames=4 fps=10) +hazard
# Level pieces
def pasto @rect(1,1) col(#4fae4c) img(pasto.png tile=2) +static +col
def tierra @rect(1,1) col(#8a5633) img(tierra.png tile=2) +static +col
def piedra @rect(1,1) col(#666c8a) img(piedra.png tile=2) +static +col
def roca @rect(1,1) col(#43465e) img(piedra_relleno.png tile=2) +static +col
def plataforma @rect(1,0.5) col(#666c8a) img(plataforma.png tile) +static +col
def plataforma_movil @rect(1,0.5) col(#9aa2c0) img(plataforma_movil.png tile) +col
def caja @rect(1,1) col(#8a5633) img(caja.png) +static +col
def pinchos @rect(1,0.5) col(#9aa2c0) img(pinchos.png tile) +hazard
def vacio @rect(1,1) col(#000000) img(invisible.png) +vacio
def gatillo @rect(0.1,4) col(#000000) img(invisible.png)
def baliza @rect(1,2) col(#666c8a) img(baliza.png)
def panel @rect(1,1) col(#251c38)
def portal @rect(2,3) col(#43465e) img(portal.png)
# Decoration (no collisions)
def arbol @rect(3,4) col(#2b7a3f) img(arbol.png)
def arbol_rosa @rect(3,4) col(#9b3fb3) img(arbol_rosa.png)
def arbusto @rect(2,1) col(#2b7a3f) img(arbusto.png)
def hierba @rect(1,0.5) col(#4fae4c) img(hierba.png tile)
def hongo @rect(1,1) col(#22a6c8) img(hongo.png frames=2 fps=2)
def piedrita @rect(1.5,1) col(#666c8a) img(roca.png)
def cristales @rect(1,1) col(#22a6c8) img(cristales.png)
def antorcha @rect(0.5,1) col(#e8952e) img(antorcha.png frames=4 fps=10)
def estalactitas @rect(1,1) col(#2a2b3d) img(estalactitas.png tile=2)
def brillo @rect(3,3) col(#e8952e) img(brillo.png)
def pared @rect(1,1) col(#2a2b3d) img(pared.png tile=2)
def cartel_flecha @rect(1,1) col(#8a5633) img(cartel_flecha.png)
def cartel_salto @rect(1,1) col(#8a5633) img(cartel_salto.png)
def cartel_nucleo @rect(1,1) col(#8a5633) img(cartel_nucleo.png)
def nave_rota @rect(4,2.5) col(#9d92cf) img(nave_rota.png frames=2 fps=3)
def cohete @rect(2,4) col(#f3f0ff) img(cohete.png frames=4 fps=12)
# Sky and parallax layers (far to near)
def cielo @rect(36,20) col(#26407a) img(cielo.png parallax=0)
def nubes @rect(64,4) col(#b9b8de) img(nubes.png tile=16 parallax=0.08)
def montanas @rect(80,10) col(#3c2f5c) img(montanas.png tile=16 parallax=0.15)
def colinas @rect(112,10) col(#18244f) img(colinas.png tile=16 parallax=0.35)
def bosque @rect(160,10) col(#123524) img(bosque.png tile=16 parallax=0.6)
