# Shared 3D elements for Faro Astral
def lumen @box(0.7,1,0.7) col(#56d6f5) mdl(lumen_bot.glb) sfx(jump=sfx_jump.wav hurt=sfx_hurt.wav vol=0.7) +dyn +col +ctrl_basic +hp(3)
def isla @box(4,1.2,4) col(#3d4b6e) mdl(island_stone.glb) +static +col
def bloque @box(2,1,2) col(#4b5b82) mdl(island_tile.glb) +static +col
def puente @box(2.2,0.45,2.2) col(#64b5f6) mdl(bridge_platform.glb) +col
def fragmento @sphere(0.45) col(#7ceeff) mdl(astral_shard.glb)
def interruptor @box(0.9,0.75,0.9) col(#394973) mdl(rune_switch_off.glb) +static +col
def barrera @box(2.4,3,0.5) col(#f72585) mdl(energy_gate_closed.glb fit=stretch) +static +col
def portal @box(2.2,2.6,0.8) col(#56f0ff) mdl(portal_arch.glb)
def centinela @sphere(0.55) col(#ff5c7a) mdl(sentinel_drone.glb) +hazard
def espinas @box(1.8,0.5,1.8) col(#9c36b5) mdl(void_spikes.glb) +hazard
def corazon @sphere(0.4) col(#ff5e84) mdl(heart_cell.glb)
def faro_torre @box(2.8,5.2,2.8) col(#d9c79e) mdl(lighthouse_off.glb) +static +col
def pilar @box(0.8,2.32,0.8) col(#6f7b9e) mdl(ruin_pillar.glb) +static +col
def farol @box(0.5,1.3,0.5) col(#ffd75e) mdl(star_lantern.glb) +static +col
