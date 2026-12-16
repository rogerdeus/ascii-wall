#!/usr/bin/env bash
# Instala (ou atualiza) o plugin ASCII Wall no Plasma 6.
set -e
cd "$(dirname "$0")/plugin"
if kpackagetool6 --type Plasma/Wallpaper --list 2>/dev/null | grep -q local.asciiwall; then
    kpackagetool6 --type Plasma/Wallpaper --upgrade .
else
    kpackagetool6 --type Plasma/Wallpaper --install .
fi
echo "Pronto. Reinicie o Plasma para carregar: systemctl --user restart plasma-plasmashell"
