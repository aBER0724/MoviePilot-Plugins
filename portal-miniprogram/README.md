# Emby 门户微信小程序（Native Shell + nsh-platform-miniprogram）

这是「Emby 门户」的**真正微信小程序**版本：使用 Rust + [Native Shell](https://nsh.dev) 编写界面，通过社区平台 `nsh-platform-miniprogram` 以 WebAssembly 运行在微信小程序逻辑层中，不是 H5、也不使用 `web-view` 套壳。

功能与 H5 版一致，并支持小程序微信一键登录：

- **微信一键登录**：后端配置「小程序 AppID / AppSecret」后，首次在登录页输入公众号「绑定」返回的 6 位绑定码并点「绑定微信并登录」，即可把当前微信与公众号账号关联；之后直接点「微信一键登录」免码进入。未配置小程序凭据或未关联时，仍可用「仅用绑定码登录」。
- **绑定码登录**：在公众号发送「绑定」获取 6 位一次性绑定码（5 分钟有效），登录后换取门户会话 Token；小程序只在本地保存 Token，不保存 Emby 密码或 MoviePilot Token。
- **我的订阅**：查看 MoviePilot 当前订阅、海报、年份/类型/季数、评分、更新与缺集进度。
- **媒体库**：选择 Emby 服务器与媒体库，浏览「最近入库」和媒体库内容，支持库内搜索。
- **搜索订阅**：搜索电影或剧集（TMDB → 豆瓣回退），电视剧选择季数后添加 MoviePilot 订阅并显示结果。
- **我的**：展示已关联的 Emby 用户，说明重新登录方式，支持退出登录；已开启微信登录时可解除微信关联（同步失效其他设备的关联会话），也可在公众号发送 `/解绑小程序` 解除。
- 请求失败时显示错误横幅并可重试；启动时自动校验本地保存的 Token，失效则自动清除并回到登录页。

## 预构建产物（推荐先直接导入）

`dist/` 是已经打包好的微信小程序项目（约 1.0 MB），可直接导入微信开发者工具：

1. 打开微信开发者工具 → 小程序 → **导入项目**；
2. 项目目录选择 `portal-miniprogram/dist`；
3. AppID 使用 `dist/project.config.json` 中已配置的小程序 AppID（可用 `./build.sh --appid wx...` 替换为自己的 AppID，与公众号 AppID 不是同一个）；
4. 后端必须已经更新到包含门户接口的 MoviePilot 插件版本。联调前可先检查：

```sh
curl -i https://mp.aberrrrrrr.space/api/v1/plugin/WechatSubscribe/portal/api/me
```

应返回 `401`（缺少/无效会话 Token）而不是 `404`。小程序请求的 API 地址默认为 `https://mp.aberrrrrrr.space`。

真机调试或上传前，在微信公众平台小程序后台的**开发设置 → 服务器域名**中配置：

- `request 合法域名`：`https://mp.aberrrrrrr.space`
- `downloadFile 合法域名`：`https://mp.aberrrrrrr.space`（海报/缩略图由插件 `/portal/image` 签名代理返回）

`dist/project.config.json` 中 `urlCheck` 为 `false`，仅方便开发者工具本地预览；正式发布前请按微信要求配置域名并完成小程序备案。
> 如果导入 `dist/` 后在手机实机预览出现空白页：先确认项目没有被微信开发者工具转换成「多端应用 / 多端应用（multiPlatform）」——多端容器不支持本项目依赖的 `WXWebAssembly`。若 `dist/` 下出现 `app.miniapp.json`、`project.miniapp.json`、`i18n/` 或开发者工具项目设置显示「多端应用」，请在开发者工具里移除该项目后重新导入干净的 `dist/`（重新运行 `./build.sh --appid wx...` 也会生成不带多端配置的干净项目）。启动失败时页面会显示「Emby 门户启动失败」及具体错误信息，便于定位；也可在真机预览里打开调试查看控制台日志。


## 源码结构

```text
portal-miniprogram/
├── src/lib.rs              # 页面、状态信号与交互逻辑（登录/微信登录/订阅/媒体库/搜索/我的）
├── src/api.rs              # 门户 API 客户端（会话 Token、统一响应包装、图片地址）
├── nsh.json                # NSH 应用描述（名称/ID/版本，root = App）
├── Cargo.toml              # Rust 依赖：nsh-core 0.6.1 + serde/serde_json
├── platform/               # 打过补丁的 nsh-platform-miniprogram 0.1.0 源码
├── build.sh                # 打包脚本（调用 nsh 0.6.1 与 platform）
├── dist/                   # 预构建的微信小程序项目
└── test/mock-flow.js       # 无网络桩测试（登录→订阅→媒体库→搜索订阅→我的/退出）
```

### 对 platform 的补丁

上游 `nsh-platform-miniprogram 0.1.0` 只支持演示性 UI，没有网络和持久化存储；`platform/` 中已包含本项目所需补丁：

- 依赖改为 crates.io 的 `nsh-core 0.6.1` / `nsh-engine 0.6.1`（上游使用会漂移的 git 分支依赖，无法锁定 0.6）；
- 新增 `WxNetwork`（`wx.request` → WASM 的 `http_start` / `nsh_mp_http_done`）以及 `WxStorage`（JS 侧 `wx.getStorageSync` / `wx.setStorageSync` 与 `storage_write`）；
- 更新 `runtime/nsh/nsh-mp.js` 以及 `src/cli/wasm.rs` 的 `PROVIDED` 导入白名单；
- `runtime/nsh/nsh-mp.js` 为标记了 `X-NSH-Wx-Login` 的登录请求调用 `wx.login` 获取一次性 `js_code` 并注入请求体，临时码不写入页面数据或持久化存储；
- `nsh_mp_http_done` 后连续 pump，确保“网络回调里再发起请求/继续异步任务”能正常推进。

### API 地址

默认 API 源固定为 `https://mp.aberrrrrrr.space`，与线上的门户接口同源；小程序不需要托管 H5 静态页面，只需要能访问该域名下的 `/api/v1/plugin/WechatSubscribe/portal/...`。如要指向测试环境，可在编译时设置 `PORTAL_API_ORIGIN`（`src/api.rs` 通过 `option_env!` 读取，只填 scheme + host，例如 `https://test.example.com`），或修改 `src/api.rs` 后重新打包。

## 从源码构建

需要：Rust 工具链 `1.98.0`（构建 nsh CLI 与 platform CLI）、`nightly` 工具链及 `wasm32-unknown-unknown` 目标（编译小程序 WASM）、`binaryen`（`wasm-opt`，用于将预编译 `std` 残留指令降级为 iOS `WXWebAssembly` 所需的 MVP + mutable-globals）、`nsh` CLI **0.6.1**（不要用当前系统的其他版本，`platform 0.1.0` 对应 NSH 0.6.x）。

```sh
rustup toolchain install 1.98.0
rustup +nightly target add wasm32-unknown-unknown

# 安装 nsh 0.6.1，并命名为 nsh061 以便与系统 nsh 共存
mkdir -p "$HOME/.local/bin"
cargo +1.98.0 install nsh-cli --version 0.6.1 --locked --root "$HOME/.nsh061"
cp "$HOME/.nsh061/bin/nsh" "$HOME/.local/bin/nsh061"
```

然后在本目录打包：

```sh
./build.sh --appid wx570a11424461eac9     # 重新生成 dist/ 并写入当前小程序 AppID
./build.sh --appid wx1234567890abcdef     # 替换为自己的小程序 AppID
./build.sh /tmp/emby-portal-dist --appid wx123 # 输出到其他目录
```

`build.sh` 直接用 `cargo run --release --locked --manifest-path platform/Cargo.toml` 运行仓库内的 platform CLI（无需单独安装平台 CLI，也不会误用 PATH 上缺少 `wx.login` 桥接的旧版本），并以 `NSH_MINIPROGRAM_SOURCE=<绝对路径>/platform` 与 `RUSTUP_TOOLCHAIN=nightly` 调用 `nsh061 package --target miniprogram`，最后校验产物 `nsh-mp.js` 与 `platform/runtime/nsh/nsh-mp.js` 一致。如果你的 `nsh061` 不在默认位置，可设置环境变量 `NSH_BIN`。

无开发者工具时可运行桩测试（不发起真实网络请求）：

```sh
node test/mock-flow.js
```

测试会加载 `dist/nsh/nsh-mp.js` 与 `dist/nsh/app.wasm.br`，用模拟 `wx`/宿主驱动完整流程：登录页 → 微信一键登录引导 → 绑定码关联微信登录 → 订阅列表 → 媒体库切换与库内搜索 → 搜索并选择季数订阅 → 我的 → 退出登录 → 退出后微信免码登录 → 解除微信关联 → `wx.login` 失败提示 → 仅用绑定码登录 → 错误绑定码提示。

## 与公众号后端的关系

小程序复用 `plugins.v3/wechatsubscribe/__init__.py` 提供的门户接口（与 H5 版本共用会话与数据接口），并额外使用小程序微信登录接口：

- `POST /api/v1/plugin/WechatSubscribe/portal/api/wechat/login`（请求体 `{ "js_code": "..." }`；首次关联时再加 `"code": "6 位绑定码"`）
- `POST /api/v1/plugin/WechatSubscribe/portal/api/wechat/unlink`
- `POST /api/v1/plugin/WechatSubscribe/portal/api/login`
- `POST /api/v1/plugin/WechatSubscribe/portal/api/logout`
- `GET /api/v1/plugin/WechatSubscribe/portal/api/me`
- `GET /api/v1/plugin/WechatSubscribe/portal/api/subscriptions`
- `POST /api/v1/plugin/WechatSubscribe/portal/api/media/search`
- `POST /api/v1/plugin/WechatSubscribe/portal/api/media/subscribe`
- `GET /api/v1/plugin/WechatSubscribe/portal/api/emby/libraries`
- `GET /api/v1/plugin/WechatSubscribe/portal/api/emby/latest`
- `GET /api/v1/plugin/WechatSubscribe/portal/api/emby/items`
- `GET /api/v1/plugin/WechatSubscribe/portal/api/emby/search`
- `GET /api/v1/plugin/WechatSubscribe/portal/image?u=...&s=...`

公众号白名单内的 OpenID，或已通过公众号「/emby」完成 Emby 注册并关联 Wizarr 的 OpenID，在小程序登录页输入公众号「绑定」返回的 6 位绑定码即可登录。白名单用户无需再注册 Emby。

启用微信一键登录需要在插件配置中填写「小程序 AppID」和「小程序 AppSecret」（在微信公众平台小程序后台获取，不是公众号 AppID/AppSecret），并让 MoviePilot 能访问 `https://api.weixin.qq.com`（如服务器出口受限，可配置插件里的「公众号接口代理地址」）。`wx.login` 返回的临时码由后端换取小程序身份；`session_key` 和小程序 OpenID 不返回前端、不写入插件数据，插件只保存不可逆关联标识以匹配公众号 OpenID。解除关联可在小程序「我的」操作，或在公众号发送 `/解绑小程序`。

## 注意事项

- `nsh-platform-miniprogram` 是社区实验平台；本项目使用其 Rust 目标，不支持 TSX（H5 版仍在 `portal-nsh/` 中保留）。
- 首期不包含视频播放；播放仍由 Emby 客户端/Emby 网页完成。
- `app.wasm.br` 约 0.93 MB（解压后 3.25 MB），整个小程序项目约 1.0 MB；WASM 由 `WXWebAssembly` 加载。
- `dist/` 已内置当前小程序 AppID；更换 AppID 时用 `./build.sh --appid wx...` 重新打包，或在微信开发者工具中修改。
- 微信一键登录依赖小程序后台配置的 AppID/AppSecret 与插件配置一致；插件未配置时，小程序仍可使用「仅用绑定码登录」。
