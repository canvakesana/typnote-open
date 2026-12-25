# OCR 联网安装包（开源 RapidOCR + ONNX Runtime）

`typnote-ocr-ppocrv6-pack.zip` 供 TypstNote 的 `base` / `withTyp` 路线在应用内「设置 → OCR 文字识别 → 联网安装 OCR 引擎」（或 OCR 页提示弹窗）联网下载安装，也可在安装对话框改成其它镜像链接。

- 默认链接：<https://raw.githubusercontent.com/canvakesana/typnote-open/main/ocr/typnote-ocr-ppocrv6-pack.zip>
- 大小：33,432,325 字节（SHA-256 `9e823dd0ba44aa879e6b6c08560ec596b896105859dc36122a9240bdf1104206`）
- 解压后内容（安装到应用私有目录 `filesDir/ocr/`，共约 47MB）：
  - `det.onnx` — PP-OCRv6 small 文本检测模型（9,929,594 B）
  - `rec.onnx` — PP-OCRv6 small 文本识别模型（21,234,383 B，内含 18708 字 character 字典元数据）
  - `cls.onnx` — PP-OCRv4 mobile 方向分类模型（585,532 B）
  - `libonnxruntime.so` / `libonnxruntime4j_jni.so` — ONNX Runtime 1.20.0 Android arm64-v8a 原生库
  - `meta.txt` — 引擎/版本/ABI 标识

## 来源与许可

| 文件 | 来源 | 许可 |
|---|---|---|
| ONNX Runtime 1.20.0（classes.jar + arm64-v8a 原生库） | Maven Central `com.microsoft.onnxruntime:onnxruntime-android:1.20.0` | MIT |
| PP-OCRv6 small det/rec 模型、PP-OCRv4 cls 模型 | `rapidocr==3.10.1`（PyPI wheel 自带，PaddleOCR 模型） | Apache-2.0 |

也可运行 `tools/fetch-rapidocr-sdk.sh` 从官方源重新下载组件并打包生成同结构 zip。

## 安装说明

- `withElse` 完整包 / `baseOcr` 测试包：已内置 `assets/ocr/*.onnx` 与 `lib/arm64-v8a/libonnxruntime*.so`，无需安装本包；
- `base` 与 `withTyp`：不内置 OCR 二进制/模型，首次使用需联网安装本包（约 33MB，解压后约 47MB），之后可离线识别（图片不上传）。
