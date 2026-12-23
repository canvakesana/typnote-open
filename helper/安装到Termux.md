# typst-sync-helper 安装到 Termux（扩展包方式）

`typst-sync-helper` 是 `typnote` 的「外调 Termux」扩展包：单次 Typst 编译同时产出 PDF 与
源码↔页面同步映射（`*.map2`），不依赖 APK 内置编译器，APK 仍是 `base` 路线（~180 KB）。
本文件只负责把 helper 装进 **Termux**；是否让 `~/bin/tbuild` 优先调用 helper 由后续接入步骤决定。

## 1. 选择 ABI

压缩包在仓库 `helper/dist/`（`typnote-helper-0.1.1-aarch64.zip` / `typnote-helper-0.1.1-x86.zip`）。
在 Termux 里执行：

```bash
uname -m
```

| 输出 | 设备 | 使用文件 |
|---|---|---|
| `aarch64` | 绝大多数真机（arm64-v8a） | `typnote-helper-0.1.1-aarch64.zip` |
| `i686` 或 `i386` | x86 模拟器（如夜神 32 位） | `typnote-helper-0.1.1-x86.zip` |
| `x86_64` | 64 位 x86 模拟器/设备 | 暂无现成包，按第 6 节自行编译（`x86_64-linux-android`） |

压缩包与本文件放在同一目录，包内只有一个可执行文件 `typst-sync-helper`。

SHA-256（校验用，可选）：

| 压缩包 | 大小（字节） | SHA-256 |
|---|---|---|
| `typnote-helper-0.1.1-aarch64.zip` | 16,416,434 | `fd91171fe49cbe2b34a89a6b8d66e0e26cb82252d5f5c45f5e70f225b38cdad5` |
| `typnote-helper-0.1.1-x86.zip` | 17,481,698 | `3a4ee504905668831c9374501a018410a1329e80ebc42a08c180739bd4d1a3f9` |
Android 7.0+（API 24+）均可运行；Termux 本身无需 root。

## 2. 安装位置（约定）

```text
$HOME/.typstnote/ext/tbuild/0.1.0/typst-sync-helper
```

`/sdcard`（共享存储）默认禁止执行二进制，所以必须先复制到 Termux 私有目录再 `chmod 755`。
`$HOME` 在 Termux 中通常是 `/data/data/com.termux/files/home`。

## 3. 安装

### 方式 A：手机上直接解压（推荐）

1. 用浏览器或 GitHub App 下载对应 ABI 的 zip，保存到手机「下载」目录（`Download/`）。
2. 打开 Termux（首次需执行一次 `termux-setup-storage` 授权存储权限），执行：

```bash
pkg install -y unzip        # 若未安装 unzip
mkdir -p "$HOME/.typstnote/ext/tbuild/0.1.0"
unzip -o "$HOME/storage/downloads/typnote-helper-0.1.1-aarch64.zip" \
  -d "$HOME/.typstnote/ext/tbuild/0.1.0/"
chmod 755 "$HOME/.typstnote/ext/tbuild/0.1.0/typst-sync-helper"
```

> 把文件名换成第 1 节查到的 ABI 对应 zip；若你的下载目录不是 `Download`，用 `ls ~/storage/` 确认。

### 方式 B：电脑用 adb 推送到共享存储，再在 Termux 里复制

```bash
# 电脑端（把 zip 推到手机共享存储；也可直接推解压后的二进制）
adb push typnote-helper-0.1.1-x86.zip /sdcard/Download/
```

然后在 **Termux 里**执行：

```bash
mkdir -p "$HOME/.typstnote/ext/tbuild/0.1.0"
cp "$HOME/storage/downloads/typnote-helper-0.1.1-x86.zip" /tmp/helper.zip
unzip -o /tmp/helper.zip -d "$HOME/.typstnote/ext/tbuild/0.1.0/"
chmod 755 "$HOME/.typstnote/ext/tbuild/0.1.0/typst-sync-helper"
rm -f /tmp/helper.zip
```

> 注意：`adb shell cp ...` 是以 `shell` 用户执行，写不了 Termux 私有目录，所以复制/解压必须在 Termux 内完成。

### 方式 C：root（夜神等模拟器调试用）

```bash
adb push typst-sync-helper /sdcard/tn-helper
adb shell "su -c 'mkdir -p /data/data/com.termux/files/home/.typstnote/ext/tbuild/0.1.0 && \
  cp /sdcard/tn-helper /data/data/com.termux/files/home/.typstnote/ext/tbuild/0.1.0/typst-sync-helper && \
  chmod 755 /data/data/com.termux/files/home/.typstnote/ext/tbuild/0.1.0/typst-sync-helper && \
  chown 10042:10042 /data/data/com.termux/files/home/.typstnote/ext/tbuild/0.1.0/typst-sync-helper && rm -f /sdcard/tn-helper'"
```

## 4. 验证

```bash
HELPER="$HOME/.typstnote/ext/tbuild/0.1.0/typst-sync-helper"
"$HELPER" version
```

应输出类似：

```json
{"name":"typst-sync-helper","version":"0.1.0","typst":"0.15.1","map":"v2","ide":true,"serve":true}
```

> 版本字段：`Cargo.toml` 的 `package.version` 为 `0.1.0`；发布包文件名 `0.1.1` 是最新构建代号（含 `ide`、`serve`、按页渲染/页视觉哈希、PNG 缓存上限、请求优先级等）。

（Android 7 上首次运行可能打印一行
`WARNING: linker: ... unsupported flags DT_FLAGS_1=0x8000001`，属 bionic 对较新链接参数的提示，不影响运行。）

## 5. 试编译并生成 map2

仓库根目录按你的实际路径修改（Termux 里共享存储通常是 `~/storage/shared`）：

```bash
ROOT="$HOME/storage/shared/Documents/TypstNotes"

"$HELPER" compile \
  --root "$ROOT" \
  --main notes/font-test-v3.typ \
  --pdf "$ROOT/build/notes/font-test-v3.pdf" \
  --map "$ROOT/build/notes/font-test-v3.pdf.map2" \
  --font-path "$HOME/storage/shared/Fonts"
```

成功时 stdout 输出一行 JSON，例如：

```json
{"ok":true,"durationMs":370,"compileMs":357,"mapMs":1,"pdfMs":12,"pages":1,"entries":53,...,"diagnostics":[]}
```

- 失败时退出码非 0，`ok=false`，`diagnostics[]` 带 `file/line/col/message`。
- `--map` 省略时默认写到 `<pdf>.map2`。
- 字体：helper 自带 Typst 嵌入默认字体 + 自动加载 `$ROOT/fonts`，`--font-path` 可再追加（例如 `/storage/emulated/0/Fonts`），可重复传入多个目录。
- 默认字体/字号（可选）：`--default-font "SimSun" --default-size 12`，只在文档没有显式 `#set text(size:/font:)` 时生效。
- 手动试编译可先用单独文件名（如 `*-helper.pdf` / `*.map2`）避免覆盖正在预览的 PDF；从 App 点编译会正常覆盖并自动读取 `.map2`。

当前状态（已接入）：装好 helper 后，
- App 编译按钮直接通过 `/system/bin/sh` exec `$HOME/.typstnote/ext/tbuild/*/typst-sync-helper`（跳过 Termux bash 启动），找不到才回退 Termux bash + `~/bin/tbuild`；
- `~/bin/tbuild` 也会自动优先调用 helper，helper 不存在时回退旧的 `typst compile` + 插入 metadata + `typst query` 流程；
- PDF 预览优先读取 `<pdf>.map2`（v2，单文件主文档点击定位），没有可用 map2 时回退旧 `.map`。

## 6. 自行编译 / 多 ABI（可选）

源码在本仓库 `helper/`（`src/main.rs`、`Cargo.toml`、`Cargo.lock`、`build-android.sh`、`build-windows.sh`），需要 Rust 工具链与 Android NDK（r27）：

```bash
export ANDROID_NDK_HOME=/path/to/android-ndk-r27
rustup target add aarch64-linux-android i686-linux-android
cd helper
bash build-android.sh aarch64-linux-android --fast   # 输出 target/aarch64-linux-android/release/typst-sync-helper
bash build-android.sh i686-linux-android --fast      # x86 模拟器
```

- 去掉 `--fast` 会启用 `lto=true` 生产配置（体积更小、编译更慢）。
- Android 交叉编译不需要装 Termux 里的 Rust；在电脑上编译后按第 3 节复制进 Termux 即可。
- Windows 桌面版：`bash build-windows.sh`（MSVC 或 MinGW64 工具链，详见 `helper/README.md`）。

## 7. 更新与卸载

- 更新：覆盖 `$HOME/.typstnote/ext/tbuild/<新版本>/typst-sync-helper` 并 `chmod 755`，旧版本目录可保留。
- 卸载：`rm -rf "$HOME/.typstnote/ext/tbuild/0.1.0"` 即可，不影响 Termux 其它软件与笔记文件。
- 排障：`ls -l` 确认权限为 `-rwxr-xr-x`；确认 ABI 与 `uname -m` 一致（否则报 `exec format error` / `cannot execute`）；确认 `--root` 目录下存在 `--main` 文件。
