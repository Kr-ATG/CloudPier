# CloudPier 云渡

CloudPier 是一个为 Windows 11 打造的原生桌面工具：把**本机 HTTP 服务**与 **Cloudflare Tunnel** 放在同一个窗口里管理。

> GitHub 仓库（private）：<https://github.com/Kr-ATG/CloudPier>
>
> 部署与验收报告：[docs/Cloudflare-Tunnel-配置与验收报告.md](docs/Cloudflare-Tunnel-配置与验收报告.md)

- 纯 Rust + `egui` / `eframe`，使用原生 OpenGL / Win32 窗口。
- 单文件 exe，无 WebView2、无 Chromium、无 Flutter 运行时。
- 深色 / 浅色 / 跟随系统三种主题，界面参考 CloudLens 的单色极简风格。
- Tunnel Token 使用 Windows DPAPI（`CryptProtectData`）加密后落盘，不写日志。

![CloudPier 概览](docs/screenshot-overview.png)

## 功能

### 概览

- 公网地址编辑与复制，隧道连接状态徽标。
- 本地服务状态：运行状态、端口、请求数、最近请求、运行时长。
- Cloudflare Tunnel 状态：服务状态、启动类型、http2 是否生效、cloudflared 版本。
- `启动全部` / `停止全部` 一键操作，最近 5 条日志摘要。

### 本地服务

- 自定义监听端口（默认 `8787`，范围 1–65535），启动时校验端口格式和占用情况。
- 仅绑定 `127.0.0.1` 回环地址，不对局域网或公网直接开放。
- 内置深色 CloudPier 品牌页面：显示当前时间、客户端 IP、请求计数，并自动每秒更新时间。
- `GET /api/status` 返回 JSON 状态。
- 服务启动完成后，可通过 `http://127.0.0.1:<port>` 访问。

### 隧道

- 域名配置（默认 `kratg.lol`）。
- Tunnel Token 密码输入与显示/隐藏切换。
- 固定 `http2` 协议，避免国内 UDP/QUIC 易被限速的问题。
- 可选本地代理：安装/更新服务时写入 `HKLM\SYSTEM\CurrentControlSet\Services\Cloudflared` 的 `Environment` 多字符串：
  - `HTTP_PROXY=...`
  - `HTTPS_PROXY=...`
- 安装/更新服务流程：
  1. `cloudflared service install <token>`
  2. 读取服务 `ImagePath`
  3. 若缺少 `--protocol http2`，在 `tunnel` 与 `run` 之间注入
  4. 若开启代理，写入 `Environment`
  5. `sc.exe start Cloudflared`
- 支持启动、停止、重启、卸载服务，每个操作均显示结果并写入应用日志。
- 状态读取使用 `sc.exe query` / `sc.exe qc` / `reg.exe`，不依赖 Cloudflare 账号 API。

### 子域名映射（Cloudflare API）

![Cloudflare 子域名映射](docs/screenshot-mapping.png)

- 在「隧道」页填写 Cloudflare API Token，用于自动创建 DNS CNAME 与 Tunnel ingress 路由。
- API Token 使用 Windows DPAPI 加密保存到 `%APPDATA%\CloudPier\config.json` 的 `api_token_protected` 字段；Token 仅放入 `Authorization` 请求头，不进入 URL、日志或错误文本。
- 自动读取当前 Tunnel configuration 的 `ingress`，展示 hostname、service 与根域名标记。
- 一键创建映射：填写子域名前缀（留空表示根域名）、本地端口和固定 HTTP 服务，程序会：
  1. 用 `GET /zones?name={domain}` 获取 Zone ID；
  2. 用 `GET /accounts/{account_id}/cfd_tunnel?name=kratg-lol` 获取 Tunnel ID；
  3. 读取 Tunnel configuration，保留最后的 `http_status:404` catch-all，插入或替换 ingress 规则；
  4. 提交完整 configuration；
  5. 创建或更新 `{tunnel_id}.cfargotunnel.com` 的代理 CNAME。
- 删除映射会移除 ingress 规则并删除对应 CNAME；根域名 `kratg.lol` 作为默认映射禁止删除。
- 所有 API 操作在后台线程执行，不阻塞 UI；成功时显示可复制的 `https://{hostname}`。

### 日志

- 应用日志和 Windows Application 日志中的 Cloudflared 事件统一查看。
- Cloudflared 事件通过 `wevtutil qe Application /q:"*[System[Provider[@Name='Cloudflared']]]" /c:80 /rd:true /f:text` 读取。
- 自动刷新（2 秒）可开关，支持刷新、复制全部、清空应用内日志。
- 日志读取错误以可读文本展示，不会导致程序崩溃。

### 系统托盘

![CloudPier 托盘菜单](docs/screenshot-tray.png)

- 应用启动后在 Windows 通知区显示托盘图标，窗口隐藏后仍可操作。
- **左键单击**托盘图标：显示 / 隐藏并聚焦主窗口。
- **右键菜单**：
  - `显示 CloudPier`：恢复并聚焦主窗口；
  - `启动本地服务` / `停止本地服务`：根据当前状态动态显示，点击直接启停本地 HTTP 服务；
  - `打开公网地址`：用默认浏览器打开 `https://{config.domain}`；
  - `退出 CloudPier`：真正退出应用，并移除托盘图标。
- 主窗口右上角关闭按钮与 Alt+F4 默认**隐藏到托盘**，不停止本地服务；可在设置页关闭「关闭窗口时最小化到托盘」。
- `CloudPier.exe --autostart` 启动时窗口默认隐藏，只显示托盘图标，适合开机自启无感运行。
- 托盘图标来自内置的 `assets/app.png` 派生图标，单 exe 不依赖外部图片文件。
- 托盘事件通过独立事件通道转发并主动唤醒 egui 事件循环；主窗口隐藏、最小化时托盘菜单仍能工作。

### 设置

- 主题切换：深色、浅色、跟随系统。
- 应用开机自启：写入 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`，值为 `"CloudPier.exe" --autostart`。
- 关闭窗口时最小化到托盘（默认开启）。
- 启动应用时自动打开本地服务（默认开启）。
- 打开数据目录 `%APPDATA%\CloudPier`。
- cloudflared 检测路径与版本。
- 版本与关于信息。

## 构建

### 环境

- Windows 10/11 x64
- Rust stable，目标 `x86_64-pc-windows-msvc`
- Visual Studio Build Tools 2022（MSVC 与 Windows SDK）
- 已在 Rust 1.100.1 上验证

### 构建与测试

```powershell
cd C:\AI\CloudPier

# 运行单元测试
cargo test --release

# 构建发布版并复制到 dist
powershell -ExecutionPolicy Bypass -File .\scripts\build.ps1

# 仅重新打包（不重新编译 Rust）
powershell -ExecutionPolicy Bypass -File .\scripts\build.ps1 -SkipRust
```

构建产物：

```text
C:\AI\CloudPier\dist\CloudPier.exe
```

`build.ps1` 会打印 SHA256 与文件体积。发布 profile 使用：

```toml
[profile.release]
opt-level = "s"
lto = true
codegen-units = 1
strip = true
panic = "abort"
```

## 使用

1. 双击 `dist\CloudPier.exe`，或运行 `CloudPier.exe`。
2. 首次启动默认在端口 `8787` 上开启本地服务。若端口被占用，程序会提示并保留配置，修改端口后即可启动。
3. 在「隧道」页填入 Tunnel Token，确认域名与本地代理设置。
4. 点击「安装/更新服务」。安装和操作 Windows 服务需要管理员权限；可点击右上角「以管理员运行」重启程序。
5. 服务运行后，概览页会显示隧道已连接，打开 `https://kratg.lol` 即可访问本机服务。
6. 主窗口关闭后默认留在系统托盘；左键托盘图标恢复窗口，右键菜单可启停本地服务和退出。
7. 如需开机自启，在「设置」开启「应用开机自启」；实际启动参数为 `--autostart`，窗口会默认隐藏在托盘。

### Cloudflare 配置步骤

1. 登录 Cloudflare Zero Trust。
2. 进入 **Networks → Tunnels**，创建或选择已有 Tunnel。
3. 复制 Tunnel Token，填入 CloudPier 的「Tunnel Token」字段。
4. 在 Tunnel 的 **Public Hostname** 中添加：
   - 域名：`kratg.lol`（或你的自有域名）
   - Service：`http://127.0.0.1:8787`（与 CloudPier 本地服务端口一致）
5. 保存后，回到 CloudPier，点击「安装/更新服务」并启动服务。
6. 等待 Cloudflare DNS 生效，在浏览器打开 `https://kratg.lol`。
7. 如需创建子域名，在「隧道 → 子域名映射」填写 API Token，再输入子域名前缀和本地端口，点击「一键创建映射」。

### Cloudflare API Token 权限

「子域名映射」需要以下权限的 API Token：

- Account → Cloudflare Tunnel: Edit
- Zone `kratg.lol` → DNS: Edit
- Zone `kratg.lol` → DNS Settings: Edit
- Zone `kratg.lol` → Zone: Read
- Zone `kratg.lol` → Zone Settings: Edit
- Zone `kratg.lol` → SSL and Certificates: Edit

Token 由用户自己填写，CloudPier 不会请求或保存 Cloudflare 账户密码。

CloudPier 只通过上述 API 读写 Tunnel configuration 与 DNS 记录；不会操作 Cloudflare 账号、其他 Tunnel 或 DNS 记录。

## 配置与安全

- 配置文件：`%APPDATA%\CloudPier\config.json`
- Tunnel Token 保存为 `token_protected`，Cloudflare API Token 保存为 `api_token_protected`，两者均使用 Windows DPAPI 加密后保存，配置文件不含 Token 明文。
- 关闭窗口行为保存为 `minimize_to_tray`，默认 `true`。
- 日志与错误消息不会输出 Token；界面中只显示前 6 位 + `…`。
- 本地 HTTP 服务仅绑定 `127.0.0.1`。
- Cloudflare API Token 只放在 `Authorization: Bearer ...` 请求头中，不会出现在 URL query、日志或错误文本中。
- config 不包含任何 Cloudflare 账户密码或 API Key。

## 数据目录与回滚

### 回滚服务

```powershell
# 停止并卸载 Cloudflared 服务（管理员 PowerShell）
sc.exe stop Cloudflared
cloudflared service uninstall
```

如果 `cloudflared` 不在 PATH 中，可先使用 CloudPier「隧道 → 卸载服务」完成同样操作。

### 回滚开机自启

```powershell
reg delete "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" /v CloudPier /f
```

### 清理本机数据

```powershell
# 先退出 CloudPier
Remove-Item "$env:APPDATA\CloudPier" -Recurse -Force
```

### 回滚 Cloudflare 侧

在 Cloudflare Zero Trust → Networks → Tunnels 中删除对应 Tunnel，并在 DNS 中移除 `kratg.lol` 相关记录。该操作不影响本机 exe，但会让公网域名停止解析。

## 目录结构

```text
cloudpier/
├─ src/
│  ├─ main.rs          # 入口与原生窗口参数
│  ├─ app.rs           # 应用状态、后台任务与页面调度
│  ├─ cloudflare.rs    # Cloudflare API v4、ingress/DNS 映射与单元测试
│  ├─ config.rs        # 配置模型、DPAPI 存储、单元测试
│  ├─ server.rs        # 手写 HTTP/1.1 服务与内嵌页面
│  ├─ tunnel.rs        # cloudflared / sc.exe / 注册表管理
│  ├─ logs.rs          # 应用日志与 wevtutil 事件日志
│  ├─ platform.rs      # Windows 命令、DPAPI、ShellExecuteW、自启
│  ├─ theme.rs         # 主题色板与字体加载
│  ├─ tray.rs          # Windows 通知区图标、动态菜单与事件转发
│  └─ ui/              # 概览、本地服务、隧道、日志、设置与通用组件
├─ scripts/build.ps1
├─ assets/app.ico
├─ assets/app.png
├─ assets/tray_icon.rgba
├─ app.manifest
├─ Cargo.toml
└─ README.md
```

## 已知限制

- Tunnel 连接状态来自 Windows 服务状态，不额外请求 Cloudflare API；服务已启动不代表 Tunnel 一定通向外网。
- 域名输入用于显示和复制。Cloudflare Public Hostname 需要在 Cloudflare 后台配置。
- 通过 Tunnel 访问时，页面显示的客户端 IP 优先使用 Cloudflare 传入的 `CF-Connecting-IP`，否则为回环地址。
- 服务重装卸载需要管理员权限。
- Windows 11 可能把新托盘图标放入「隐藏的图标」面板；可在任务栏设置中将 CloudPier 设为「在任务栏上显示」。

## License

MIT License · Copyright © 2026 Kr-ATG
