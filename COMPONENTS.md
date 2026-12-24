# 组件管理（COMPONENTS）

三类来源标签：

- **自研**：本项目作者编写，源码随本仓库维护。
- **开源**：第三方开源组件，通过包管理器 / 官方渠道引入，保留其许可证与声明；本仓库不复制其源码。
- **闭源**：第三方闭源专有组件，**仓库只保留下载来源、坐标/版本依赖与用途说明，不存放源码或二进制**；构建时由脚本或包管理器从官方渠道获取。

## 1. 自研（Self-designed）

| 组件 | 位置 | 说明 | 许可 |
|---|---|---|---|
| Android 应用 | `app/src/**`（MainActivity、AiClient、AiMemory、SshSync、TypstSyntaxChecker、FormatRegistry、Literature、TimeScheduler、TimeViews、debug/**）、`app/src-ocr/**`（OCR 文字识别页接入）、`app/res/`、`app/assets/`、`app/AndroidManifest.xml`、`app/build-apk.sh` | 编辑器 / 预览 / 同步 / AI / 脚本包 / 构建脚本 | 自研（作者保留权利） |
| typst-sync-helper | `helper/src/main.rs`、`helper/Cargo.toml`、`helper/Cargo.lock`、`helper/build-android.sh`、`helper/build-windows.sh` | Rust 编译、ide 检查补齐、按页渲染、常驻 serve | 自研 |
| Obsidian 插件 | `obsidian-plugin/typstnote-bridge/**` | 脚本包生成、回跳、写回 | 自研 |
| 文档与设计 | 根目录 `*.md` | 设计 / 路线 / 说明 | 自研 |
| 工具脚本 | `tools/fetch-hms-ocr-sdk.sh`、`tools/hms-ocr-3.11.0.301.deplist`、`tools/hms-ocr-3.11.0.301.downloads.md` | 按坐标/下载链接拉取闭源 OCR SDK（仅 URL/依赖清单，不含源码） | 自研 |

## 2. 开源（Open-source third-party）

| 组件 | 引入方式 / 来源 | 许可 | 备注 |
|---|---|---|---|
| `typst`、`typst-pdf`、`typst-layout`、`typst-assets`（fonts）、`typst-ide`、`typst-render` 0.15.1 | `helper/Cargo.toml` + `Cargo.lock`（crates.io） | typst 系列 Apache-2.0；内嵌字体许可见 typst-assets 上游 | 构建时 cargo 拉取，不随本仓库源码分发 |
| `tiny-skia` 0.12 | crates.io（同上） | BSD-3-Clause | |
| `base64` 0.22 / `image` 0.25 / `serde_json` 1 | crates.io（同上） | MIT / Apache-2.0 | |
| 随 HMS OCR AAR 附带的开源组件 | 由华为 AAR 内置并随 APK 打包 | OpenCV 4.5.2（BSD-3-Clause）、gson（Apache-2.0）、libc++abi（MIT）、okhttp / okio / retrofit（Apache-2.0）等 | 声明文件：`assets/kpms-unpack/open_source_software_statment.xml`、`assets/kpms-mlkit/open_source_software_statment_ml_vision.xml` |
| 开发/运行环境（不随包分发） | Android SDK build-tools（aapt2 / d8 / apksigner / zipalign）、JDK 17、Rust 工具链、Android NDK r27、Termux（GPLv3）、Obsidian | 各自上游许可 | 由开发者本机或用户自行安装 |

## 3. 闭源（Closed-source）

### 3.1 华为 HMS ML Kit 文本识别（端侧 OCR）3.11.0.301

- **性质**：闭源专有 SDK（Java API + native 库 `libocr-native-lib.so` / `libmindspore-lite-ocr.so` / `libc++_shared.so` + 模型 `*.ms` / `*_codebook.npy` + 传递依赖）
- **许可**：《华为机器学习服务使用协议》 <https://developer.huawei.com/consumer/cn/doc/jiqixuexi>（《华为开发者服务协议》《华为 APIs 使用协议》的补充协议）
  - 仅可在自己的应用内使用；不得对 SDK 任何部分封装、再分发、转售或再许可（不能把 AAR / so / 模型放进本仓库或单独提供下载）
  - Full SDK 默认收集非个人调用打点（APK/应用名/包名/AppID/机型/系统/调用类型/模型版本/结果/时延等），需在应用隐私政策告知
- **下载来源**：华为官方 Maven 仓库 `https://developer.huawei.com/repo/`（`gson` 从 Maven Central 解析）
- **依赖坐标与下载链接**：完整 38 项见 `tools/hms-ocr-3.11.0.301.deplist`（坐标）与 `tools/hms-ocr-3.11.0.301.downloads.md`（逐项直链），源码快照中仅包含这两个文本文件：
  - `com.huawei.hms:ml-computer-vision-ocr:3.11.0.301`
  - `com.huawei.hms:ml-computer-vision-ocr-base:3.11.0.301`
  - `com.huawei.hms:ml-computer-vision-ocr-cn-model:3.11.0.301`
  - `com.huawei.hms:ml-computer-vision-ocr-latin-model:3.11.0.301`
  - `com.huawei.hms:ml-computer-vision-ocr-jk-model:3.11.0.301`
  - `com.huawei.hms:ml-computer-vision-cloud:3.11.0.301` 及 POM 传递依赖（`agconnect-core`、`base`、`tasks`、`dynamic-api`、`network-*`、`security-*` 等）
- **获取与使用**（仓库内无源码/二进制）：
  1. `bash tools/fetch-hms-ocr-sdk.sh` → 从官方 Maven 下载并解包到本地 `ocr-sdk/3.11.0.301/`（已在 `.gitignore` 忽略）
  2. `bash app/build-apk.sh withTyp` 或 `baseWithHelp` → typ / helper 路线带入 OCR；`baseOcr` 保留用于单测 OCR；`base` 路线不计入 OCR
- **运行时**：测试路线使用占位 `AGConnectOptionsBuilder`（不依赖 `agconnect-services.json`）完成本地初始化；正式发布应使用自有 AGC AppID / 合规配置并履行隐私告知
- **仓库约定**：任何情况下不提交 `ocr-sdk/`、`*.aar`、`*.so`、`*.ms`、`*.npy` 等 OCR 二进制/模型；源码快照（`assets/source_file_*`）仅含组件说明、依赖清单与下载链接（`COMPONENTS.md`、`tools/hms-ocr-3.11.0.301.deplist`、`tools/hms-ocr-3.11.0.301.downloads.md`、`tools/fetch-hms-ocr-sdk.sh`），`app/src-ocr/**` 集成代码与 OCR 源码/二进制均不进入快照

### 3.2 其他

- `TypstNote` 的 APK 发布包内可能包含上述闭源 SDK（随应用分发，适用协议 2.1(4) 的“通过最终用户使用的应用”情形）；不单独发布 SDK 资产。
