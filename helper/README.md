# typst-sync-helper

TypstNote 的「外调 Termux」扩展包：Rust 单二进制，给手机端提供 Typst 0.15.1 的编译、同步映射、语法检查/补齐、常驻快速编译与按页渲染。

- 一次 `typst::compile` 同时产出 PDF 与「源码行 ↔ PDF 页面坐标」同步映射（`.map2`，map v2）
- 不修改原文档、不插入 metadata、不做第二次 `typst query`
- 支持 `ide` 语法检查 / 语法补齐（官方 `typst-ide`）
- 支持 `serve` 常驻模式（预热字体与 World，请求排队按优先级处理）
- 支持按页渲染 PNG（供手机快速阅读/低清背景图，带页视觉哈希与 LRU 缓存）
- 可在 Termux 中运行（Android API 24+），也可在 Windows 桌面运行

设计细节见 [`../编译同步-设计.md`](../编译同步-设计.md)。

## 文件

```text
helper/
  src/main.rs            全部 Rust 源码
  Cargo.toml             依赖声明
  Cargo.lock             依赖版本锁定
  build-android.sh       Android 交叉编译（NDK r27）
  build-windows.sh       Windows 桌面版构建
  dist/                  预编译发布包（zip 内只有一个可执行文件 typst-sync-helper）
  安装到Termux.md         手机上安装/验证步骤
```

## 下载

| 文件 | 适用 | 大小（字节） | SHA-256 |
|---|---|---|---|
| `dist/typnote-helper-0.1.2-aarch64.zip` | 真机 arm64（aarch64） | 16,418,559 | `994dfb44a9e226bf34ba2349d9ae28c5188f35eecc8b97edd9d891c89266e1c1` |
| `dist/typnote-helper-0.1.2-x86.zip` | x86 模拟器 / 32 位 x86 | 19,612,243 | `c790894af88dc6e1b4202bfbabccbdcbf878a455d05cafab2763f04a216201e8` |
| `dist/typnote-helper-0.1.1-aarch64.zip` | 真机 arm64（旧版） | 16,416,434 | `fd91171fe49cbe2b34a89a6b8d66e0e26cb82252d5f5c45f5e70f225b38cdad5` |
| `dist/typnote-helper-0.1.1-x86.zip` | x86 模拟器（旧版） | 17,481,698 | `3a4ee504905668831c9374501a018410a1329e80ebc42a08c180739bd4d1a3f9` |

> 版本说明：`Cargo.toml` 的 `package.version` 为 `0.1.2`（`version` 子命令输出的 `version` 字段取自它）；
> 发布包文件名 `0.1.2` 为最新构建代号：在 0.1.1 基础上增加编译期非常规字符转义（`escape_unusual_typ`/`read_text_lossy`：C0/C1、NBSP/SHY、零宽字符、双向控制符、PUA 等转 \u{hex}，非法 UTF-8→U+FFFD，跳过 raw 反引号段）。

## 安装到 Termux

见 [`安装到Termux.md`](安装到Termux.md)。简要：

```bash
# Termux 内（先 termux-setup-storage 授权，下载 zip 到 ~/storage/downloads）
pkg install -y unzip
mkdir -p "$HOME/.typstnote/ext/tbuild/0.1.0"
unzip -o "$HOME/storage/downloads/typnote-helper-0.1.1-aarch64.zip" \
  -d "$HOME/.typstnote/ext/tbuild/0.1.0/"
chmod 755 "$HOME/.typstnote/ext/tbuild/0.1.0/typst-sync-helper"
"$HOME/.typstnote/ext/tbuild/0.1.0/typst-sync-helper" version
```

正常输出类似：

```json
{"name":"typst-sync-helper","version":"0.1.0","typst":"0.15.1","map":"v2","ide":true,"serve":true}
```

## 用法

```text
typst-sync-helper version
typst-sync-helper compile --root R --main M --pdf P [--map U] [--font-path F]... [--default-font F] [--default-size N]
typst-sync-helper ide --action check|complete --root R --main M [--pos N] [--explicit 1] [--overlay O]
typst-sync-helper serve --root R --req-dir D --res-dir D2 [--stop-file F] [--idle-sec N]
```

### compile

```bash
typst-sync-helper compile \
  --root /path/to/vault \
  --main notes/x.typ \
  --pdf build/notes/x.pdf \
  --map build/notes/x.pdf.map2 \
  --font-path /path/to/fonts \
  --default-font "SimSun" --default-size 12
```

- stdout 输出单行 JSON：`ok / durationMs / compileMs / mapMs / pdfMs / pages / entries / diagnostics[]`
- 失败退出码非 0，`diagnostics[]` 含 `severity/file/line/col/message`
- 字体：内嵌默认字体 + `root/fonts` + `root/../Fonts` + 所有 `--font-path`（可多次传入）
- 默认字体/字号仅在文档没有显式 `#set text(...)` 时生效（自动修正行号偏移）
- `--map` 省略时默认写到 `<pdf>.map2`

### ide

- `--action check`：返回编译诊断（JSON）
- `--action complete`：返回光标处补全候选（JSON）
- `--overlay O`：用未保存文本临时覆盖主文件（不改磁盘文件）

### serve（常驻模式）

客户端把请求 JSON 写到 `--req-dir/<id>.json`，helper 处理后把响应写到 `--res-dir/<id>.json`（`{"exit":code,"out":"..."}`）。

请求的 `action`：

| action | 作用 | 优先级 |
|---|---|---|
| `compile` | 编译并写 PDF/map，带整次缓存与 `DOC_CACHE`/页哈希复用 | 0 |
| `pages` | 整篇按页渲染 PNG（可带 `width`/`cacheBytes`） | 0 |
| `pages_clear` | 清空页缓存 | 0 |
| `page` | 单页渲染 PNG（可带 `width`；可带 `reqW` 等） | 1 |
| `page_cache_limit` | 设置 PNG 缓存上限字节数 | 1 |
| `check` / `complete` | 语法检查 / 补齐（ide overlay 支持） | 2 |

- 就绪后写入 `ready`（pid）；`stats` 记录处理计数
- 空闲超过 `--idle-sec` 或出现 `--stop-file` 时退出
- 完整字段与行为以 [`src/main.rs`](src/main.rs) 为准

## 编译方法

### 依赖

- Rust 工具链（rustup，stable）
- Android 交叉编译：**Android NDK r27**（默认 API 24）与对应 Rust target
- Windows 桌面版（可选）：MinGW64（GNU 目标）或 MSVC 工具链

`Cargo.toml` 主要依赖（精确版本以 `Cargo.lock` 为准）：

- `typst` / `typst-pdf` / `typst-layout` / `typst-assets`（features = `fonts`）/ `typst-ide` / `typst-render` = `0.15.1`
- `serde_json` 1、`tiny-skia` 0.12、`base64` 0.22、`image` 0.25（`default-features = false`, `png`）

生产 profile：`opt-level = "z"`、`lto = true`、`codegen-units = 1`、`panic = "abort"`、`strip = true`。
快速迭代可加 `--fast`（脚本内设置 `CARGO_PROFILE_RELEASE_LTO=false`、`CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16`）。

### Android 交叉编译（在电脑上）

```bash
rustup target add aarch64-linux-android i686-linux-android
export ANDROID_NDK_HOME=/path/to/android-ndk-r27   # 必须指向 NDK r27 目录

bash helper/build-android.sh aarch64-linux-android   # 真机 arm64
bash helper/build-android.sh i686-linux-android      # x86 模拟器 / 32 位 x86
# 可选：x86_64-linux-android

# 快速迭代（关闭 LTO）
bash helper/build-android.sh aarch64-linux-android --fast
```

- 产物：`helper/target/<target>/release/typst-sync-helper`
- 脚本会设置 `CC_*`/`CFLAGS_*`/`AR_*`/`CARGO_TARGET_*_LINKER` 指向 NDK 的 `clang.exe` / `llvm-ar.exe`，并加 `-C link-arg=--target=<target><API>`
- 如使用自定义 rustup/cargo 目录，用 `RUSTUP_HOME`、`CARGO_HOME` 环境变量覆盖
- 脚本默认值 `ANDROID_API=24`，可用环境变量 `ANDROID_API` 修改

打包发布 zip（与 dist 一致，zip 内直接是 `typst-sync-helper`）：

```bash
cd helper/target/aarch64-linux-android/release
zip -j typnote-helper-0.1.1-aarch64.zip typst-sync-helper
```

Windows 下可用 PowerShell：`Compress-Archive -Path typst-sync-helper -DestinationPath typnote-helper-0.1.1-aarch64.zip`，
或在 Git Bash 中用 `zip`。

### Windows 桌面版

```bash
rustup target add x86_64-pc-windows-gnu      # 若使用 GNU 工具链
bash helper/build-windows.sh                 # 产物 helper/target/release/typst-sync-helper.exe
```

- GNU 工具链需保证 `dlltool`/`gcc`（MinGW64 x86_64）在 `PATH`；MSVC 工具链默认可用
- 快速迭代：`bash helper/build-windows.sh --fast`
- rustup/cargo 自定义目录通过 `RUSTUP_HOME`、`CARGO_HOME` 覆盖

### 验证构建产物

```bash
# 真机（adb）
adb push helper/target/aarch64-linux-android/release/typst-sync-helper /sdcard/Download/
# 然后在 Termux 中按 安装到Termux.md 复制到 $HOME 并运行 version
```

## 注意

- `/sdcard` 等共享存储默认禁止执行二进制，必须复制到 `$HOME`（Termux 私有目录）并 `chmod 755`
- 确认 ABI 与 `uname -m` 一致（不一致会 `exec format error`）
- 请勿把构建过程产生的私钥/凭据提交到仓库
