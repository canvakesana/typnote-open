#!/usr/bin/env bash
# 拉取 OCR 开源组件（RapidOCR 3.10.1 默认 PP-OCRv6 small 模型 + ONNX Runtime 1.20.0 Android 封装/原生库）
# 到本地 E:/typst-mobile/ocr-sdk/rapidocr/（已 .gitignore，不提交），并打联网安装包 typnote-ocr-ppocrv6-pack.zip。
# 用法：bash tools/fetch-rapidocr-sdk.sh
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$ROOT/ocr-sdk/rapidocr"
TMP="$ROOT/ocr-sdk/_tmp_fetch"
ORT_VER="1.20.0"
ORT_URL="https://repo1.maven.org/maven2/com/microsoft/onnxruntime/onnxruntime-android/${ORT_VER}/onnxruntime-android-${ORT_VER}.aar"
RAPIDOCR_VER="3.10.1"
PYTHON="${PYTHON:-python}"

rm -rf "$TMP"; mkdir -p "$TMP" "$OUT/libs/arm64-v8a" "$OUT/models"

echo "== 1. ONNX Runtime ${ORT_VER} (Maven Central) =="
curl -L --fail -o "$TMP/ort.aar" "$ORT_URL"
"$PYTHON" - "$TMP/ort.aar" "$OUT" <<'PY'
import sys, zipfile, os, shutil
aar, out = sys.argv[1], sys.argv[2]
with zipfile.ZipFile(aar) as z:
    for arc, dst in [("classes.jar", "onnxruntime-android-1.20.0-classes.jar"),
                     ("jni/arm64-v8a/libonnxruntime.so", "libs/arm64-v8a/libonnxruntime.so"),
                     ("jni/arm64-v8a/libonnxruntime4j_jni.so", "libs/arm64-v8a/libonnxruntime4j_jni.so")]:
        target = os.path.join(out, dst)
        os.makedirs(os.path.dirname(target), exist_ok=True)
        with z.open(arc) as src, open(target, "wb") as f:
            shutil.copyfileobj(src, f)
        print("  +", dst)
PY

echo "== 2. RapidOCR ${RAPIDOCR_VER} (PyPI wheel 内自带 PP-OCRv6 small det/rec + cls 模型) =="
"$PYTHON" -m pip download --no-deps -q -d "$TMP" "rapidocr==${RAPIDOCR_VER}"
"$PYTHON" - "$TMP" "$OUT" <<'PY'
import sys, zipfile, os, glob, shutil
tmp, out = sys.argv[1], sys.argv[2]
whl = glob.glob(os.path.join(tmp, "rapidocr-*.whl"))[0]
mapping = {
    "PP-OCRv6_det_small.onnx": "det.onnx",
    "PP-OCRv6_rec_small.onnx": "rec.onnx",
    "ch_ppocr_mobile_v2.0_cls_mobile.onnx": "cls.onnx",
}
with zipfile.ZipFile(whl) as z:
    for n in z.namelist():
        base = os.path.basename(n)
        if n.startswith("rapidocr/models/") and base in mapping:
            with z.open(n) as src, open(os.path.join(out, "models", mapping[base]), "wb") as f:
                shutil.copyfileobj(src, f)
            print("  +", mapping[base], "<= rapidocr/models/" + base)
PY

echo "== 3. 写 meta 并打包联网安装 zip =="
cat > "$OUT/meta.txt" <<EOF
engine=RapidOCR (PP-OCRv6 small det/rec + PP-OCRv4 cls)
pack_version=1
abi=arm64-v8a
onnxruntime=${ORT_VER}
EOF
"$PYTHON" - "$OUT" "$ROOT" <<'PY'
import sys, zipfile, os
out, root = sys.argv[1], sys.argv[2]
pack = os.path.join(root, "ocr-sdk", "typnote-ocr-ppocrv6-pack.zip")
files = ["meta.txt", "models/det.onnx", "models/rec.onnx", "models/cls.onnx",
         "libs/arm64-v8a/libonnxruntime.so", "libs/arm64-v8a/libonnxruntime4j_jni.so"]
if os.path.exists(pack): os.remove(pack)
with zipfile.ZipFile(pack, "w", zipfile.ZIP_DEFLATED) as z:
    for rel in files:
        z.write(os.path.join(out, rel), rel)
print("pack:", pack, os.path.getsize(pack), "bytes")
PY
rm -rf "$TMP"
echo "DONE: $OUT"
