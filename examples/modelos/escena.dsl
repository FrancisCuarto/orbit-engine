# Ejemplo de Orbit Engine: modelos 3D (.glb) sobre cuerpos simples.
# Los modelos están en assets/ y se hicieron con Sculta (make_model).
# El cuerpo (@box, @sphere) es con lo que se choca; el modelo es solo el aspecto.
scene modelos mode=3d bg=#9fc5e8
def arbol @box(1.2,1.7,1.2) col(#33aa44) mdl(arbol.glb) +static +col
e piso @box(24,1,10) at(0,-0.5,0) col(#5a8a4a) +static +col
e casa @box(2.3,1.9,1.7) at(-6,0.95,-2) col(#e0c8a0) mdl(casa.glb) +static +col
e arbol1 :arbol at(-2,0.85,-2.5)
e arbol2 :arbol at(2.5,0.85,-3)
e jugador @box(1,2,1) at(-4,3,0) col(#4cc9f0) +dyn +col +ctrl_basic
e moneda @sphere(0.4) at(6,1.2,0) col(#ffd166) mdl(moneda.glb) +static +goal
on goal -> win
on oob -> respawn
