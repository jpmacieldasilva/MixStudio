#!/usr/bin/env bash
# Side-by-side board comparisons and inspector crops (SetLab three levels).
set -euo pipefail
cd "$(dirname "$0")/.."
export LIBRARY_PATH="${LIBRARY_PATH:-/usr/lib/gcc/x86_64-linux-gnu/13:/usr/lib/gcc/x86_64-linux-gnu/12}"
export CXX="${CXX:-g++}"
export CC="${CC:-gcc}"
STORE="${MIXSTUDIO_STORE_MEDIA:-/cursor/stores/bc-f17bb68c-e023-4982-a956-41c30232fe31/media}"
BOARDS="${MIXSTUDIO_BOARDS:-$STORE/boards}"
mkdir -p "$STORE"

GIT_SHA="$(git rev-parse HEAD)"
export MIXSTUDIO_GIT_SHA="$GIT_SHA"

echo "=== capture build ==="
echo "git_commit=$GIT_SHA"
if command -v rustup >/dev/null 2>&1; then
  rustup run 1.92.0 cargo build --release --locked
else
  cargo build --release --locked
fi
BIN="./target/release/mixstudio"
test -x "$BIN"
stat -c 'binary_mtime=%y binary_size=%s path=%n' "$BIN"
sha256sum "$BIN" | tee "$STORE/mixstudio-capture-binary.sha256"

MANIFEST="$STORE/mixstudio-capture-manifest.json"
DEMO_ROOT="/tmp/mixstudio-boards-demo"
RUN=(timeout 90 xvfb-run -s "-screen 0 1440x900x24" -a)

shot() {
  local tab=$1 w=$2 h=$3 out=$4
  rm -rf "$DEMO_ROOT"
  mkdir -p "$DEMO_ROOT"
  local diag="$STORE/_diag-${tab}.json"
  MIXSTUDIO_VIEWPORT_W="$w" MIXSTUDIO_VIEWPORT_H="$h" \
    MIXSTUDIO_GIT_SHA="$GIT_SHA" \
    MIXSTUDIO_DEMO_TAB="$tab" \
    MIXSTUDIO_CAPTURE_DIAG="$diag" \
    MIXSTUDIO_SCREENSHOT="$STORE/$out" \
    "${RUN[@]}" "$BIN" --demo "$DEMO_ROOT" >/dev/null
  test -s "$STORE/$out"
  test -s "$diag"
  python3 -c "import json,sys; d=json.load(open(sys.argv[1])); assert d.get('transition_panel_draws',0)>0 or sys.argv[2]=='trans_empty', d; assert sys.argv[2]!='trans_l1' or (d.get('tab')=='Transition' and d.get('sel_in') is not None and d.get('inspector_h')==164), d" "$diag" "$tab"
  echo "shot $tab -> $out diag_ok $(cat "$diag")"
}

shot trans_empty 1440 900 _app-empty-1440.png
shot trans_l1 1440 900 _app-l1-1440.png
shot trans_l2 1440 900 _app-l2-1440.png
shot trans_l3 1440 900 _app-l3-1440.png
shot trans_l1 1280 800 _app-l1-1280.png

python3 - <<PY
from PIL import Image, PngImagePlugin
import json, os, hashlib
from datetime import datetime, timezone
stamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
store = "$STORE"
boards = "$BOARDS"
manifest = {
    "git_commit": "$GIT_SHA",
    "binary_sha256": open(f"{store}/mixstudio-capture-binary.sha256").read().split()[0],
}
pairs = [
    ("01-vazio.png", "_app-empty-1440.png", "mixstudio-cmp-01.png", 1440, 900),
    ("02-nivel1.png", "_app-l1-1440.png", "mixstudio-cmp-02.png", 1440, 900),
    ("03-nivel2.png", "_app-l2-1440.png", "mixstudio-cmp-03.png", 1440, 900),
    ("04-nivel3.png", "_app-l3-1440.png", "mixstudio-cmp-04.png", 1440, 900),
    ("05-nivel1-1280.png", "_app-l1-1280.png", "mixstudio-cmp-05.png", 1280, 800),
]
for board, app, out, w, h in pairs:
    bp = os.path.join(boards, board)
    ap = os.path.join(store, app)
    a = Image.open(bp).convert("RGB")
    b = Image.open(ap).convert("RGB")
    if a.size != (w, h):
        a = a.resize((w, h), Image.Resampling.LANCZOS)
    if b.size != (w, h):
        raise SystemExit(f"app capture {b.size} expected ({w},{h}) for {app}")
    combo = Image.new("RGB", (w * 2, h))
    combo.paste(a, (0, 0))
    combo.paste(b, (w, 0))
    op = os.path.join(store, out)
    info = PngImagePlugin.PngInfo()
    info.add_text("mixstudio_git", "$GIT_SHA")
    info.add_text("mixstudio_captured", stamp)
    info.add_text("mixstudio_app_sha256", hashlib.sha256(b.tobytes()).hexdigest()[:16])
    combo.save(op, pnginfo=info, compress_level=6)
    manifest[out] = {"size": combo.size, "bytes": os.path.getsize(op)}
    print(f"wrote {op} {combo.size}")

def panel_bounds(im):
    w, h = im.size
    ys = []
    for y in range(h - 300, h - 40):
        for x in range(300, w):
            r, g, b = im.getpixel((x, y))
            if b > 230 and 110 < g < 170 and r < 50:
                ys.append(y)
                break
    if not ys:
        return h - 56 - 164, h - 56
    y1 = max(ys) + 36
    y0 = y1 - 164
    return max(0, y0), min(h, y1)

l1 = Image.open(os.path.join(store, "_app-l1-1440.png")).convert("RGB")
iw, ih = l1.size
y0, y1 = panel_bounds(l1)
panel = l1.crop((280, y0, iw - 8, y1))
side = max(panel.width, panel.height)
crop_sq = Image.new("RGB", (side, side), (35, 36, 40))
crop_sq.paste(panel, ((side - panel.width) // 2, (side - panel.height) // 2))
out1 = os.path.join(store, "mixstudio-crop-nivel1.png")
crop_sq.save(out1)
assert os.path.getsize(out1) > 10_000, "nivel1 crop too small"
manifest["mixstudio-crop-nivel1.png"] = {"size": crop_sq.size, "bytes": os.path.getsize(out1)}
print(f"wrote {out1} {crop_sq.size}")

l2 = Image.open(os.path.join(store, "_app-l2-1440.png")).convert("RGB")
iw, ih = l2.size
tl = l2.crop((350, 140, 950, 340))
sq = min(tl.width, tl.height)
cx = (tl.width - sq) // 2
tl_sq = tl.crop((cx, 0, cx + sq, sq))
out2 = os.path.join(store, "mixstudio-crop-nivel2-curvas.png")
tl_sq.save(out2)
assert os.path.getsize(out2) > 4_000, "nivel2 crop too small"
manifest["mixstudio-crop-nivel2-curvas.png"] = {"size": tl_sq.size, "bytes": os.path.getsize(out2)}
print(f"wrote {out2} {tl_sq.size}")

with open("$MANIFEST", "w") as f:
    json.dump(manifest, f, indent=2)
print("manifest", "$MANIFEST")
PY

echo "artifacts: $STORE/mixstudio-cmp-0*.png mixstudio-crop-*.png"