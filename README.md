# Skyward Recovery for iQOO 10 / 10Pro（PD2217 / V2217A）

vivo iQOO 10 的第三方 Recovery，基于 [Kirk Lin](https://github.com/kirklin) 的 [Skyward](https://github.com/kirklin/skyward)，
并参考 [Qingizi7/Skyward-PD2301](https://github.com/Qingizi7/Skyward-PD2301) 的 iQOO Neo8 适配移植。

Skyward 不是一个自制的 TWRP 内核，而是一个用 Rust 重写的独立 recovery：自己画界面、自己做输入与解密，
设备信息、密钥服务等全部从手机已安装系统的分区里读取，而不是硬编码在配置里。

> 本仓库只包含**源码与构建脚本**，不包含任何原厂分区镜像。刷入第三方 recovery 前请做好备份。
>
> 本适配已在真机上验证全部列出的功能。首次刷入前请确认 Bootloader 已解锁，并保留可救砖的原厂 `recovery.img`。

---

## 设备

| 项目 | 值 |
| --- | --- |
| 机型 | iQOO 10（V2217A） |
| 代号 | PD2217 |
| 平台 | SM8475，第一代骁龙 8+（Snapdragon 8+ Gen 1） |
| 屏幕 | 1080 × 2400，density 480，6.78 英寸 |
| 系统 | OriginOS 6 / Android 16 |
| 固件 | 16.5.17.1.W10 |
| 安全补丁 | 2026-09-01（vendor 2026-06-05） |
| 分区 | **单 recovery / 单 boot（非 A/B）** + 动态分区 |

固件包（原厂全量包）：

```
https://sysupdxdl.vivo.com.cn/upgrade/oem/files/202609181938278927e7f9835976f6c89de34891724461.zip
```

## 下载

最新版本见 [GitHub Releases](https://github.com/Qingizi7/Skyward-PD2217/releases/latest)：`v1.0.0-pd2217`，固件基线 16.5.17.1.W10。

## 功能状态

| 功能 | 状态 | 备注 |
| --- | --- | --- |
| 显示/触摸/亮度 | ✅ 已验证 | 1080 × 2400，`vivo_ts`，亮度范围取自设备树 |
| data 解密（FBE） | ✅ 已验证 | 输锁屏密码解密，依赖 KeyMint + Gatekeeper |
| 安装 ZIP / 镜像 | ✅ 已验证 | 支持原厂全量包（`update-binary` 脚本包）与 boot/recovery 等镜像 |
| 备份 / 恢复 | ✅ 已验证 | 支持 EFS 分区与 metadata |
| WLAN | ✅ 已验证 | QCA6490，扫描 / 连接 / DHCP / 联网探测 |
| OTG U 盘 | ✅ 已验证 | 自动挂载，支持常见文件系统 |
| 震动反馈 | ✅ 已验证 | 走 vivo 私有驱动 `/sys/class/qcom-haptics` |
| ADB / MTP | ✅ 已验证 | 解密后 MTP 可访问内部存储 |
| fastbootd | ✅ 已验证 | 使用原厂 fastbootd；A-only 分区无槽位切换 |
| 截图 | ✅ 已验证 | 音量+电源，解密后写入 `DCIM/Screenshots` |

## 与上游 / PD2301 版本的差异

本仓库在 PD2301 移植版的基础上适配 PD2217，主要改动：

### 一、PD2217 适配

| 改动 | 文件 | 原因 |
| --- | --- | --- |
| 新增设备配置 | `devices/pd2217.toml` | 1080×2400 / 480dpi、`vivo_ts`、QCA6490、`dwc3_vusb` 主从模式、`qcom-haptics` 震动、备份分区 |
| **非 A/B 支持** | `skyward-vab`、`skyward`、`skyward-install`、`skyward-ui` | PD2217 只有一个 `boot` / `recovery`，动态分区名不带 `_a`/`_b`；按配置 `ab = false` 使用无后缀分区名，安装镜像时不再显示槽位选择 |
| 安装脚本与保留 recovery | `skyward-install/src/run.rs`、`keep.rs` | 安装原厂全量包时把 Skyward 写回唯一的 `recovery` 分区 |
| 镜像刷写槽位选择 | `skyward-install/src/image.rs`、`skyward/src/ui.rs` | 非 A/B 时只检查、只写当前唯一的 boot/recovery |
| **boot image v2 支持** | `skyward-pack/src/v0.rs`、`main.rs` | PD2217 原厂 `recovery.img` 是 header v2（kernel + ramdisk + recovery DTBO + DTB），原 packer 只支持 v3/v4 |
| **保留原厂 AVB 构建属性** | `skyward-pack/src/avb.rs`、`main.rs` | 原厂 vbmeta 的 property descriptor 记录 OS / security patch level；重打包丢失后 KeyMint TA 会把已安装系统的密钥当作旧构建密钥并拒绝续期 |
| **KeyMint 调用兼容 QTI TA** | `skyward-crypto/src/keymint.rs` | 按 vold / keystore2 的参数形状发起解密与密钥续期（MAC 长度、APPLICATION_ID、nonce），兼容 Keymaster 4.1 TA 的版本绑定校验 |
| 恢复环境补齐库 | `libs-pd2217/` | 补 VNDK APEX 里的三个 `*_ndk_platform.so`，以及 `ssgtzd` 需要的 `libcurl.so` |

沿用 PD2301 版本的通用修复：binder 头标记探测、vivo 全量包 `payload.bin` 子目录、
触摸面板重试、亮度范围补 `qcom,mdss-dsi-bl-max-level`、fastbootd 端口接管、
`recovery.service=1`、adbd 默认类启动、账号表补全、OTG 主机模式、震动 sysfs 后端等。

## 目录结构

```
.
├── build.sh                 # 完整构建脚本
├── devices/pd2217.toml      # PD2217 设备配置
├── libs-pd2217/             # PD2217 恢复环境缺少的共享库
├── upstream/                # Skyward 源码（Rust workspace）
└── LICENSE                  # GPL-3.0
```

## 构建

依赖：

- Rust（版本由 `upstream/rust-toolchain.toml` 指定，当前 1.100.0）与 `aarch64-linux-android` target
- [`cargo-ndk`](https://github.com/bbqsrc/cargo-ndk)
- Android NDK（本项目使用 r29）

```bash
export ANDROID_NDK_HOME=/path/to/android-ndk-r29
cargo install cargo-ndk --locked
./build.sh
```

产物：`out/skyward-pd2217.img`（填满 recovery 分区，带 AVB footer）。

> 构建需要原厂 `recovery.img` 作为底包。从上面的全量包中提取
> `firmware-update/recovery.img`，放到 `stock/recovery.img`。
> 该文件被 `.gitignore` 忽略，仓库不提供。
>
> `libs-pd2217/libcurl.so` 暂用 PD2301 同代（Android 16 / OriginOS 6）固件的
> system 库；若解密时 `ssgtzd` 报库版本问题，可从 PD2217 全量包的 system 镜像中
> 提取同版本 `libcurl.so` 替换。

## 刷入

PD2217 没有 A/B 槽位，直接刷唯一的 recovery 分区：

```bash
fastboot flash recovery out/skyward-pd2217.img
fastboot reboot recovery
```

要求：Bootloader 已解锁。首次进入后按提示输入锁屏密码解密 data。

如需回退，刷回原厂全量包中的 `firmware-update/recovery.img` 即可。

### 关于 fastbootd

Skyward 的 fastbootd 使用 AOSP 标准 `VID_18D1 & PID_4EE0`，接口类为
`Class_FF & SubClass_42 & Prot_03`。Windows 自带的 `winusb.inf` 只匹配 `Prot_01`（adb），
所以电脑上可能显示为未知设备、`fastboot devices` 看不到。装一个支持该接口的驱动即可
（Google USB Driver、vivo 售后驱动、Zadig 绑定 WinUSB 均可）。

## 已知限制

- 解密需要用户手动输入锁屏密码，不支持默认密码。
- 本机为**非 A/B** 分区，没有槽位切换；安装镜像时只写入唯一的 boot/recovery 分区。
- **双系统不可用**：本机分区表没有 `init_boot`，而 Skyward 的第二系统依赖它作为启动载体。
- **系统更新检查不可用**：本机未适配 vivo 的 OTA 接口，相关入口已移除。需要更新系统时，
  请把官方全量包放到存储或 U 盘，用「安装」直接刷入。
- 所有列出的功能均已在真机验证；系统固件升级后可能需要重新适配。
- 若启动失败，可长按电源键重启回 fastboot 刷回原厂 recovery。

## 开发人员名单

- 致谢：原作者 [Kirk Lin](https://github.com/kirklin) —— Skyward 本体
- PD2301 适配：**酷安 @TNTHe（GitHub [@Qingizi7](https://github.com/Qingizi7)）、@Moecho**
- PD2217 适配：在 PD2301 版本基础上的移植

免费资源，禁止倒卖。如果你是买来的，那么就是被骗了。

## 许可证

[GPL-3.0-or-later](LICENSE)。

本仓库是 Skyward 的派生作品，依 GPLv3 继续以同一许可证分发；
分发二进制时请同时提供对应源码。
