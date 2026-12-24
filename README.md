# TypstNote（公开仓库）

TypstNote 是一个 Android 端的 Typst 笔记 / 编辑 / 编译 / 阅读应用（离线、纯原生 View、无需 Gradle）。
本仓库用于公开发布 TypstNote 的辅助组件、对应源码与编译方法。

当前已发布：

- [`helper/`](helper/) — `typst-sync-helper`：外调 Termux 路线的 Typst 编译扩展包（Rust 源码 + 预编译发布包 + 编译方法）
  - 单次编译同时产出 PDF 与「源码行 ↔ PDF 页面坐标」同步映射（map v2）
  - 语法检查 / 语法补齐（typst-ide）
  - 常驻 `serve` 快速模式、按页渲染 PNG、页视觉哈希与页缓存（用于手机端分屏快速阅读）

后续将陆续补充 app 端源码、Obsidian 插件与完整发布包。

## 组件来源与许可

组件按来源分三类管理，详见 [`COMPONENTS.md`](COMPONENTS.md)：

- **自研**：helper、Obsidian 插件、应用代码与构建/拉取工具（源码随仓库维护）
- **开源**：helper 的 Rust 依赖（typst 0.15.1 系列、tiny-skia、base64、image、serde_json 等，经 Cargo 引入）；随华为 OCR AAR 附带的开源组件声明（OpenCV / gson / libc++abi / okhttp 等）
- **闭源**：华为 HMS ML Kit 端侧 OCR 3.11.0.301 —— **本仓库只保留官方 Maven 下载来源、依赖坐标与逐项下载直链**（`tools/hms-ocr-3.11.0.301.deplist`、`tools/hms-ocr-3.11.0.301.downloads.md`），不存放任何源码或二进制；需要时执行 `bash tools/fetch-hms-ocr-sdk.sh` 从 `https://developer.huawei.com/repo/` 拉取到本地 `ocr-sdk/`（已忽略提交），并遵守《华为机器学习服务使用协议》
  - 应用路线：`withTyp`（typ 路线）与 `baseWithHelp`（helper 路线）内置该端侧 OCR；`base` 路线不计入 OCR（`baseOcr` 保留用于单独测试 OCR）。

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
COMPONENTS.md              组件来源/许可登记（自研 / 开源 / 闭源）
tools/
  hms-ocr-3.11.0.301.deplist       闭源 OCR SDK 依赖坐标清单（仅来源与依赖，无源码）
  hms-ocr-3.11.0.301.downloads.md  闭源 OCR SDK 逐项下载链接（官方 Maven 直链 + 许可）
  fetch-hms-ocr-sdk.sh             按清单从官方 Maven 拉取到本地 ocr-sdk/（不提交）
```

## 下载 helper 发布包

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

- 第三方依赖（Typst 及相关 crate 等）遵循其各自许可证。
- 本仓库为公开源码与产物仓库，**请勿提交私钥、API Key、真实凭据或个人隐私文件**。
