#!/bin/bash
# Tunes Le Mans Ultimate's VR graphics for an RX 6600 + Quest 2.
#
#   ./lmu-vr-tune.sh              balanced: 70 % scale, MSAA 2x; aimed at a steady 72 fps
#   ./lmu-vr-tune.sh sharp        80 % scale; try it if balanced sits well above 72
#   ./lmu-vr-tune.sh restore      put back the files from before the first run
#   ./lmu-vr-tune.sh show         print what's set now
#
# Everything it touches is backed up to UserData/tune-backup-<date>/ first.
# Run it with the game closed.
set -e
LMU="${LMU_DIR:-$HOME/.steam/debian-installation/steamapps/common/Le Mans Ultimate}"
VR="$LMU/UserData/Config_DX11_VR.ini"
SET="$LMU/UserData/player/Settings.JSON"
[ -f "$VR" ] && [ -f "$SET" ] || { echo "Can't find the game at $LMU (set LMU_DIR=... if it's elsewhere)"; exit 1; }
pgrep -f "Le Mans Ultimate.exe" >/dev/null && { echo "Close Le Mans Ultimate first."; exit 1; }

ini_get() { grep -E "^$1=" "$VR" | head -1 | cut -d= -f2 | tr -d '\r'; }
ini_set() { sed -i "s/^$1=.*/$1=$2/" "$VR"; echo "  $1 = $2"; }
json_set() {   # section key value
python3 - "$SET" "$1" "$2" "$3" <<'PY'
import json, sys
p, sec, key, val = sys.argv[1:]
d = json.load(open(p))
try: v = json.loads(val)
except ValueError: v = val
old = d.get(sec, {}).get(key)
d.setdefault(sec, {})[key] = v
# the game writes 2-space indents with Windows line endings; keep it that way
text = json.dumps(d, indent=2, ensure_ascii=False).replace("\n", "\r\n") + "\r\n"
open(p, "w", newline="").write(text)
print(f"  {sec} / {key} = {v}  (was {old})")
PY
}

case "${1:-balanced}" in
show)
  for k in RenderScale MSAA UseFXAA UpscaleMethod UpscaleSharpness EPostProcessingSettings VrMirror; do echo "$k = $(ini_get $k)"; done
  python3 -c "
import json; g=json.load(open('$SET'))['Graphic Options']
for k in ['Shadows','Shadow Blur','Environment Reflections','Road Reflections','Texture Detail','Texture Filter','Max Visible Vehicles','Auto Detail Framerate','Rain FX Quality','Rearview Particles','Opponent Detail','Player Detail','Track Detail']: print(k,'=',g.get(k))"
  exit 0 ;;
restore)
  B=$(ls -d "$LMU"/UserData/tune-backup-* 2>/dev/null | head -1)
  [ -n "$B" ] || { echo "No backup found."; exit 1; }
  cp "$B/Config_DX11_VR.ini" "$VR"; cp "$B/Settings.JSON" "$SET"
  echo "Restored from $B"; exit 0 ;;
balanced|sharp) ;;
*) echo "usage: $0 [balanced|sharp|restore|show]"; exit 1 ;;
esac

if ! ls -d "$LMU"/UserData/tune-backup-* >/dev/null 2>&1; then
  B="$LMU/UserData/tune-backup-$(date +%Y-%m-%d_%H%M)"; mkdir -p "$B"
  cp "$VR" "$SET" "$B/"; echo "Backed up to $B"
fi

echo "Config_DX11_VR.ini:"
# MSAA 4x at 59% render scale is the wrong way round on an RX 6600: the MSAA costs
# a lot and the low scale makes everything blurry. Render higher, use 2x MSAA,
# drop FXAA (it smears in VR) and let the upscaler sharpen a touch less.
# measured on an RX 6600: about 62 fps at 66 % with MSAA 4x; MSAA 2x and no reflections
# buy back more than the 70 % costs
if [ "$1" = "sharp" ]; then ini_set RenderScale 0.800; else ini_set RenderScale 0.700; fi
ini_set MSAA 2
ini_set UseFXAA 0
ini_set UpscaleMethod 1
ini_set UpscaleSharpness 0.600
ini_set EPostProcessingSettings 1
sed -i 's/\r$//; s/$/\r/' "$VR"   # the game writes Windows line endings

echo "Settings.JSON:"
json_set "Graphic Options" "Environment Reflections" 0     # live cube-map reflections, cost with little to show in VR
json_set "Graphic Options" "Road Reflections" 0
json_set "Graphic Options" "Shadows" 1
json_set "Graphic Options" "Shadow Blur" 0
json_set "Graphic Options" "Texture Filter" 4             # 8x anisotropic: nearly free, much sharper road ahead
json_set "Graphic Options" "Rain FX Quality" 0
json_set "Graphic Options" "Rearview Particles" false
json_set "Graphic Options" "Auto Detail Framerate" 70     # drop detail by itself if it dips under 70 fps
json_set "Graphic Options" "Max Visible Vehicles" 8
echo
echo "Done ($1). In the headset, also set WiVRn/SteamVR to 72 Hz if it isn't: steadier than 90 on this card."
echo "If it stutters: ./lmu-vr-tune.sh balanced (from sharp), or ./lmu-vr-tune.sh restore."
