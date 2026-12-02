# LaimiCat 🐱

一只住在你 Windows 桌面上的虎斑猫。你打字，它陪你敲；你一停手，它就跑出去玩。

![打字](docs/typing.png)

## 它会做什么

- **陪你打字**：全局监听键盘，在任何软件里打字，猫都会伸爪子按对应的键，被按的键会下陷发光。按**回车**时，它会把爪子抡高狠狠砸下去，带震动和火花。
- **眼睛跟着你**：眼珠跟着鼠标转；你打字时它低头看键盘；你发呆时它四处乱瞟。
- **不打字就去玩**：停手 8–18 秒后，它要么满屏乱跑，要么躲起来，从屏幕边偷偷探头看你（先露耳朵、先伸爪、歪头斜眼、从屏幕顶上倒挂等）。你一打字，它立刻回到键盘前。
- **抓住它**：探头或乱跑时用鼠标点中它，它会跑回键盘前打呼噜。
- **玩累了就睡**：不打字 2.5 分钟后，它回到键盘上闭眼睡觉，头上冒 Zzz；你一打字，它一激灵醒过来。
- **其他**：眨眼、尾巴摆动（打字越快甩得越起劲）、点它的头会打呼噜。

## 安装

到 [Releases](../../releases) 下载 `LaimiCat_x.y.z_x64-setup.exe`，双击安装即可，不需要管理员权限。安装包没有数字签名，Windows 弹出提示时点"更多信息 → 仍要运行"。

第一次运行会自动设为开机自启，可以在托盘菜单里关掉。

## 托盘菜单

右键（或左键）托盘里的猫咪图标：

- 出来吧 / 躲猫猫 / 去屏幕上跑一圈
- 调皮模式：关掉后猫就一直乖乖待在键盘前
- 大小（迷你 / 小 / 中 / 大）、总在最前、鼠标穿透、开机自动启动
- 自动打字演示、摸摸头、版本号、退出

操作：按住猫身体可以拖动；双击猫身体它会躲起来。

## 自己编译

技术栈：[Tauri v2](https://tauri.app/)（Rust）+ 单文件 HTML/Canvas/WebGL 前端，全局按键用 [rdev](https://github.com/Narsil/rdev)。

```bash
npm ci
npx tauri dev      # 开发运行
npx tauri build    # 打包 Windows 安装包（NSIS）
```

推送到 `main` 时，GitHub Actions（`.github/workflows/windows.yml`）会在 windows-latest 上自动打包。

- `dist/index.html`：全部动画和行为逻辑
- `src-tauri/src/lib.rs`：全局按键、窗口控制、托盘菜单、自动更新
- `tools/assets.py`：从原图 `dist/typing_cat_src.png` 生成去白边、分层（身体 / 尾巴 / 闭眼）的素材

### 本地自动更新

程序会监视 `%USERPROFILE%\LaimiCat-updates` 文件夹。往里面放一个版本号更高的 `LaimiCat_X.Y.Z_x64-setup.exe`，它会自己退出、静默安装并重新启动。日志写在同一个文件夹的 `laimi.log`。

## 致谢

灵感来自 [BongoCat](https://github.com/ayangweb/BongoCat)。

## 许可证

[MIT](LICENSE)


## macOS（Intel / Apple Silicon）

构建：`npm ci`，然后 `npm run tauri -- build --bundles app,dmg`。
安装：将生成的 LaimiCat.app 拖入应用程序。第一次启动后，在「系统设置 → 隐私与安全 → 输入监控」允许 LaimiCat，重新打开应用后测试全局打字；如果系统要求辅助功能权限，也需允许。没有权限时可以用菜单中的自动打字演示检查动画。

Mac 使用透明窗口和菜单栏图标；日志位于系统应用日志目录。Windows 的 EXE 文件夹自动更新仅在 Windows 启用。此本地构建未进行 Apple 公证。

### 通用版构建

要求 macOS 12 或更新版本。先运行 `rustup target add aarch64-apple-darwin x86_64-apple-darwin`，再运行 `npm run tauri -- build --target universal-apple-darwin --bundles app`。GitHub Actions 会构建包含 Intel x86_64 和 Apple Silicon arm64 的通用应用，并验证两种架构及签名。构建成功后在 Actions 的 Artifacts 下载 `LaimiCat-macos-universal`，解压内部 ZIP，将应用拖入应用程序。架构校验不能代替 Intel 真机交互测试。
