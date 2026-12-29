# Emby 门户（Native Shell 前端）

使用 [Native Shell](https://nsh.dev) 的 TSX 编写的 Emby 用户门户，打包为静态 Web（H5），供已注册 Emby 的微信公众号用户查看 MoviePilot 订阅、浏览 Emby 媒体库、搜索并添加订阅。

## 页面

- **登录**：输入公众号发送 `/绑定` 获取的 6 位一次性绑定码；登录态保存在本地存储，Token 只存储于服务端。
- **订阅**：展示 MoviePilot 当前订阅、海报、年份、类型、季数、评分、缺集进度与简介，支持下拉/按钮刷新。
- **媒体库**：选择 Emby 服务器与媒体库（含最近入库），搜索 Emby 媒体库资源，海报网格展示；海报由插件图片代理统一转发。
- **搜索**：搜索影视（TMDB/豆瓣），电视剧可选择季数后添加 MoviePilot 订阅，并显示结果反馈。
- **我的**：展示已关联的 Emby 用户，说明重新登录方式，支持退出登录。

## 开发

需要本机安装 `nsh` CLI（当前使用 `nsh 0.10.1`）：

```sh
nsh check        # TypeScript 类型检查
nsh test         # Headless 交互测试（stub 后端接口）
nsh package --target web --run   # 本地预览打包后的静态站
```

接口地址通过 `UrlScheme.url()` 取当前页面源，再拼接同源路径：

```text
/api/v1/plugin/WechatSubscribe/portal/api/...
```

在 headless 测试中 `UrlScheme.url()` 为 `null`，回退到 `http://localhost`，便于用 `network` stub 拦截。

## 打包

```sh
nsh package --target web
```

产物在 `.nsh/out/Emby 门户/`，包含预压缩的 `.br` / `.gz` 文件。将该目录部署到与 MoviePilot 同域的静态路径（例如 `https://mp.aberrrrrrr.space/portal/`）即可；前端不要求固定 `web.base`，可从任意目录加载，因为使用的是相对资源地址。

Nginx 部署示例见插件说明 `plugins.v3/wechatsubscribe/README.md` 的「Emby 门户（Native Shell H5）」章节。

## 说明

- 这是 Native Shell 的 **Web 目标**，不是社区实验性的 `nsh-platform-miniprogram`（后者仅支持 Rust 且为演示项目，不支持 TSX）。
- 首期只做浏览、搜索与订阅，不包含网页播放器；播放仍跳转 Emby 客户端或返回 Emby 网页。
- 前端不保存 Emby 密码或 MoviePilot Token；门户登录依赖公众号 `/绑定` 绑定码和插件后端会话。
