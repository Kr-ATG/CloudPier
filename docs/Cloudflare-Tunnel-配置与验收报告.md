# Cloudflare Tunnel 配置与验收报告

**日期**：2026-12-09  
**主机**：Windows 11（N8-PLUS，管理员权限）  
**域名**：`kratg.lol`（Spaceship 注册，Cloudflare 托管）  
**本机应用**：CloudPier 云渡（纯 Rust 单文件，本地 HTTP 服务 + Tunnel 管理）

---

## 一、最终参数

| 项目 | 值 |
| --- | --- |
| 公网域名 | `https://kratg.lol` |
| 本地服务 | `http://127.0.0.1:8787` |
| Cloudflare Tunnel 名称 | `kratg-lol` |
| Tunnel ID | `9737bf24-2735-458c-a276-9706062233a7` |
| Tunnel 状态 | Healthy（1 个 replica，cloudflared 2026.12.0） |
| 服务名 | `Cloudflared` |
| 启动类型 | Automatic（开机自启） |
| 协议 | `--protocol http2`（已写入服务 ImagePath） |
| 本地代理 | `HTTP_PROXY/HTTPS_PROXY=http://127.0.0.1:7890` |
| Cloudflare 名称服务器 | `natasha.ns.cloudflare.com`、`zod.ns.cloudflare.com` |
| Cloudflare API Token | 名称 `CloudPier Tunnel Manager`；Account → Cloudflare Tunnel: Edit；Zone kratg.lol → DNS Edit、DNS Settings Edit、Zone Read、Zone Settings Edit、SSL and Certificates Edit |
| 子域名映射示例 | `https://app.kratg.lol` → `http://127.0.0.1:8787` |
| Token 保存位置 | `C:\ProgramData\cloudflared\token`（ACL 已收紧为 SYSTEM + Administrators）；API Token 使用 DPAPI 保存于应用配置，并存于本机档案 |

## 二、已完成步骤

1. **域名接入 Cloudflare**
   - 在 Cloudflare Default account 中添加 `kratg.lol`（Free 计划）。
   - Cloudflare 分配名称服务器 `natasha.ns.cloudflare.com` / `zod.ns.cloudflare.com`。
   - 在 Spaceship 域名管理器 → 名称服务器和 DNS → 自定义名称服务器中替换原 `launch1/launch2.spaceship.net`。
   - Cloudflare 区域已激活（Zone Status: Active）。

2. **创建 Tunnel 并配置路由**
   - Tunnel：`kratg-lol`，ID `9737bf24-2735-458c-a276-9706062233a7`。
   - Public Hostname：根域名 `kratg.lol` → `http://127.0.0.1:8787`（Published application）。
   - DNS：根域 `kratg.lol` 的 Tunnel 记录（Proxied）已创建；原 Spaceship 停放 A 记录已删除。

3. **安装 cloudflared 系统服务**
   - 安装版本：`cloudflared 2026.12.0`（winget：`Cloudflare.cloudflared`）。
   - `cloudflared service install <TUNNEL_TOKEN>` 安装为 Windows 服务。
   - 服务 ImagePath 已注入 `--protocol http2`：
     `"C:\Program Files (x86)\cloudflared\cloudflared.exe" tunnel --protocol http2 run --token-file C:\ProgramData\cloudflared\token`
   - 服务 Environment 已写入本地代理变量。
   - 服务状态：Running，StartType：Automatic。

4. **交付 CloudPier 云渡应用**
   - 路径：`C:\AI\CloudPier\dist\CloudPier.exe`（单文件，无安装程序、无外部运行时）。
   - 体积：6,270,976 字节（约 6.27 MB / 5.98 MiB）；SHA256：`42A12590F4BDC9187B79723AAA1BEE729FA446A8A8468EC031E790D74B6ED4A5`。
   - 技术栈：纯 Rust + egui/eframe（原生 OpenGL/Win32 窗口），无 Flutter/WebView2/Chromium 运行时。
   - 功能：选择端口启动本地 HTTP 服务；查看请求计数；安装/启动/停止/重启/卸载 Cloudflared 服务；配置域名、Tunnel Token、http2、本地代理；查看日志；深色/浅色/跟随系统主题；开机自启；**系统托盘（显示/隐藏窗口、启停本地服务、打开公网地址、退出）**；**一键创建/删除 Cloudflare 子域名映射**。
   - 默认端口 8787，与 Cloudflare Tunnel 路由保持一致；应用当前已启动并监听 `127.0.0.1:8787`。

5. **一键子域名映射（本轮新增）**
   - 在 CloudPier「隧道」页的「子域名映射」区块填写 Cloudflare API Token（DPAPI 加密保存），即可读取当前 Tunnel ingress。
   - 填写子域名前缀（留空表示根域名）和本地端口，点击「一键创建映射」：
     - 自动更新 Cloudflare Tunnel configuration 的 ingress；
     - 自动创建/更新 `{子域名}.kratg.lol` 的 CNAME（指向 `{tunnel_id}.cfargotunnel.com`，Proxied）；
     - 成功后显示 `https://{子域名}.kratg.lol` 和复制按钮。
   - 已实测创建 `app.kratg.lol → http://127.0.0.1:8787`，境外 VPS 访问 `https://app.kratg.lol/` 返回 HTTP 200。

## 三、验收结果

| 验收项 | 结果 |
| --- | --- |
| Cloudflared 服务状态 | Running + Automatic |
| 启动参数 `--protocol http2` | 已生效（进程命令行与事件日志均已核实） |
| 本地代理变量 | `HTTP_PROXY` / `HTTPS_PROXY` 已写入服务注册表 |
| Tunnel 连接状态 | Healthy，1 个 replica，版本 2026.12.0 |
| 公网 HTTPS 响应 | `HTTP/2 200`（从境外 VPS 实测 `https://kratg.lol/`，size 5630 B，0.64 s） |
| 公网 API | `https://kratg.lol/api/status` 返回 `{"ok":true,"port":8787,"status":"online"}`（连续 5 组 root+API 请求均 200） |
| 子域名映射 | `https://app.kratg.lol/` 返回 HTTP 200（一键创建成功，API status 正常） |
| Cloudflare API Token | `/user/tokens/verify` 返回 `active`；Tunnel 配置与 DNS 读写均实测成功 |
| 本地服务 | `http://127.0.0.1:8787/` 返回 200 |
| 域名 DNS | Cloudflare 名称服务器已生效（RDAP 已更新，Cloudflare Zone 显示已激活；Google/Cloudflare DoH 均返回 A 记录） |
| 应用单元测试 | `cargo test --release`：26 项全部通过 |
| 系统托盘 | 托盘图标 + 右键菜单正常（显示 CloudPier / 启动或停止本地服务 / 打开公网地址 / 退出）；关闭主窗口默认隐藏到托盘，本地服务保持运行 |

## 四、使用方式

1. 双击 `C:\AI\CloudPier\dist\CloudPier.exe`。
2. 在「本地服务」页确认端口为 `8787`，点击「启动」。
3. 在「隧道」页确认域名 `kratg.lol`、Token 已配置、协议 http2；服务状态显示 Running。
4. 打开 `https://kratg.lol` 即可访问本地页面。
5. 退出应用会停止本地 HTTP 服务，但不会停止 Cloudflared 系统服务；Cloudflared 随 Windows 开机自启。若希望重启后 `https://kratg.lol` 仍能回源，请保持 CloudPier 运行，或在「设置」页打开「开机自启」（会在登录时显示主窗口）。
6. 创建子域名：打开「隧道 → 子域名映射」，API Token 已配置，点击「刷新映射」可看到当前映射；在「新建映射」输入子域名前缀（如 `blog`）和本地端口，点击「一键创建映射」即可。
7. 关闭主窗口默认隐藏到系统托盘，不停止本地服务；左键单击托盘图标恢复窗口，右键菜单可启停本地服务、打开公网地址或真正退出。使用 `--autostart` 启动时窗口默认隐藏，只显示托盘图标。

## 五、安全与注意事项

- **Token 脱敏**：Tunnel Token 只写入 `C:\ProgramData\cloudflared\token`，文件 ACL 已限制为 SYSTEM 与 Administrators；Cloudflare API Token 使用 Windows DPAPI 加密保存于应用配置 `api_token_protected`，并已存入本机档案（加密）。两个 Token 都不会写入日志、URL 或代码仓库。
- **API Token 权限范围**：Account → Cloudflare Tunnel: Edit；Zone kratg.lol → DNS: Edit、DNS Settings: Edit、Zone: Read、Zone Settings: Edit、SSL and Certificates: Edit。已覆盖一键子域名映射、DNS、SSL 和 Tunnel 路由管理；未授予账号计费、成员管理、删除账号等高风险全权，避免 Token 泄露导致账号被接管。Token 也可在「操作间 → 档案 → Cloudflare · kratg.lol API Token」查看（加密存储）。
- **访问保护**：如需仅限本人/内部访问，建议在 Cloudflare Zero Trust → Access → Applications 为 `kratg.lol` 添加邮箱一次性验证码等访问策略。
- **大文件限制**：Cloudflare 免费套餐单次 HTTP 请求体限制约 100MB，大文件传输需应用侧做分片上传。
- **国内网络提示**：本机直连 Cloudflare 边缘节点可能被重置/丢包。Cloudflared 服务已写入本地代理环境变量；如果本机浏览器访问 `https://kratg.lol` 超时，请在 FlClash/代理客户端里把 `kratg.lol` 加入代理规则（当前规则模式为 `MATCH,节点选择`，但部分节点到该域名边缘 IP 可能仍不稳定）。境外访问已实测正常；若需要国内无代理稳定访问，建议另行使用国内中转或 frp 方案。
- **Cloudflare 免费套餐**：Tunnel 免费额度为 1,000 条，个人使用足够。

## 六、回滚命令

```powershell
# 1. 停止并卸载 Cloudflared 系统服务
Stop-Service -Name Cloudflared -ErrorAction SilentlyContinue
cloudflared service uninstall

# 2. 可选：清理 token 与配置
Remove-Item -Path "C:\ProgramData\cloudflared" -Recurse -Force -ErrorAction SilentlyContinue

# 3. Cloudflare 后台：删除 Tunnel kratg-lol 与 kratg.lol 区域
# 4. Spaceship 后台：把 kratg.lol 的名称服务器改回 launch1/launch2.spaceship.net
```

## 七、变更前原始值备份

- 原始 ImagePath：`"C:\Program Files (x86)\cloudflared\cloudflared.exe" tunnel run --token-file C:\ProgramData\cloudflared\token`
- 原始 Environment：不存在
- 备份文件：`C:\AI\Deep\_tmp\cloudflare-tunnel-20261209\cloudflared-registry-backup.txt`

---

*本报告由自动化配置流程生成；Tunnel Token 未在报告中出现。*
