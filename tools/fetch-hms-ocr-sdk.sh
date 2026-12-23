#!/usr/bin/env bash
# 仅保留下载来源与依赖坐标的闭源组件拉取脚本（不含任何 SDK 源码/二进制）。
# 用途：baseOcr 测试/构建前，从华为官方 Maven 下载 HMS ML Kit OCR 3.11.0.301 的 AAR/JAR，
#       解包为 ocr-sdk/3.11.0.301/{jars,lib/arm64-v8a,assets} 供 build-apk.sh 使用。
# 用法：bash tools/fetch-hms-ocr-sdk.sh [输出目录]
# 许可：HMS ML Kit 为闭源组件，受《华为机器学习服务使用协议》约束；
#       请勿把下载产物提交到本仓库或再分发 SDK 本身。
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
LIST="$ROOT/tools/hms-ocr-3.11.0.301.deplist"
OUT="${1:-$ROOT/ocr-sdk/3.11.0.301}"
HUAWEI="https://developer.huawei.com/repo"
CENTRAL="https://repo1.maven.org/maven2"
[ -f "$LIST" ] || { echo "缺少依赖清单：$LIST" >&2; exit 1; }
mkdir -p "$OUT/_dl" "$OUT/jars" "$OUT/lib/arm64-v8a" "$OUT/assets"

while IFS= read -r line; do
  case "$line" in ''|\#*) continue ;; esac
  g="${line%%:*}"; rest="${line#*:}"; a="${rest%%:*}"; v="${rest#*:}"
  gp="$(echo "$g" | tr '.' '/')"
  dest="$OUT/_dl/$a-$v"
  got=""
  for ext in aar jar; do
    for base in "$HUAWEI" "$CENTRAL"; do
      url="$base/$gp/$a/$v/$a-$v.$ext"
      if curl -fsSL --connect-timeout 15 --max-time 180 -o "$dest.$ext" "$url"; then got="$dest.$ext"; break 2; fi
    done
  done
  if [ -z "$got" ]; then echo "下载失败：$g:$a:$v" >&2; exit 2; fi
  echo "  ok $g:$a:$v ($(stat -c%s "$got" 2>/dev/null || wc -c < "$got") bytes)"
done < "$LIST"

python - "$OUT" <<'PY'
import os, sys, zipfile, shutil
out = sys.argv[1]
jar_dir = os.path.join(out, 'jars')
lib_dir = os.path.join(out, 'lib', 'arm64-v8a')
asset_dir = os.path.join(out, 'assets')
dl = os.path.join(out, '_dl')
nj = ns = 0
for fn in sorted(os.listdir(dl)):
    p = os.path.join(dl, fn)
    if fn.endswith('.jar'):
        name, ver = fn[:-4].rsplit('-', 1)
        shutil.copyfile(p, os.path.join(jar_dir, f'{name}-{ver}.jar')); nj += 1
        continue
    if not fn.endswith('.aar'):
        continue
    base = fn[:-4]
    name, ver = base.rsplit('-', 1)
    z = zipfile.ZipFile(p)
    names = z.namelist()
    if 'classes.jar' in names:
        open(os.path.join(jar_dir, f'{name}-{ver}.jar'), 'wb').write(z.read('classes.jar')); nj += 1
    for n in names:
        if n.startswith('jni/arm64-v8a/') and n.endswith('.so'):
            open(os.path.join(lib_dir, os.path.basename(n)), 'wb').write(z.read(n)); ns += 1
        elif n.startswith('assets/') and not n.endswith('/'):
            rel = n[len('assets/'):]
            if rel.startswith('kpms-') or rel.startswith('modules/'):
                continue
            dest = os.path.join(asset_dir, rel)
            os.makedirs(os.path.dirname(dest), exist_ok=True)
            open(dest, 'wb').write(z.read(n))
print(f'提取完成：{nj} 个 jar、{ns} 个 so 到 {out}')
PY
rm -rf "$OUT/_dl"
echo "完成：$OUT（可在 .gitignore 中忽略；不要提交到仓库）"
