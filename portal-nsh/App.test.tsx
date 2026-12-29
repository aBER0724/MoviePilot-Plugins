import { expect, open, test } from "nsh/test";

const API = "http://localhost/api/v1/plugin/WechatSubscribe/portal";

const user = { username: "alice", server: "Emby" };

function json(body: unknown, status = 200) {
  return { status, body };
}

test("logs in with a bind code and browses the portal", async () => {
  const app = await open("./App.tsx", {
    network: {
      [`POST ${API}/api/login`]: (request) => {
        const payload = JSON.parse(request.body ?? "{}") as { code?: string };
        if (payload.code === "123456") {
          return json({
            success: true,
            data: { token: "tok-1", user },
            message: "",
          });
        }
        return json(
          {
            success: false,
            data: null,
            message: "绑定码无效或已过期",
          },
          401,
        );
      },
      [`GET ${API}/api/subscriptions?page=1&count=100`]: json({
        success: true,
        data: {
          items: [
            {
              id: 1,
              name: "三体",
              year: "2023",
              type: "电视剧",
              season: 1,
              poster: null,
              backdrop: null,
              vote: 8.7,
              description: "地球往事",
              state: "订阅中",
              last_update: "2026-12-30",
              date: "2026-12-30",
              total_episode: 30,
              lack_episode: 2,
              media_source: "themoviedb",
              media_id: "100",
            },
          ],
          total: 1,
          page: 1,
          count: 100,
        },
        message: "",
      }),
      [`GET ${API}/api/emby/libraries`]: json({
        success: true,
        data: {
          servers: [
            {
              name: "Emby",
              type: "emby",
              libraries: [
                {
                  server: "Emby",
                  id: "lib-1",
                  item_id: "lib-1",
                  name: "电影",
                  type: "电影",
                  item_count: 12,
                  image: null,
                },
              ],
            },
          ],
        },
        message: "",
      }),
      [`GET ${API}/api/emby/latest?count=24&server=Emby`]: json({
        success: true,
        data: {
          items: [
            {
              item_id: "item-1",
              server: "Emby",
              title: "沙丘 2",
              year: "2024",
              type: "电影",
              item_type: "Movie",
              image: null,
              subtitle: "",
            },
          ],
        },
        message: "",
      }),
      [`POST ${API}/api/media/search`]: json({
        success: true,
        data: {
          items: [
            {
              title: "三体",
              year: "2023",
              type: "电视剧",
              media_source: "themoviedb",
              media_id: "100",
              number_of_seasons: 2,
              poster: null,
              backdrop: null,
              overview: "科幻剧集",
              vote: 8.7,
            },
          ],
          keyword: "三体",
        },
        message: "",
      }),
      [`POST ${API}/api/media/subscribe`]: json({
        success: true,
        data: { added: true, exists: false, message: "已添加订阅：三体 第 1 季" },
        message: "",
      }),
      [`POST ${API}/api/logout`]: json({
        success: true,
        data: { logged_out: true },
        message: "",
      }),
    },
  });

  expect(app.shows("使用绑定码登录")).toBe(true);
  await app.type("id:login-code", "123456");
  await app.press("text:登录");
  await app.waitFor("text:我的订阅");
  expect(app.shows("三体")).toBe(true);
  expect(app.shows("共 1 部订阅")).toBe(true);

  await app.press("text:媒体库");
  await app.waitFor("text:最近入库");
  expect(app.shows("沙丘 2")).toBe(true);
  expect(app.shows("电影 · 12")).toBe(true);

  await app.press("text:搜索 >> nth=1");
  await app.waitFor("text:搜索订阅");
  await app.type("id:search-query", "三体");
  await app.press("text:搜索 >> nth=0");
  await app.waitFor("text:订阅第 1 季");
  expect(app.shows("三体")).toBe(true);
  await app.press("text:订阅第 1 季");
  await app.waitFor("text:已添加订阅：三体 第 1 季");

  await app.press("text:我的");
  await app.waitFor("text:alice");
  await app.press("text:退出登录");
  await app.waitFor("text:使用绑定码登录");
});
