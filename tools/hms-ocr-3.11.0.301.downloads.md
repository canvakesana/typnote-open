# 闭源组件下载链接（仅供 build-apk.sh 的 baseOcr 路线使用）

- 组件：华为 HMS ML Kit 文本识别（端侧 OCR）3.11.0.301
- 性质：闭源专有 SDK；本仓库不保存其源码/二进制，仅保留下载来源、依赖坐标与用途说明
- 许可：《华为机器学习服务使用协议》https://developer.huawei.com/consumer/cn/doc/jiqixuexi
- 官方仓库：https://developer.huawei.com/repo/
- 依赖清单：tools/hms-ocr-3.11.0.301.deplist（38 项）
- 自动拉取：bash tools/fetch-hms-ocr-sdk.sh（下载并解包到 ocr-sdk/3.11.0.301/，已 gitignore）

| 坐标 | 类型 | 下载链接 |
|---|---|---|
| `com.google.code.gson:gson:2.9.1` | jar | https://repo1.maven.org/maven2/com/google/code/gson/gson/2.9.1/gson-2.9.1.jar |
| `com.huawei.agconnect:agconnect-core:1.7.3.302` | aar | https://developer.huawei.com/repo/com/huawei/agconnect/agconnect-core/1.7.3.302/agconnect-core-1.7.3.302.aar |
| `com.huawei.android.hms:security-base:1.1.5.308` | aar | https://developer.huawei.com/repo/com/huawei/android/hms/security-base/1.1.5.308/security-base-1.1.5.308.aar |
| `com.huawei.android.hms:security-encrypt:1.2.0.303` | aar | https://developer.huawei.com/repo/com/huawei/android/hms/security-encrypt/1.2.0.303/security-encrypt-1.2.0.303.aar |
| `com.huawei.android.hms:security-intent:1.1.5.308` | aar | https://developer.huawei.com/repo/com/huawei/android/hms/security-intent/1.1.5.308/security-intent-1.1.5.308.aar |
| `com.huawei.android.hms:security-ssl:1.2.0.300` | aar | https://developer.huawei.com/repo/com/huawei/android/hms/security-ssl/1.2.0.300/security-ssl-1.2.0.300.aar |
| `com.huawei.hmf:tasks:1.5.2.206` | jar | https://developer.huawei.com/repo/com/huawei/hmf/tasks/1.5.2.206/tasks-1.5.2.206.jar |
| `com.huawei.hms:availableupdate:6.9.0.300` | aar | https://developer.huawei.com/repo/com/huawei/hms/availableupdate/6.9.0.300/availableupdate-6.9.0.300.aar |
| `com.huawei.hms:base:6.9.0.300` | aar | https://developer.huawei.com/repo/com/huawei/hms/base/6.9.0.300/base-6.9.0.300.aar |
| `com.huawei.hms:baselegacyapi:6.9.0.300` | aar | https://developer.huawei.com/repo/com/huawei/hms/baselegacyapi/6.9.0.300/baselegacyapi-6.9.0.300.aar |
| `com.huawei.hms:device:6.9.0.300` | aar | https://developer.huawei.com/repo/com/huawei/hms/device/6.9.0.300/device-6.9.0.300.aar |
| `com.huawei.hms:dynamic-api:1.0.24.300` | aar | https://developer.huawei.com/repo/com/huawei/hms/dynamic-api/1.0.24.300/dynamic-api-1.0.24.300.aar |
| `com.huawei.hms:hatool:6.9.0.300` | aar | https://developer.huawei.com/repo/com/huawei/hms/hatool/6.9.0.300/hatool-6.9.0.300.aar |
| `com.huawei.hms:log:6.9.0.300` | aar | https://developer.huawei.com/repo/com/huawei/hms/log/6.9.0.300/log-6.9.0.300.aar |
| `com.huawei.hms:ml-computer-agc-inner:3.11.0.301` | aar | https://developer.huawei.com/repo/com/huawei/hms/ml-computer-agc-inner/3.11.0.301/ml-computer-agc-inner-3.11.0.301.aar |
| `com.huawei.hms:ml-computer-aidlbase-inner:3.11.0.301` | aar | https://developer.huawei.com/repo/com/huawei/hms/ml-computer-aidlbase-inner/3.11.0.301/ml-computer-aidlbase-inner-3.11.0.301.aar |
| `com.huawei.hms:ml-computer-commonutils-inner:3.11.0.301` | aar | https://developer.huawei.com/repo/com/huawei/hms/ml-computer-commonutils-inner/3.11.0.301/ml-computer-commonutils-inner-3.11.0.301.aar |
| `com.huawei.hms:ml-computer-dynamic:3.11.0.301` | aar | https://developer.huawei.com/repo/com/huawei/hms/ml-computer-dynamic/3.11.0.301/ml-computer-dynamic-3.11.0.301.aar |
| `com.huawei.hms:ml-computer-grs-inner:3.11.0.301` | aar | https://developer.huawei.com/repo/com/huawei/hms/ml-computer-grs-inner/3.11.0.301/ml-computer-grs-inner-3.11.0.301.aar |
| `com.huawei.hms:ml-computer-ha-inner:3.11.0.301` | aar | https://developer.huawei.com/repo/com/huawei/hms/ml-computer-ha-inner/3.11.0.301/ml-computer-ha-inner-3.11.0.301.aar |
| `com.huawei.hms:ml-computer-net:3.11.0.301` | aar | https://developer.huawei.com/repo/com/huawei/hms/ml-computer-net/3.11.0.301/ml-computer-net-3.11.0.301.aar |
| `com.huawei.hms:ml-computer-sdkbase-inner:3.11.0.301` | aar | https://developer.huawei.com/repo/com/huawei/hms/ml-computer-sdkbase-inner/3.11.0.301/ml-computer-sdkbase-inner-3.11.0.301.aar |
| `com.huawei.hms:ml-computer-vision-base:3.11.0.301` | aar | https://developer.huawei.com/repo/com/huawei/hms/ml-computer-vision-base/3.11.0.301/ml-computer-vision-base-3.11.0.301.aar |
| `com.huawei.hms:ml-computer-vision-cloud:3.11.0.301` | aar | https://developer.huawei.com/repo/com/huawei/hms/ml-computer-vision-cloud/3.11.0.301/ml-computer-vision-cloud-3.11.0.301.aar |
| `com.huawei.hms:ml-computer-vision-inner:3.11.0.301` | aar | https://developer.huawei.com/repo/com/huawei/hms/ml-computer-vision-inner/3.11.0.301/ml-computer-vision-inner-3.11.0.301.aar |
| `com.huawei.hms:ml-computer-vision-ocr:3.11.0.301` | aar | https://developer.huawei.com/repo/com/huawei/hms/ml-computer-vision-ocr/3.11.0.301/ml-computer-vision-ocr-3.11.0.301.aar |
| `com.huawei.hms:ml-computer-vision-ocr-base:3.11.0.301` | aar | https://developer.huawei.com/repo/com/huawei/hms/ml-computer-vision-ocr-base/3.11.0.301/ml-computer-vision-ocr-base-3.11.0.301.aar |
| `com.huawei.hms:ml-computer-vision-ocr-cn-model:3.11.0.301` | aar | https://developer.huawei.com/repo/com/huawei/hms/ml-computer-vision-ocr-cn-model/3.11.0.301/ml-computer-vision-ocr-cn-model-3.11.0.301.aar |
| `com.huawei.hms:ml-computer-vision-ocr-jk-model:3.11.0.301` | aar | https://developer.huawei.com/repo/com/huawei/hms/ml-computer-vision-ocr-jk-model/3.11.0.301/ml-computer-vision-ocr-jk-model-3.11.0.301.aar |
| `com.huawei.hms:ml-computer-vision-ocr-latin-model:3.11.0.301` | aar | https://developer.huawei.com/repo/com/huawei/hms/ml-computer-vision-ocr-latin-model/3.11.0.301/ml-computer-vision-ocr-latin-model-3.11.0.301.aar |
| `com.huawei.hms:network-api:6.0.7.300` | aar | https://developer.huawei.com/repo/com/huawei/hms/network-api/6.0.7.300/network-api-6.0.7.300.aar |
| `com.huawei.hms:network-base:6.0.7.300` | aar | https://developer.huawei.com/repo/com/huawei/hms/network-base/6.0.7.300/network-base-6.0.7.300.aar |
| `com.huawei.hms:network-common:6.0.7.300` | aar | https://developer.huawei.com/repo/com/huawei/hms/network-common/6.0.7.300/network-common-6.0.7.300.aar |
| `com.huawei.hms:network-embedded:6.0.7.300` | aar | https://developer.huawei.com/repo/com/huawei/hms/network-embedded/6.0.7.300/network-embedded-6.0.7.300.aar |
| `com.huawei.hms:network-framework-compat:6.0.7.300` | aar | https://developer.huawei.com/repo/com/huawei/hms/network-framework-compat/6.0.7.300/network-framework-compat-6.0.7.300.aar |
| `com.huawei.hms:network-grs:6.0.7.300` | aar | https://developer.huawei.com/repo/com/huawei/hms/network-grs/6.0.7.300/network-grs-6.0.7.300.aar |
| `com.huawei.hms:stats:6.9.0.300` | aar | https://developer.huawei.com/repo/com/huawei/hms/stats/6.9.0.300/stats-6.9.0.300.aar |
| `com.huawei.hms:ui:6.9.0.300` | aar | https://developer.huawei.com/repo/com/huawei/hms/ui/6.9.0.300/ui-6.9.0.300.aar |
