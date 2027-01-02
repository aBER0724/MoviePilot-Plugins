# 公众号订阅

在微信公众号里发送「搜 片名」，搜索并添加 MoviePilot 订阅。支持多条候选编号选择与指定季数，并可通过 Wizarr 完成 Emby 注册；注册成功后微信 OpenID 会自动与 Emby 账号关联并开通订阅权限。

## 功能

- 关注公众号后发送 `搜 片名`，即可通过 MoviePilot 搜索并添加订阅；普通文字不会触发搜索。
- 搜索到多个结果时列出编号候选，回复编号选择；电视剧可指定季数。
- 白名单 OpenID，或已通过公众号邀请注册 Emby 并关联有效 Emby 账号的 OpenID，可以搜索和添加订阅；其他人发送 `/id` 可查看自己的 OpenID。
- 处理结果优先被动回复；插件最多等待约 4 秒，超时先回复「收到，正在处理中」并转后台继续执行。未配置 AppID/AppSecret 时，稍后发送「结果」查看最近一次结果；配置后由客服消息自动推送（需要测试号或认证服务号，且粉丝在 48 小时内有过互动）。
- 配置 Wizarr 和 Emby 注册认证码后，任何关注者发送 `/emby` 或「注册」并通过认证码，即可通过 Wizarr API 创建一条限 1 人使用的 Emby 注册邀请并返回完整链接。
- 创建邀请时插件会记录邀请码与申请人的微信 OpenID 对应关系，不依赖 Wizarr 后台是否有备注字段；用户完成注册后，插件定时从 Wizarr 读取已使用的邀请和用户列表，自动建立 OpenID ↔ Emby 账号关联并允许其订阅；Emby 账号被删除后自动收回权限。
- 启用「有人注册 Emby 时通知我」后，插件定时检查 Wizarr 新用户，通过 MoviePilot 通知渠道及可选公众号客服消息通知管理员。
- 提供 Emby 门户（Native Shell Web H5 与微信小程序两个版本）：公众号白名单用户或已关联 Emby 的公众号用户发送「绑定」获取 6 位一次性绑定码，在门户登录后可查看 MoviePilot 当前订阅、浏览 Emby 媒体库/最近入库、搜索 Emby 资源，以及搜索影视并添加 MoviePilot 订阅。微信小程序版还支持在配置小程序 AppID/AppSecret 后，首次用绑定码关联微信、之后直接微信一键登录。

## 测试通知

保存插件配置后，可以在插件详情页或配置页点击「发送测试通知」按钮，测试管理员通知渠道：

- 会向「接收注册通知的公众号 OpenID」发送一条公众号客服消息（需配置 AppID/AppSecret、IP 白名单，且该 OpenID 48 小时内与公众号互动过）
- 同时发送一条 MoviePilot「插件」消息通知
- 接口返回具体结果，例如公众号客服消息是否发送成功、MoviePilot 通知是否发送成功，以及缺少的配置项；详细 errcode 查看 MoviePilot 日志

## 使用前准备

1. 准备一个可公网访问的 MoviePilot 地址。微信公众平台的服务器配置要求 HTTPS 回调地址，通常需要经过反向代理、隧道或公网服务器中转。
2. 在微信公众平台（或公众号测试号后台）配置「服务器配置」：
   - 服务器地址 URL：`https://你的MoviePilot地址/api/v1/plugin/WechatSubscribe/callback`
   - Token：与插件配置中的公众号服务器 Token 完全一致
   - 消息加解密方式：选择「明文模式」
   - 保存并启用服务器配置
3. 在 MoviePilot 中启用本插件，填写 Token 和允许的 OpenID。
4. 向公众号发送 `/id`，把返回的 OpenID 加入插件配置的「允许的 OpenID」后保存。

如需 Emby 注册功能，再准备 Wizarr：

1. 确认 Wizarr 已连接好 Emby 服务器并通过验证。
2. 在 Wizarr 后台「Settings → API Keys」创建一个 API Key。
3. 在插件配置中填写 Wizarr 地址（MoviePilot 容器可访问，例如 `http://wizarr:5690`）、Wizarr API Key 和 Wizarr 对外注册地址（粉丝浏览器可打开，例如 `https://join.example.com`）。
4. 如有多个 Emby 服务器，填写 Wizarr Emby 服务器 ID（可在 Wizarr 服务器列表或 `/api/servers` 查看）；留空时自动选择第一个已验证的 Emby 服务器。
5. 填写「Emby 注册认证码」，粉丝必须先通过认证才能获得注册链接；留空则禁用 Emby 注册。
6. 保持「已注册 Emby 用户自动允许订阅」开启，通过公众号邀请链接完成注册的粉丝会自动获得订阅权限，无需你手动收集 OpenID 加白名单。
7. 如需接收注册通知，保持「有人注册 Emby 时通知我」开启；可填写自己的公众号 OpenID 作为「接收注册通知的公众号 OpenID」，也可在 Wizarr 的「Settings → Notifications」额外配置通知代理。

> 公众号测试号即可验证回调与被动回复；如需异步推送结果，请同时填写 AppID 与 AppSecret，并把 MoviePilot 出口 IP 加入公众号后台的 IP 白名单。Wizarr 需要支持 REST API（可访问 `/api/docs/`）。

## 自定义菜单推荐

可以在微信公众号后台「内容与互动 → 自定义菜单」手动配置以下菜单（菜单点击通过 `CLICK` 事件发送 `EventKey`）：

| 一级菜单 | 二级菜单 | 类型 | EventKey | 点击效果 |
| --- | --- | --- | --- | --- |
| 搜片 | — | 点击推事件 | `WX_SEARCH` | 提示发送 `搜 片名`（未授权用户静默） |
| Emby注册 | — | 点击推事件 | `WX_EMBY` | 等同于发送 `/emby`，仍会提示输入 Emby 注册认证码，验证后返回注册链接 |
| 我的服务 | 我的 OpenID | 点击推事件 | `WX_ID` | 返回自己的 OpenID |
|  | 使用帮助 | 点击推事件 | `WX_HELP` | 返回公众号使用说明 |
|  | Emby 门户 | 跳转网页 | — | 可选，填写 H5 门户页面地址（例如 `https://mp.aberrrrrrr.space/portal/`）；需先按下方说明部署 Native Shell H5 前端，微信小程序版无需配置菜单跳转 |

注意：不要把 Emby 注册认证码写进菜单名称、EventKey 或 URL，菜单是公开可见的；点击 `WX_EMBY` 后再在对话中输入认证码即可。

## 配置项

| 配置项 | 默认值 | 说明 |
| --- | --- | --- |
| 启用插件 | 关闭 | 开启后接收公众号回调 |
| 最多候选数 | `5` | 搜索结果最多展示的候选数量，范围 1-10 |
| 公众号服务器 Token | 空 | 必填，与微信公众平台服务器配置中的 Token 一致，用于回调验签 |
| 允许的 OpenID | 空 | 手动授权名单，多个 OpenID 用换行、逗号或分号分隔；开启自动授权后，已关联有效 Emby 账号的 OpenID 也会自动允许订阅，不要求在此重复填写 |
| 公众号 AppID | 空 | 可选，与 AppSecret 同时填写后启用客服消息自动推送异步结果；未填写时粉丝需发送「结果」手动查看；需要测试号或认证服务号 |
| 公众号 AppSecret | 空 | 可选，与 AppID 同时填写后启用客服消息推送；公众号后台需配置服务器出口 IP 白名单；客服消息仅在粉丝最近互动后 48 小时内可发送 |
| 小程序 AppID（可选） | 空 | 可选，填写微信小程序（不是公众号）的 AppID；与小程序 AppSecret 同时填写后，小程序端可启用微信一键登录；留空时小程序只能使用绑定码登录 |
| 小程序 AppSecret（可选） | 空 | 可选，仅保存在插件配置中，用于服务端换取小程序登录身份；不会返回给前端，也不会写入日志 |
| 公众号接口代理地址（可选） | 空 | 可选，用于获取公众号 access_token、发送客服消息以及小程序登录校验（`jscode2session`），格式如 `http://服务器IP:7890` 或 `socks5h://服务器IP:1080`；留空直连；使用代理后微信看到的来源 IP 为代理出口 IP，需将该 IP 加入公众号 IP 白名单 |
| 公众号接口使用系统代理 | 关闭 | 开启且未填写代理地址时，使用 MoviePilot 全局代理访问公众号接口 |
| Wizarr 地址（Emby 注册可选） | 空 | 可选，MoviePilot 能访问到的 Wizarr 地址，末尾不需要加 `/api` |
| Wizarr API Key | 空 | 可选，与 Wizarr 地址同时填写后启用 Emby 注册 |
| Wizarr 对外注册地址（可选） | 空 | 可选，粉丝打开注册链接时使用的地址；留空使用 Wizarr 地址 |
| Wizarr Emby 服务器 ID（可选） | 空 | 可选，多个用逗号分隔；留空自动选择第一个已验证的 Emby 服务器 |
| 注册链接有效期（天） | `7` | 支持 1、7、30 天，默认 7 天 |
| Emby 账号有效期 | `unlimited` | 填 `unlimited` 表示长期有效，或填天数如 `30` |
| Emby 注册认证码 | 空 | 必填（仅公众号 `/emby` 走 Wizarr 时需要），粉丝发送 `/emby` 后需输入该认证码或直接发送 `/emby 认证码` 才能获取链接；留空禁用公众号 Wizarr 注册；连续输错 5 次锁定 10 分钟 |
| 小程序直连 Emby 一次性邀请码（可选） | 空 | 可选，每行填写一个 4-64 位字母/数字邀请码，也可在插件详情页一键生成；用于小程序登录页与「我的」页直连 Emby 注册，每个邀请码仅限使用 1 次，重新保存配置不会重置已使用的码 |
| 直连注册目标 Emby 服务器（可选） | 空 | 可选，填写 MoviePilot 媒体服务器中已配置的 Emby 名称；留空默认选择第一个已启用且带 API Key 的 Emby 服务器 |
| 直连注册权限模板用户（可选） | 空 | 可选，填写一个已有 Emby 用户名，新注册账号自动复制其媒体库与播放权限并强制关闭管理员及删库权限；留空使用安全默认权限 |
| Emby 客户端访问地址（可选） | 空 | 可选，填写 Emby 对外访问地址（例如 `https://emby.example.com`），小程序注册成功后在「我的」页展示并支持一键复制 |
| 有人注册 Emby 时通知我 | 开启 | 定时检查 Wizarr 新用户并通知管理员 |
| 接收注册通知的公众号 OpenID（可选） | 空 | 填写后额外向该 OpenID 发送公众号客服消息；需要 AppID/AppSecret，且该 OpenID 在 48 小时内与公众号互动过；留空只走 MoviePilot 通知渠道 |
| 已注册 Emby 用户自动允许订阅 | 开启 | 通过公众号 `/emby` 邀请链接完成注册后，自动把申请人的 OpenID 与 Emby 账号关联并允许其搜索/添加订阅，无需手动加入白名单；Emby 账号被删除后自动收回 |
| 关注欢迎语（可选） | 空 | 填写后粉丝关注公众号时自动回复该文字；留空则不自动回复关注事件，避免覆盖公众号后台原有的被关注回复 |

## 使用方式

向公众号发送文字消息：

| 消息 | 作用 |
| --- | --- |
| `搜 三体` | 搜索片名；唯一结果直接添加订阅，多条结果返回编号候选 |
| `搜 三体 第二季` | 指定订阅第 2 季（也支持 `搜 三体 S2`） |
| `1` | 从搜索结果候选列表中选择第 1 个结果（多候选时后台结果通常是该列表，并非直接订阅） |
| `1 2` | 选择第 1 个结果并订阅第 2 季（也支持 `1 第二季`、`1 S2`） |
| `/绑定`、`绑定`、`绑定码`、`登录` | 公众号白名单用户或已关联 Emby 的公众号用户获取 Emby 门户 6 位登录绑定码（5 分钟内有效、只能使用一次）；未授权用户静默忽略 |
| `/解绑小程序` | 解除当前公众号 OpenID 与微信小程序的登录关联，并让通过该关联登录的会话失效；不影响 Emby 账号与订阅；未授权用户静默忽略 |
| `/id` | 查看自己的 OpenID |
| `结果` | 查看最近一次处理结果；后台任务尚未完成时提示继续等待 |
| `取消` | 放弃当前候选列表 |
| `/emby`、`/emby注册`、`/注册`、`注册`、`emby注册` | 任何关注者都可使用；进入前置认证，认证通过后获取一条限 1 人使用的 Emby 注册链接（需已配置 Wizarr 和认证码） |
| `/emby 认证码`、`/emby注册 认证码`、`注册 认证码` | 直接带认证码获取 Emby 注册链接 |
| `帮助` | 查看使用说明 |

说明：

- 只有以 `搜` 或 `搜索` 开头的文字才会触发搜索，例如 `搜 三体`、`搜索 三体 S2`；其他普通聊天内容不会触发搜索，只会提示正确用法。
- 没有订阅权限的用户（不在白名单且未关联有效 Emby 账号）发送普通文字、编号选择或「搜 片名」会被静默忽略，不回复任何内容；但仍可发送 `/id` 查看 OpenID、`/emby` 进入 Emby 注册、发送「帮助」查看用法。
- 电影候选会忽略季数选择。
- 电视剧未指定季数时默认订阅第 1 季。
- 候选列表默认保留 2 分钟（120 秒），超时后再回复编号会提示重新搜索；直接发送新的「搜 片名」会立即开始新搜索并覆盖旧候选，发送 `取消` 可立刻清除候选。
- 微信要求 5 秒内返回被动回复；插件最多等待约 4 秒，搜索或订阅超时会先回复「收到，正在处理中。完成后发送「结果」查看。」（已配置 AppID/AppSecret 时提示会改为通过公众号消息发送），任务仍在后台继续执行，并非报错。
- 发送「结果」时若后台任务尚未完成，会提示「还在处理中，请稍等几秒再发送『结果』查看。」；完成后会返回搜索结果候选或订阅结果。
- 未配置 AppID/AppSecret 时无法主动推送第二次消息，必须由粉丝发送「结果」查看；配置后后台任务完成会自动通过客服消息推送结果。公众号客服消息只能在粉丝与公众号最近一次互动后的 48 小时内发送，超出窗口时仍需发送「结果」查询。
- 发送 `/emby` 或 `/emby注册` 后，插件会先要求回复认证码；认证通过后再在 Wizarr 中创建一条限 1 人使用的邀请（默认 7 天内有效，账号有效期由配置决定），返回「对外注册地址 + 邀请路径」组成的完整链接。发送「取消」可退出认证。
- 关注公众号时是否自动回复由「关注欢迎语（可选）」控制；留空时插件不回复关注事件。
- Emby 注册不要求先进入「允许的 OpenID」名单，但必须输入正确的注册认证码；订阅搜索/添加才需要白名单或已关联有效的 Emby 账号。
- 只有通过公众号 `/emby` 申请到的 Wizarr 邀请才会被自动关联：插件本地保存了邀请码与 OpenID 的对应关系，不依赖 Wizarr 创建邀请界面是否提供备注字段。旧版本创建的邀请如果没有本地邀请码映射，无法补关联，需要让用户重新通过公众号 `/emby` 申请链接；在 Wizarr 后台手动创建的邀请或手动加到 Emby 的账号仍需加入白名单或使用公众号邀请链接。
- 注册通知和自动关联每 60 秒检查一次 Wizarr 用户/邀请列表；首次运行只建立已有用户基线，不会把已有用户当成新注册通知。已关联用户如果发送「搜 片名」时尚未同步，插件会立即同步一次关联再处理订阅。
- 关联关系持久化保存在插件数据中；如果 Wizarr 里删除了该 Emby 用户，下次轮询会自动移除关联并收回自动订阅权限。
- 兼容新版 Wizarr API 将邀请的 `used_by` 序列化为 `<User 16>` 这种对象字符串的情况：插件会按用户 ID 匹配 `/api/users` 中的注册用户，而不是把它当成用户名。
- MoviePilot 通知渠道需要为插件消息（“插件”场景）开启路由；如填写了通知 OpenID，还会额外尝试公众号客服消息，失败时管理员可发送「结果」查看最近一次通知。

## Emby 门户（Native Shell H5，可选）

`portal-nsh/` 是使用 Native Shell（`nsh`）TSX 编写的前端，打包为静态 Web 站点，供公众号白名单用户或已注册 Emby 的公众号用户使用。前端不保存 Emby 密码或 MoviePilot API Token，接口通过 MoviePilot 插件提供的匿名门户接口访问会话 Token。

### 登录流程

1. 用户在微信公众号发送 `/绑定`（也支持 `绑定`、`绑定码`、`登录`）。
2. 插件确认该 OpenID 在公众号白名单内，或已关联有效 Emby 账号后，回复 6 位绑定码，5 分钟内有效且只能使用一次；白名单用户即使没有通过公众号注册 Emby 也可直接登录门户，门户返回的用户名显示为「已授权用户」。
3. 用户在门户页面输入绑定码登录；门户会话默认 30 天有效，服务端只保存 Token 的 SHA-256 摘要。
4. 已关联 Emby 的非白名单用户，如果 Wizarr 中该 Emby 用户被删除，插件轮询收回关联后，已有门户会话会立即失效；白名单用户不受影响。

门户接口：

- 所有 `/api/v1/plugin/WechatSubscribe/portal/api/*` 接口要求 `Authorization: Bearer <门户会话 Token>`，不使用 MoviePilot API Token。
- 图片统一走插件签名代理 `/api/v1/plugin/WechatSubscribe/portal/image?u=...&s=...`，由插件代取 Emby 海报与 TMDB 图片，避免前端跨域、混合内容或暴露内网 Emby 地址。
- 门户接口返回 `{ "success": boolean, "data": ..., "message": string }` 统一包装；会话无效返回 HTTP 401。

### 构建与部署

需要本机安装 `nsh` CLI，在插件仓根目录执行：

```sh
cd portal-nsh
nsh test
nsh package --target web
```

产物位于 `portal-nsh/.nsh/out/Emby 门户/`，是一个纯静态站点（包含预压缩的 `.br`/`.gz` 文件），可以部署到现有 HTTPS 域名下，例如 `https://mp.aberrrrrrr.space/portal/`。前端内置 API 路径为同源绝对路径 `/api/v1/plugin/WechatSubscribe/portal/...`，因此门户站点和 MoviePilot 需要使用同一个域名（或由反向代理保持同源）。

Nginx 示例（路径按实际部署位置调整）：

```nginx
# 门户静态站点
location /portal/ {
    alias /var/www/emby-portal/;
    try_files $uri $uri/ /portal/index.html;
    location ~* \.(wasm)$ {
        default_type application/wasm;
    }
    location ~* \.(js|css|wasm|png|svg|webmanifest)$ {
        add_header Cache-Control "public, max-age=31536000, immutable";
    }
    location ~* (index\.html|manifest\.webmanifest)$ {
        add_header Cache-Control "no-cache";
    }
    gzip_static on;
    brotli_static on;
}

# 现有 MoviePilot API 代理保持 /api/ -> http://127.0.0.1:3000
```

`nsh package --target web --run` 可以在本机 `http://127.0.0.1:4173/` 预览纯前端页面；需要连同接口联调时，把预览页面的 `/api/` 反向代理到 MoviePilot。前端开发与测试说明见 `portal-nsh/README.md`。

### Emby 门户微信小程序（nsh-platform-miniprogram）

`portal-miniprogram/` 是基于 Native Shell Rust 目标、通过社区平台 `nsh-platform-miniprogram` 运行在微信小程序中的前端，功能与 H5 门户一致，共用同一套 `/portal/api/*` 接口；不是 H5，也不是 `web-view` 套壳。

- `portal-miniprogram/dist/` 是预构建的小程序项目（约 1.0 MB，`dist/project.config.json` 已写入当前小程序 AppID），可直接在微信开发者工具中导入预览；
- 正式预览/上传前需要自己的小程序 AppID（与公众号 AppID 不同），并在微信公众平台小程序后台配置服务器域名：`request 合法域名` 与 `downloadFile 合法域名` 均添加 `https://mp.aberrrrrrr.space`（海报图片由插件 `/portal/image` 签名代理返回）；`dist/project.config.json` 的 `urlCheck: false` 仅便于本地调试；
- 微信一键登录：在插件配置中填写「小程序 AppID」和「小程序 AppSecret」后，小程序内首次仍输入公众号「绑定」返回的 6 位绑定码，点「绑定微信并登录」完成关联；之后可直接点「微信一键登录」免码进入。关联可在小程序「我的」中解除，或在公众号发送 `/解绑小程序`；不配置小程序 AppID/AppSecret 时，小程序保留「仅用绑定码登录」；
- 联调前先确认线上插件已包含门户接口：`GET https://mp.aberrrrrrr.space/api/v1/plugin/WechatSubscribe/portal/api/me` 应返回 401 而不是 404；
- 在手机实机预览若出现空白页：确认开发者工具里的项目没有被转换成「多端应用（multiPlatform）」（`dist/` 中不应出现 `app.miniapp.json`、`project.miniapp.json`、`i18n/`），多端容器不支持本项目依赖的 `WXWebAssembly`；如果有，请移除该项目后重新导入干净的 `portal-miniprogram/dist/`。启动异常时页面会直接显示失败原因与重试按钮，便于排查；
- 源码在 `portal-miniprogram/src/`；从源码打包需要 `nsh 0.6.1` 以及 `portal-miniprogram/platform/` 中已补充网络、存储与 `wx.login` 桥接的 `nsh-platform-miniprogram`，具体步骤和无网络桩测试见 `portal-miniprogram/README.md`。

### 门户接口说明

| 方法 | 路径 | 说明 |
| --- | --- | --- |
| POST | `/portal/api/login` | 绑定码登录，返回会话 Token 与用户信息 |
| POST | `/portal/api/wechat/login` | 小程序微信登录：用 `js_code` 换取小程序身份；首次需同时提交公众号 6 位绑定码完成关联 |
| POST | `/portal/api/wechat/unlink` | 解除当前微信登录关联并失效相关会话（需微信登录态） |
| POST | `/portal/api/logout` | 退出当前门户会话 |
| GET | `/portal/api/me` | 当前登录用户 |
| GET | `/portal/api/subscriptions` | MoviePilot 当前订阅列表（海报经代理） |
| POST | `/portal/api/media/search` | 搜索影视候选（TMDB → 豆瓣回退，复用公众号搜索逻辑） |
| POST | `/portal/api/media/subscribe` | 按候选与季数添加 MoviePilot 订阅 |
| GET | `/portal/api/emby/libraries` | 已启用 Emby 服务器的媒体库列表 |
| GET | `/portal/api/emby/latest` | Emby 最近入库条目 |
| GET | `/portal/api/emby/items` | 分页浏览指定 Emby 媒体库 |
| GET | `/portal/api/emby/search` | 搜索 Emby 媒体库资源 |
| GET | `/portal/image` | 签名图片代理（无需会话 Token，凭签名访问） |

## 安全说明

- 回调接口不需要 MoviePilot 登录态，但每次请求都会校验微信 SHA1 签名，Token 错误直接拒绝。
- 订阅操作仅对「允许的 OpenID」白名单或已关联有效 Emby 账号的 OpenID 开放。
- Emby 注册对所有关注者开放，但需要注册认证码，连续输错 5 次会锁定 10 分钟；认证码和 Wizarr API Key 不会写入日志。
- OpenID 与 Emby 账号的关联仅基于公众号发出的 Wizarr 邀请（本地记录的邀请码映射）和 Wizarr 的已使用记录；如果邀请链接被转发给其他人使用，关联到的是申请人 OpenID，请勿把你的认证码或专属链接随意转发。
- 回调接口仅接受明文模式 XML，拒绝 DTD/ENTITY 与超过 64KB 的报文。
- 后台任务有按 MsgId 去重，避免微信超时重试导致重复搜索或重复添加订阅。
- 门户绑定码 5 分钟有效、只能使用一次，并按来源限制连续失败次数（10 次/10 分钟）；门户会话默认 30 天有效，服务端仅保存 Token 摘要；Emby 关联被收回后门户会话同步失效。
- 小程序微信登录的身份校验在服务端完成，`session_key`、临时 `js_code` 和小程序 `openid` 均不返回给前端也不持久化；插件只保存不可逆的关联标识用于匹配已关联的公众号 OpenID，解绑或取消白名单/收回 Emby 关联后，相关微信登录与已签发会话同步失效。
- 门户图片代理只接受插件 HMAC 签名的地址，签名不匹配直接返回 403，避免成为任意 URL 的开放代理。

## 常见问题

**公众号后台保存服务器配置提示失败？**

检查 MoviePilot 是否能被微信公网访问、URL 是否以 `/api/v1/plugin/WechatSubscribe/callback` 结尾、Token 是否一致，以及插件是否已启用并填写了 Token。

**公众号发消息没有反应 / 未授权被忽略？**

没有订阅权限的用户（不在白名单且未关联有效 Emby 账号）发送普通文字或 `搜 片名` 会被静默忽略，不会收到内容提示。发送 `/id` 获取自己的 OpenID 并让管理员加入「允许的 OpenID」，或发送 `/emby` 输入认证码完成 Emby 注册；注册成功后会自动开通订阅权限。

**为什么发送「搜 片名」后只回复「收到，正在处理中。完成后发送「结果」查看。」？**

这说明搜索或订阅耗时超过了插件约 4 秒的被动回复等待时间，插件先把消息转为后台继续处理，避免超过微信 5 秒限制，并不是报错。若未配置 AppID/AppSecret，插件不会主动推送第二次消息，请等几秒后向公众号发送「结果」查看；如果任务还在执行会提示继续等待。配置 AppID 和 AppSecret 后，后台完成会自动通过客服消息把结果发给你。如果长时间后发送「结果」显示处理失败或没有结果，请检查 MoviePilot 日志、TMDB/网络搜索是否超时；非白名单用户首次发送「搜 片名」还会触发一次 Wizarr 关联同步，网络慢时也会超过等待时间。

**发送「搜 片名」后返回的是编号列表而不是已添加订阅？**

片名匹配到多部电影或剧集时，插件会返回候选编号列表，需再回复编号（例如 `1` 或 `1 第二季`）选择具体条目后才添加订阅；只有唯一匹配时会直接添加订阅。

**「获取公众号 access_token 失败 errcode=40164 invalid ip ... not in whitelist」且出口 IP 不固定怎么办？**

可以把公众号接口走服务器代理：在服务器上准备一个 HTTP/HTTPS 正向代理（如 Clash/mihomo、tinyproxy、Squid 等，注意不是普通网站反向代理），把服务器固定出口 IP 加入公众号 IP 白名单，然后在插件配置「公众号接口代理地址（可选）」填写该代理地址，例如 `http://服务器IP:7890`；如果 MoviePilot 已配置全局代理，也可以开启「公众号接口使用系统代理」。保存后会清除旧的 access_token 缓存，重新获取并发送客服消息。代理只作用于微信 access_token 与客服消息接口，不影响 Wizarr、搜索或订阅。

**日志提示「获取公众号 access_token 失败 errcode=40164 invalid ip ... not in whitelist」？**

说明微信拒绝了主动推送，所有异步搜索结果、Emby 注册通知的公众号客服消息都会发送失败。请到微信公众平台「设置与开发 → 基本配置 → IP 白名单」（测试号在对应配置页）把日志中的出口 IP 加入白名单并保存，等待几分钟后再试；如果 MoviePilot 出口 IP 是动态变化的，需要固定出口 IP/代理，否则 IP 变化后会再次报错。同时确认插件配置里的 AppID 与 AppSecret 两项都已填写并保存。

**日志反复提示「轮询 Wizarr 邀请列表失败：连接 Wizarr 失败」？**

自动关联依赖 `GET /api/invitations` 读取邀请状态、邀请码和 `label`，该接口持续失败时，即使 `/api/users` 能读到新注册用户，也无法建立 OpenID 与 Emby 账号的关联，未在白名单的用户会被拒绝搜索。可在 MoviePilot 容器内请求同一接口排查（把地址和 Key 换成你的配置）：

```sh
docker exec -it moviepilot sh -c 'curl -sS -i -H "X-API-Key: 你的APIKey" http://wizarr:5690/api/invitations'
```

正常应返回 HTTP 200 和 JSON；若不是，请查看 Wizarr 容器日志（如 `docker logs --tail=100 wizarr`）排查 5xx、接口版本差异或网络超时。修复后下一次轮询会自动从已使用邀请建立关联，无需用户重新注册。

**点击「发送测试通知」提示失败？**

按接口返回的原因检查：未配置「接收注册通知的公众号 OpenID」时无法测试微信客服消息；未配置 AppID/AppSecret 时同理；日志出现 `40164` 检查公众号 IP 白名单，`45015` 表示管理员微信超过 48 小时未与公众号互动（发一次 `/id` 刷新），`48001` 表示当前公众号没有客服消息接口权限（通常为未认证订阅号/个人号，需要认证服务号或公众号测试号；也可以改用 MoviePilot 通知渠道接收管理员通知），`40003`/`43004` 检查 OpenID 是否属于当前公众号并已关注。

**配置了 AppID/AppSecret 但仍收不到异步结果？**

确认公众号/测试号具备客服接口权限、MoviePilot 出口 IP 已加入公众号 IP 白名单；如果已超过粉丝 48 小时互动窗口，发送「结果」仍可查看最近一次结果。未填写 AppID/AppSecret 时不会主动推送，需要手动发送「结果」。

**发送 `/emby` 提示没有可用 Emby 服务器或获取失败？**

检查 Wizarr 地址是否能在 MoviePilot 容器内访问、API Key 是否有效、Wizarr 中是否有已验证的 Emby 服务器；有多个服务器时可在插件配置中填写服务器 ID。

**关注公众号时为什么没有自动回复或欢迎语不对？**

插件配置的「关注欢迎语（可选）」留空时不会被动回复关注事件，避免覆盖公众号后台原有的被关注回复；如需自定义欢迎语，把文字填到该配置项即可。

**注册链接打开后打不开或无法注册？**

检查「Wizarr 对外注册地址」是否是公众号粉丝浏览器可访问的外部地址；链接默认限 1 人使用，且超过配置的有效期后会失效。

**发送 `/emby` 或 `/emby注册` 提示需要认证码或认证失败？**

请在插件配置中设置「Emby 注册认证码」，粉丝发送 `/emby`（或 `/emby注册`、`/注册`）后回复该认证码，或直接发送 `/emby 认证码`；连续输错 5 次会被锁定 10 分钟，发送「取消」可退出认证。

**用户已经注册了 Emby，为什么还不能订阅？**

确认该注册是通过公众号 `/emby` 发出的邀请链接完成的，并且插件配置中「已注册 Emby 用户自动允许订阅」已开启；等待最多 60 秒或重新发送「搜 片名」触发立即同步。如果用户是在 Wizarr 后台手动创建邀请或在 Emby 手动创建的账号，无法自动对应 OpenID，需要把 OpenID 加入「允许的 OpenID」白名单，或让用户重新通过公众号 `/emby` 邀请链接注册。如果该链接是旧版本生成、插件没有本地邀请码映射的邀请，无法自动补关联，也需要重新发送 `/emby` 申请新链接。

**用户被删除后还能订阅吗？**

不能，下一次轮询（约 1 分钟）会从 Wizarr 用户列表确认关联的 Emby 账号已不存在，自动移除关联并收回订阅权限；手动白名单不受影响。

**有人注册了但没有收到通知？**

确认插件已启用、Wizarr 地址/API Key 正确且「有人注册 Emby 时通知我」已开启；MoviePilot 通知渠道需开启“插件”消息类型。如果填写了「接收注册通知的公众号 OpenID」，还需配置 AppID/AppSecret 且该 OpenID 在 48 小时内与公众号互动过；超出窗口时可向公众号发送「结果」查看最近一次通知。也可以在 Wizarr 自带的「Settings → Notifications」里配置 User Joined 通知代理作为双重保险。
