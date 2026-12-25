# TypstNote（公开仓库）

TypstNote 是一个 Android 端的 Typst 笔记 / 编辑 / 编译 / 阅读应用（离线、纯原生 View、无需 Gradle）。
本仓库用于公开发布 TypstNote 的辅助组件、对应源码与编译方法；当前版本 **v1.59**。

当前已发布：

- [`helper/`](helper/) — `typst-sync-helper`：外调 Termux 路线的 Typst 编译扩展包（Rust 源码 + 预编译发布包 + 编译方法）
  - 单次编译同时产出 PDF 与「源码行 ↔ PDF 页面坐标」同步映射（map v2）
  - 语法检查 / 语法补齐（typst-ide）
  - 常驻 `serve` 快速模式、按页渲染 PNG、页视觉哈希与页缓存（用于手机端分屏快速阅读）
- [`ocr/`](ocr/) — `typnote-ocr-ppocrv6-pack.zip`：**开源本地 OCR 联网安装包**（RapidOCR 管线：PP-OCRv6 small det/rec + PP-OCRv4 cls + ONNX Runtime 1.20.0 arm64-v8a，约 33MB），供 `base` / `withTyp` 路线在应用内联网安装；`withElse` 完整包与 `baseOcr` 已内置，无需安装。
- [`tools/`](tools/) — `fetch-rapidocr-sdk.sh`：从 Maven Central / PyPI 拉取开源 OCR 组件并生成 `typnote-ocr-ppocrv6-pack.zip` 的脚本。

后续将陆续补充 app 端源码、Obsidian 插件与完整发布包。

## 组件来源与许可

组件按来源分三类管理，详见 [`COMPONENTS.md`](COMPONENTS.md)：

- **自研**：helper、Obsidian 插件、应用代码（OCR 引擎集成 `OcrEngine` / `OcrTestActivity` 等）与构建/拉取工具
- **开源**：helper 的 Rust 依赖（typst 0.15.1 系列、tiny-skia、base64、image、serde_json 等，经 Cargo 引入）；OCR 采用的 RapidOCR 管线（PP-OCRv6 small det/rec + PP-OCRv4 cls 模型，Apache-2.0）与 ONNX Runtime 1.20.0（MIT，Java 封装 + arm64-v8a 原生库）
- **闭源**：当前版本**无闭源组件**（v1.58 使用的华为 HMS ML Kit OCR 已在 v1.59 整体替换为上述开源方案；旧 `tools/hms-ocr-*` 文件已移除）

应用路线与 OCR 关系（v1.59）：

| 路线 | 说明 | OCR |
|---|---|---|
| `base` | 纯 APK，外调 Termux + 扩展包 | 不内置，应用内联网安装（本仓库 `ocr/` 包） |
| `withTyp` | 内置 Typst 编译器 helper 二进制（免 Termux） | 不内置，应用内联网安装 |
| `withElse` | 完整包：base + 携带 helper 包 + 内置 OCR（完整包不代表已安装完成：helper 需首次经 Termux 安装/提取） | 内置，可直接识别 |
| `baseOcr` | 测试路线：base + 内置 OCR | 内置 |

## 目录

```text
README.md                  本说明
.gitignore                 忽略构建产物与私钥/密钥文件
编译同步-设计.md            helper 同步映射（map v2）设计文档
helper/
  README.md                helper 功能、用法、编译方法
  安装到Termux.md           手机上安装到 Termux 的步骤
  Cargo.toml / Cargo.lock   依赖声明与锁定（typst 0.15.1 等）
  build-android.sh         Android 交叉编译脚本（NDK r27）
  build-windows.sh         Windows 桌面版构建脚本
  src/main.rs              全部 Rust 源码
  dist/
    typnote-helper-0.1.1-aarch64.zip   真机 arm64 发布包
    typnote-helper-0.1.1-x86.zip       x86 模拟器/设备发布包
ocr/
  README.md                 OCR 包内容/来源/安装说明
  typnote-ocr-ppocrv6-pack.zip  开源 OCR 联网安装包（~33MB）
COMPONENTS.md              组件来源/许可登记（自研 / 开源 / 闭源）
tools/
  fetch-rapidocr-sdk.sh    从 Maven Central / PyPI 拉取 RapidOCR+ONNX Runtime 并打包 OCR 包（不提交 ocr-sdk/ 本地产物）
```

## 下载发布包

### OCR 联网安装包

| 文件 | 适用 | 大小（字节） | SHA-256 |
|---|---|---|---|
| `ocr/typnote-ocr-ppocrv6-pack.zip` | arm64-v8a（Android 12 实测） | 33,432,325 | `9e823dd0ba44aa879e6b6c08560ec596b896105859dc36122a9240bdf1104206` |

默认链接：`https://raw.githubusercontent.com/canvakesana/typnote-open/main/ocr/typnote-ocr-ppocrv6-pack.zip`
（应用内「OCR 引擎管理 → 设置联网安装链接」可改为任意 http/https 直链或自建镜像）

### helper 发布包

| 文件 | 适用设备 | 大小（字节） | SHA-256 |
|---|---|---|---|
| `helper/dist/typnote-helper-0.1.1-aarch64.zip` | 绝大多数真机（arm64-v8a） | 16,416,434 | `fd91171fe49cbe2b34a89a6b8d66e0e26cb82252d5f5c45f5e70f225b38cdad5` |
| `helper/dist/typnote-helper-0.1.1-x86.zip` | x86 模拟器 / 32 位 x86 设备 | 17,481,698 | `3a4ee504905668831c9374501a018410a1329e80ebc42a08c180739bd4d1a3f9` |

也可直接点击 GitHub 文件页的 **Download raw / 下载** 获取；或自行按 [`helper/README.md`](helper/README.md) 从源码编译。

## 安装到 Termux

见 [`helper/安装到Termux.md`](helper/安装到Termux.md)。要点：

- 下载对应 ABI 的 zip → 解压到 `$HOME/.typstnote/ext/tbuild/0.1.0/` → `chmod 755`
- 执行 `"$HOME/.typstnote/ext/tbuild/0.1.0/typst-sync-helper" version` 验证
- 共享存储（`/sdcard`）禁止直接执行二进制，必须先复制到 Termux 私有目录

## 编译 helper

依赖、环境要求与 Android / Windows 编译、打包方法见 [`helper/README.md`](helper/README.md)：

- 依赖声明：`helper/Cargo.toml`（typst / typst-pdf / typst-layout / typst-assets / typst-ide / typst-render 0.15.1，tiny-skia 0.12，base64 0.22，image 0.25，serde_json 1）
- 依赖锁定：`helper/Cargo.lock`
- Android 交叉编译：Android NDK r27 + Rust，`bash helper/build-android.sh <target>`
- Windows 桌面版：`bash helper/build-windows.sh`
- 源码：`helper/src/main.rs`
- 设计文档：[`编译同步-设计.md`](编译同步-设计.md)

## 说明

- 第三方依赖（Typst 及相关 crate、RapidOCR/PaddleOCR 模型、ONNX Runtime 等）遵循其各自许可证。
- 本仓库为公开源码与产物仓库，**请勿提交私钥、API Key、真实凭据或个人隐私文件**。
