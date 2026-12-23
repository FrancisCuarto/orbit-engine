#!/usr/bin/env bash
# Instala el desarrollo automático de Orbit Engine en este PC. Se puede ejecutar varias veces.
set -euo pipefail

REPO_URL="https://github.com/FrancisCuarto/orbit-engine.git"
CLON="$HOME/.local/share/orbit-auto/repo"
CONFIG_DIR="$HOME/.config/orbit-auto"
STATE_DIR="$HOME/.local/state/orbit-auto"
UNIT_DIR="$HOME/.config/systemd/user"
HERE="$(cd "$(dirname "$0")" && pwd)"

falta() { echo "✗ $1"; exit 1; }

echo "→ Comprobando herramientas"
command -v git >/dev/null || falta "Falta git."
command -v gh >/dev/null || falta "Falta gh (GitHub CLI)."
gh auth status >/dev/null 2>&1 || falta "gh no tiene sesión iniciada: ejecuta 'gh auth login'."
command -v agy >/dev/null || falta "Falta agy (Antigravity CLI)."
command -v cargo >/dev/null || falta "Falta cargo (Rust)."
python3 -c 'import sys; sys.exit(0 if sys.version_info >= (3, 11) else 1)' \
  || falta "Hace falta Python 3.11 o más nuevo."
command -v claude >/dev/null || echo "  (aviso) No está claude: los papeles de Claude solo usarán agy."

echo "→ Clon de trabajo en $CLON"
if [ -d "$CLON/.git" ]; then
  git -C "$CLON" fetch --prune origin
else
  mkdir -p "$(dirname "$CLON")"
  git clone "$REPO_URL" "$CLON"
fi
git -C "$CLON" checkout -q --detach origin/develop

echo "→ Configuración"
mkdir -p "$CONFIG_DIR" "$STATE_DIR/estado" "$STATE_DIR/informes/diario"
if [ ! -f "$CONFIG_DIR/config.toml" ]; then
  cp "$HERE/config.ejemplo.toml" "$CONFIG_DIR/config.toml"
  echo "  creada $CONFIG_DIR/config.toml (edítala para cambiar horario y presupuesto)"
else
  echo "  ya existe $CONFIG_DIR/config.toml, no se toca"
fi

echo "→ Etiquetas en GitHub"
(cd "$CLON/auto" && python3 -m orbit_auto etiquetas)

echo "→ Temporizador (systemd de usuario)"
mkdir -p "$UNIT_DIR"
cp "$HERE/systemd/orbit-auto.service" "$HERE/systemd/orbit-auto.timer" "$UNIT_DIR/"
systemctl --user daemon-reload
systemctl --user enable --now orbit-auto.timer
loginctl enable-linger "$USER" 2>/dev/null || echo "  (aviso) No se pudo activar linger: el PC tiene que tener tu sesión abierta."

echo
echo "Listo. Cada noche a las 02:00 trabaja hasta las 07:00 (según tu config)."
echo "  Ver qué hace:   journalctl --user -u orbit-auto -f"
echo "  Pausar:         crea un issue con la etiqueta 'pausa' (o sube auto/PAUSA a develop)"
echo "  Probar ahora:   cd $CLON/auto && python3 -m orbit_auto run"
