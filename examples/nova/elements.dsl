# Orbit Engine demo "Nova": the elements every scene of the game shares (16 px = 1 unit).
# Characters and pick-ups
def nova @rect(0.75,1) col(#f3f0ff) img(nova.png frames=6 fps=10) +dyn +col +ctrl_basic +hp(5)
def star @circle(0.375) col(#ffd75e) img(star.png frames=4 fps=8)
def core @rect(1,1) col(#7eeaff) img(core.png frames=4 fps=6)
def heart @rect(0.75,0.75) col(#c9344d) img(heart.png frames=2 fps=3)
def slime @rect(1,0.75) col(#9b3fb3) img(slime.png frames=2 fps=3) +hazard
def bat @rect(1,0.75) col(#3c2f5c) img(bat.png frames=4 fps=10) +hazard
# Level pieces
def grass @rect(1,1) col(#4fae4c) img(grass.png tile=2) +static +col
def dirt @rect(1,1) col(#8a5633) img(dirt.png tile=2) +static +col
def stone @rect(1,1) col(#666c8a) img(stone.png tile=2) +static +col
def rock @rect(1,1) col(#43465e) img(stone_fill.png tile=2) +static +col
def platform @rect(1,0.5) col(#666c8a) img(platform.png tile) +static +col
def moving_platform @rect(1,0.5) col(#9aa2c0) img(moving_platform.png tile) +col
def crate @rect(1,1) col(#8a5633) img(crate.png) +static +col
def spikes @rect(1,0.5) col(#9aa2c0) img(spikes.png tile) +hazard
def pit @rect(1,1) col(#000000) img(invisible.png) +pit
def trigger @rect(0.1,4) col(#000000) img(invisible.png)
def beacon @rect(1,2) col(#666c8a) img(beacon.png)
def panel @rect(1,1) col(#251c38)
def portal @rect(2,3) col(#43465e) img(portal.png)
# Decoration (no collisions)
def tree @rect(3,4) col(#2b7a3f) img(tree.png)
def pink_tree @rect(3,4) col(#9b3fb3) img(pink_tree.png)
def bush @rect(2,1) col(#2b7a3f) img(bush.png)
def tufts @rect(1,0.5) col(#4fae4c) img(tufts.png tile)
def mushroom @rect(1,1) col(#22a6c8) img(mushroom.png frames=2 fps=2)
def pebble @rect(1.5,1) col(#666c8a) img(rock.png)
def crystals @rect(1,1) col(#22a6c8) img(crystals.png)
def torch @rect(0.5,1) col(#e8952e) img(torch.png frames=4 fps=10)
def stalactites @rect(1,1) col(#2a2b3d) img(stalactites.png tile=2)
def glow @rect(3,3) col(#e8952e) img(glow.png)
def wall @rect(1,1) col(#2a2b3d) img(wall.png tile=2)
def sign_arrow @rect(1,1) col(#8a5633) img(sign_arrow.png)
def sign_jump @rect(1,1) col(#8a5633) img(sign_jump.png)
def sign_core @rect(1,1) col(#8a5633) img(sign_core.png)
def crashed_ship @rect(4,2.5) col(#9d92cf) img(crashed_ship.png frames=2 fps=3)
def rocket @rect(2,4) col(#f3f0ff) img(rocket.png frames=4 fps=12)
# Sky and parallax layers (far to near)
def sky @rect(36,20) col(#26407a) img(sky.png parallax=0)
def clouds @rect(64,4) col(#b9b8de) img(clouds.png tile=16 parallax=0.08)
def mountains @rect(80,10) col(#3c2f5c) img(mountains.png tile=16 parallax=0.15)
def hills @rect(112,10) col(#18244f) img(hills.png tile=16 parallax=0.35)
def forest @rect(160,10) col(#123524) img(forest.png tile=16 parallax=0.6)
