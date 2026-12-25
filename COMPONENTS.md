# 组件管理（COMPONENTS）

三类来源标签：

- **自研**：本项目作者编写，源码随本仓库维护。
- **开源**：第三方开源组件，通过包管理器 / 官方渠道引入，保留其许可证与声明；本仓库不复制其源码。
- **闭源**：第三方闭源专有组件，**仓库只保留下载来源、坐标/版本依赖与用途说明，不存放源码或二进制**；构建时由脚本或包管理器从官方渠道获取。

> 2026-12-25 更新：OCR 已由闭源华为 HMS ML Kit 整体换为开源 **RapidOCR 管线（PaddleOCR PP-OCRv6 small det/rec + PP-OCRv4 cls 模型）+ ONNX Runtime 1.20.0**；当前项目**不再包含闭源组件**。

## 1. 自研（Self-designed）

| 组件 | 位置 | 说明 | 许可 |
|---|---|---|---|
| Android 应用 | `app/src/**`（MainActivity、AiClient、AiMemory、SshSync、TypstSyntaxChecker、FormatRegistry、Literature、TimeScheduler、TimeViews、TimeExecutor / AiGuide / AiLatency、**OcrEngine / OcrTestActivity（OCR 引擎与识别页集成）**、debug/**）、`app/res/`、`app/assets/`、`app/AndroidManifest.xml`、`app/build-apk.sh` | 编辑器 / 预览 / 同步 / AI / 脚本包 / OCR / 构建脚本 | 自研（作者保留权利） |
| typst-sync-helper | `helper/src/main.rs`、`helper/Cargo.toml`、`helper/Cargo.lock`、`helper/build-android.sh`、`helper/build-windows.sh` | Rust 编译、ide 检查补齐、按页渲染、常驻 serve | 自研 |
| Obsidian 插件 | `obsidian-plugin/typstnote-bridge/**` | 脚本包生成、回跳、写回 | 自研 |
| 文档与设计 | 根目录 `*.md` | 设计 / 路线 / 说明 | 自研 |
| 工具脚本 | `tools/fetch-rapidocr-sdk.sh` | 从 Maven Central / PyPI 下载并解包 OCR 开源组件到本地 `ocr-sdk/rapidocr/`（仅下载脚本，不含二进制） | 自研 |

## 2. 开源（Open-source third-party）

| 组件 | 引入方式 / 来源 | 许可 | 备注 |
|---|---|---|---|
| `typst`、`typst-pdf`、`typst-layout`、`typst-assets`（fonts）、`typst-ide`、`typst-render` 0.15.1 | `helper/Cargo.toml` + `Cargo.lock`（crates.io） | typst 系列 Apache-2.0；内嵌字体许可见 typst-assets 上游 | 构建时 cargo 拉取，不随本仓库源码分发 |
| `tiny-skia` 0.12 | crates.io（同上） | BSD-3-Clause | |
| `base64` 0.22 / `image` 0.25 / `serde_json` 1 | crates.io（同上） | MIT / Apache-2.0 | |
| **ONNX Runtime 1.20.0（Android）** | Maven Central：`com.microsoft.onnxruntime:onnxruntime-android:1.20.0`（AAR） | MIT | 构建时取 `classes.jar` 作 Java 封装与编译/打包依赖（所有路线都编入 dex）；`arm64-v8a` 原生库 `libonnxruntime.so` / `libonnxruntime4j_jni.so` 仅随包路线（withElse 完整包 / baseOcr）打进 APK；base 与 withTyp 路线由「联网安装 OCR」下载到 `filesDir/ocr/` 后手动 `System.load` |
| **RapidOCR 3.10.1（管线与默认模型配置）** | PyPI：`rapidocr==3.10.1`（wheel 内 `rapidocr/models/*.onnx`） | Apache-2.0 | 本应用只借用其前/后处理参数与默认模型文件；推理管线由自研 `OcrEngine.java` 以 Java 重写（det 预处理/DB 后处理/透视裁剪/cls/rec CTC 解码） |
| **PP-OCRv6 small 检测 / 识别模型** | `rapidocr` wheel 自带：`PP-OCRv6_det_small.onnx`（9.93MB）、`PP-OCRv6_rec_small.onnx`（21.23MB，内含 character 字典元数据 18708 字） | Apache-2.0（PaddleOCR / PaddlePaddle） | 本地重命名为 `det.onnx` / `rec.onnx`，放 `ocr-sdk/rapidocr/models/` |
| **PP-OCRv4 mobile 方向分类模型** | `rapidocr` wheel 自带：`ch_ppocr_mobile_v2.0_cls_mobile.onnx`（0.59MB） | Apache-2.0（PaddleOCR / PaddlePaddle） | 本地重命名为 `cls.onnx` |
| 开发/运行环境（不随包分发） | Android SDK build-tools（aapt2 / d8 / apksigner / zipalign）、JDK 17、Rust 工具链、Android NDK r27、Termux（GPLv3）、Obsidian | 各自上游许可 | 由开发者本机或用户自行安装 |

### 2.1 OCR 组件获取与打包

1. `bash tools/fetch-rapidocr-sdk.sh` → 下载并解包到本地 `ocr-sdk/rapidocr/`（已在 `.gitignore` 忽略）：
   - `onnxruntime-android-1.20.0-classes.jar`
   - `libs/arm64-v8a/libonnxruntime.so`、`libonnxruntime4j_jni.so`
   - `models/det.onnx`、`rec.onnx`、`cls.onnx`
   - 同时把 `meta.txt` 与上述 5 个二进制打成 `ocr-sdk/typnote-ocr-ppocrv6-pack.zip`（约 33 MB，供 base 路线联网安装/发布到 Release 资产）
2. 构建路线：
   - `base`：仅编入 OCR Java 代码（`OcrEngine` / `OcrTestActivity`），**不内置** OCR 模型与原生库；应用内「设置 → OCR 文字识别 → 联网安装 OCR 引擎」或 OCR 页按链接下载 `typnote-ocr-ppocrv6-pack.zip` 解压到 `filesDir/ocr/` 后离线识别
   - `withTyp`：内置 Typst 编译器 helper 二进制（免 Termux），**不内置 OCR**（同 base 走联网安装）
   - `withElse`（完整包，原 helper 包路线更名）：携带 Typst helper 包 `assets/helper_typst.zip` + 开源 OCR `assets/ocr/{det,rec,cls}.onnx` 与 `lib/arm64-v8a/libonnxruntime*.so`；"完整包"只表示所需资源都已带上，不代表已安装完成——helper 需首次经 Termux 安装/提取，OCR 内置可直接识别
   - `baseOcr`：测试路线，base + 开源 OCR（内置模型与原生库）
3. 仓库约定：不提交 `ocr-sdk/`、`*.aar`、`*.jar`、`*.so`、`*.onnx` 等二进制/模型；源码快照（`assets/source_file_*`）只含组件说明与下载脚本（`COMPONENTS.md`、`tools/fetch-rapidocr-sdk.sh`），`OcrEngine.java`、`OcrTestActivity.java` 为自研集成源码，随快照收录。

## 3. 闭源（Closed-source）

- 当前版本**无闭源 OCR 组件**（原华为 HMS ML Kit OCR 3.11.0.301 及其 `ocr-sdk/3.11.0.301/`、`tools/fetch-hms-ocr-sdk.sh`、`tools/hms-ocr-*.deplist/.downloads.md`、`app/src-ocr/` 已移除）。
- 如后续引入闭源组件，仍按本节旧规则执行：只保留来源说明/依赖清单，不保存源码或二进制。
