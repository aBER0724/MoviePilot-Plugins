const fs = require('fs')
const zlib = require('zlib')
const path = require('path')
const assert = require('assert')

const project = process.argv[2] ? path.resolve(process.argv[2]) : path.join(__dirname, '..', 'dist')
const rt = require(path.join(project, 'nsh/nsh-mp.js'))
const wasm = zlib.brotliDecompressSync(fs.readFileSync(path.join(project, 'nsh/app.wasm.br')))
let storage = {}
let requests = []
let errors = []
let logs = []
let copiedLinks = []
let toasts = []
let navBarColors = []

let user = {
  username: 'aBER',
  server: '家里 Emby',
  emby_bound: true,
  emby_source: 'wizarr',
  can_unbind_emby: true,
  avatar: null,
  emby_servers: ['家里 Emby', '备用 Emby'],
  is_admin: false,
}
let adminMockUsers = [
  { id: 'emby-admin-1', username: 'AberEmby', server: '备用 Emby', is_admin: true, is_disabled: false, last_activity: '2026-04-17T08:30:00Z', portal_linked: true, wechat_linked: true, openid: 'openid-admin', source: 'manual', is_self: true },
  { id: 'emby-user-2', username: 'alice_member', server: '备用 Emby', is_admin: false, is_disabled: false, last_activity: '2026-04-17T09:15:00Z', portal_linked: true, wechat_linked: true, openid: 'mini:alice', source: 'emby_register', is_self: false },
  { id: 'emby-user-3', username: 'bob_guest', server: '备用 Emby', is_admin: false, is_disabled: false, last_activity: '', portal_linked: false, wechat_linked: false, openid: '', source: '', is_self: false },
]
let adminMockInvites = [
  { code: 'ADMINUSED1', status: 'used', source: 'generated', created_at: 1713300000, used_at: 1713301000, used_by: 'alice_member', server: '备用 Emby' },
  { code: 'ADMINFREE1', status: 'unused', source: 'generated', created_at: 1713302000, used_at: 0, used_by: '', server: '' },
]
let adminInviteSeq = 1
// Pre-seed seen history watermark = 500 so newer history items (501, 502) trigger unseen new-arrival badge/banner
storage.__nsh_app_storage__ = JSON.stringify({ emby_portal_subs_history_seen: '500' })
const allHistorySubs = [
  { id: 502, name: '星际穿越', year: '2014', type: '电影', season: null, poster: 'https://example.com/interstellar.jpg', backdrop: null, vote: 9.4, description: '穿越虫洞寻找新家园', state: 'C', last_update: '', date: '2026-12-31 18:20', total_episode: null, lack_episode: 0, media_source: 'tmdb', media_id: '157336', my_subscribed: true },
  { id: 501, name: '漫长的季节', year: '2023', type: '电视剧', season: 1, poster: 'https://example.com/season.jpg', backdrop: null, vote: 9.4, description: '桦林往事', state: 'C', last_update: '', date: '2026-12-30 10:00', total_episode: 12, lack_episode: 0, media_source: 'tmdb', media_id: '224739', my_subscribed: true },
  ...Array.from({ length: 20 }, (_, i) => ({
    id: 499 - i,
    name: `已入库旧片 ${i + 1}`,
    year: '2025',
    type: '电影',
    season: null,
    poster: null,
    backdrop: null,
    vote: 7.9,
    description: '',
    state: 'C',
    last_update: '',
    date: '2026-12-01 08:00',
    total_episode: null,
    lack_episode: 0,
    media_source: 'tmdb',
    media_id: String(7000 + i),
    my_subscribed: true,
  })),
]
const siteOnlyHistorySub = {
  id: 600, name: '他人入库大片', year: '2026', type: '电影', season: null, poster: null, backdrop: null, vote: 8.5, description: '自动榜单入库', state: 'C', last_update: '', date: '2027-01-01 09:00', total_episode: null, lack_episode: 0, media_source: 'tmdb', media_id: '600900', my_subscribed: false,
}
const allSubs = [
  { id: 1, name: '三体', year: '2023', type: '电视剧', season: 2, poster: null, backdrop: null, vote: 8.7, description: '科幻剧集', state: 'R', last_update: '2026-12-30 12:00', date: '2026-01-01', total_episode: 30, lack_episode: 5, media_source: 'tmdb', media_id: '1', my_subscribed: true },
  { id: 2, name: '沙丘2', year: '2024', type: '电影', season: null, poster: 'https://example.com/p.jpg', backdrop: null, vote: 8.1, description: '', state: 'N', last_update: '', date: '2026-02-02', total_episode: null, lack_episode: null, media_source: 'tmdb', media_id: '2', my_subscribed: true },
  ...Array.from({ length: 20 }, (_, i) => ({
    id: 100 + i,
    name: `追更剧集 ${i + 3}`,
    year: '2025',
    type: '电视剧',
    season: 1,
    poster: null,
    backdrop: null,
    vote: 8.0,
    description: '分页订阅测试项',
    state: 'R',
    last_update: '2026-03-01',
    date: '2026-03-01',
    total_episode: 12,
    lack_episode: 2,
    media_source: 'tmdb',
    media_id: String(100 + i),
    my_subscribed: true,
  })),
]
const siteOnlySub = {
  id: 901, name: '全站榜单剧', year: '2026', type: '电影', season: null, poster: null, backdrop: null, vote: 8.8, description: '自动榜单订阅', state: 'R', last_update: '2026-04-01', date: '2026-04-01', total_episode: null, lack_episode: null, media_source: 'tmdb', media_id: '901', my_subscribed: false,
}

const wdLabels = ['周一', '周二', '周三', '周四', '周五', '周六', '周日']
const wdShorts = ['一', '二', '三', '四', '五', '六', '日']
function buildMockMonthCalendar(year, monthNum, firstWeekday, daysInMonth, todayDate, itemsByDay) {
  const ym = `${year}-${String(monthNum).padStart(2, '0')}`
  const monthDays = Array.from({ length: daysInMonth }, (_, idx) => {
    const dayNum = idx + 1
    const wd = ((firstWeekday - 1 + idx) % 7) + 1
    const dd = String(dayNum).padStart(2, '0')
    const mm = String(monthNum).padStart(2, '0')
    const date = `${ym}-${dd}`
    return {
      weekday: wd,
      label: wdLabels[wd - 1],
      short_label: wdShorts[wd - 1],
      date,
      short_date: `${mm}-${dd}`,
      day_num: dayNum,
      is_today: date === todayDate,
      items: itemsByDay[dayNum] || [],
    }
  })
  const weekDays = monthDays.slice(12, 19)
  return {
    today_weekday: 5,
    today_date: todayDate,
    month: ym,
    month_label: `${year}年${monthNum}月`,
    year,
    month_num: monthNum,
    first_weekday: firstWeekday,
    days_in_month: daysInMonth,
    days: weekDays,
    month_days: monthDays,
  }
}

const calendarByMonth = {
  '2026-02': buildMockMonthCalendar(2026, 2, 7, 28, '2026-04-17', {
    25: [
      { title: '二月经典', year: '2026', type: '电影', media_source: 'themoviedb', media_id: '200101', number_of_seasons: null, poster: 'https://example.com/feb.jpg', backdrop: null, overview: '二月佳作。', vote: 8.3, release_date: '2026-02-25', episode_label: '' },
    ],
  }),
  '2026-03': buildMockMonthCalendar(2026, 3, 7, 31, '2026-04-17', {
    30: [
      { title: '三月旧番', year: '2026', type: '电视剧', media_source: 'themoviedb', media_id: '300101', number_of_seasons: 1, poster: 'https://example.com/mar.jpg', backdrop: null, overview: '三月完结热剧。', vote: 8.6, release_date: '2026-03-30', episode_label: 'S1E12' },
    ],
  }),
  '2026-04': buildMockMonthCalendar(2026, 4, 3, 30, '2026-04-17', {
    17: [
      { title: '葬送的芙莉莲', year: '2023', type: '电视剧', media_source: 'themoviedb', media_id: '209867', number_of_seasons: 2, poster: 'https://example.com/frieren.jpg', backdrop: null, overview: '勇者一行人的旅途余韵。', vote: 8.9, release_date: '2026-04-17', episode_label: 'S1E08', my_subscribed: true },
    ],
    18: [
      { title: '鬼灭之刃', year: '2024', type: '电视剧', media_source: 'themoviedb', media_id: '85937', number_of_seasons: 4, poster: 'https://example.com/ds.jpg', backdrop: null, overview: '斩鬼之路。', vote: 8.7, release_date: '2026-04-18', episode_label: 'S4E03-E04' },
      { title: '药屋少女的呢喃', year: '2025', type: '电视剧', media_source: 'themoviedb', media_id: '211089', number_of_seasons: 2, poster: 'https://example.com/apothecary.jpg', backdrop: null, overview: '后宫解谜日常。', vote: 8.8, release_date: '2026-04-18', episode_label: 'S2E14' },
      { title: '迷宫饭', year: '2024', type: '电视剧', media_source: 'themoviedb', media_id: '207764', number_of_seasons: 1, poster: 'https://example.com/dungeon.jpg', backdrop: null, overview: '地下城美食冒险。', vote: 8.5, release_date: '2026-04-18', episode_label: 'S1E16' },
      { title: '怪兽8号', year: '2024', type: '电视剧', media_source: 'themoviedb', media_id: '207468', number_of_seasons: 2, poster: 'https://example.com/kaiju.jpg', backdrop: null, overview: '防卫队热血战斗。', vote: 8.4, release_date: '2026-04-18', episode_label: 'S2E02' },
      { title: '胆大党', year: '2025', type: '电视剧', media_source: 'themoviedb', media_id: '240411', number_of_seasons: 2, poster: 'https://example.com/dandadan.jpg', backdrop: null, overview: '超自然青春冒险。', vote: 8.6, release_date: '2026-04-18', episode_label: 'S2E05' },
    ],
  }),
  '2026-05': buildMockMonthCalendar(2026, 5, 5, 31, '2026-04-17', {
    2: [
      { title: '五月新番', year: '2026', type: '电视剧', media_source: 'themoviedb', media_id: '500101', number_of_seasons: 1, poster: 'https://example.com/may.jpg', backdrop: null, overview: '五月首播新剧。', vote: 8.5, release_date: '2026-05-02', episode_label: 'S1E01' },
    ],
  }),
}

const trendingByCategory = {
  all: {
    1: [
      { title: '三体', year: '2023', type: '电视剧', media_source: 'tmdb', media_id: '1', number_of_seasons: 2, poster: 'https://example.com/santi.jpg', backdrop: null, overview: '科幻剧集', vote: 8.7, release_date: '2023-01-15' },
      { title: '奥本海默', year: '2023', type: '电影', media_source: 'tmdb', media_id: '872585', number_of_seasons: null, poster: 'https://example.com/opp.jpg', backdrop: null, overview: '传记电影', vote: 8.8, release_date: '2023-07-21' },
    ],
    2: [
      { title: '银翼杀手2049', year: '2017', type: '电影', media_source: 'tmdb', media_id: '335984', number_of_seasons: null, poster: 'https://example.com/br2049.jpg', backdrop: null, overview: '赛博朋克经典', vote: 8.5, release_date: '2017-10-06' },
    ],
  },
  movie: {
    1: [
      { title: '星际穿越', year: '2014', type: '电影', media_source: 'tmdb', media_id: '157336', number_of_seasons: null, poster: 'https://example.com/inter.jpg', backdrop: null, overview: '科幻电影', vote: 9.4, release_date: '2014-11-07' },
    ],
    2: [
      { title: '盗梦空间', year: '2010', type: '电影', media_source: 'tmdb', media_id: '27205', number_of_seasons: null, poster: 'https://example.com/inc.jpg', backdrop: null, overview: '梦境潜行', vote: 9.3, release_date: '2010-07-16' },
    ],
  },
  tv: {
    1: [
      { title: '繁花', year: '2023', type: '电视剧', media_source: 'tmdb', media_id: '999', number_of_seasons: 1, poster: 'https://example.com/blossoms.jpg', backdrop: null, overview: '上海往事', vote: 8.7, release_date: '2023-12-27' },
    ],
  },
  showing: {
    1: [
      { title: '哪吒2', year: '2025', type: '电影', media_source: 'douban', media_id: '34780991', number_of_seasons: null, poster: 'https://example.com/nz2.jpg', backdrop: null, overview: '热映动画', vote: 8.6, release_date: '2025-01-29' },
    ],
  },
}

const servers = {
  servers: [{
    name: '家里 Emby', type: 'emby', libraries: [
      { server: '家里 Emby', id: 'lib-tv', item_id: '2', name: '电视剧', type: 'tvshows', item_count: 34, image: null },
      { server: '家里 Emby', id: 'lib-movie', item_id: '1', name: '电影', type: 'movies', item_count: 12, image: null },
      { server: '家里 Emby', id: 'lib-var', item_id: '3', name: '综艺', type: 'tvshows', item_count: 8, image: null },
      { server: '家里 Emby', id: 'lib-box', item_id: '4', name: '合集', type: 'boxsets', item_count: 6, image: null },
      { server: '家里 Emby', id: 'lib-anime', item_id: '5', name: 'アニメ', type: 'tvshows', item_count: 42, image: null },
      { server: '家里 Emby', id: 'lib-doc', item_id: '6', name: '纪录片', type: 'tvshows', item_count: 15, image: null },
    ],
  }],
}
function embyItems(prefix, count = 6, offset = 0) {
  return Array.from({ length: count }, (_, idx) => {
    const i = offset + idx
    return {
      item_id: `${prefix}-${i}`, server: '家里 Emby', title: `${prefix} ${i + 1}`, year: '2024',
      type: 'Movie', item_type: 'Movie', image: idx === 0 ? 'https://example.com/emby0.jpg' : null, backdrop: null, overview: '简介内容',
      subtitle: i === 0 ? '第 1 季 · 第 2 集' : '', rating: 7.5, played: false, played_percentage: i === 0 ? 45.2 : 0,
      season_number: i === 0 ? 1 : null, episode_number: i === 0 ? 2 : null, percent: null,
    }
  })
}
const candidates = [
  { title: '三体', year: '2023', type: '电视剧', media_source: 'tmdb', media_id: '1', number_of_seasons: 2, poster: null, backdrop: null, overview: '科幻剧集', vote: 8.7, release_date: '2023-01-15', subscribed: true, my_subscribed: true },
  { title: '全站榜单剧', year: '2026', type: '电影', media_source: 'tmdb', media_id: '901', number_of_seasons: null, poster: null, backdrop: null, overview: '自动榜单已在全站追更', vote: 8.8, release_date: '2026-04-01', subscribed: true, my_subscribed: false },
  { title: '沙丘', year: '2021', type: '电影', media_source: 'tmdb', media_id: '222', number_of_seasons: null, poster: null, backdrop: null, overview: '沙丘简介', vote: 8.0, release_date: '2021-10-22', subscribed: false, my_subscribed: false },
]
let subscribed = []

function respond(opts, status, envelope, delayMs = 5) {
  const body = JSON.stringify(envelope)
  setTimeout(() => opts.success({ statusCode: status, header: { 'content-type': 'application/json' }, data: body }), delayMs)
}
function authOk(opts) {
  const headers = opts.header || {}
  const auth = headers.Authorization || headers.authorization || ''
  return auth === 'Bearer tok123'
}
let wxCalls = 0
let linked = false
let loginFails = false
const unusedInvites = new Set(['ONEUSEME1', 'ONEUSELOG1'])
global.wx = {
  login(opts) {
    const code = `wx-temp-${++wxCalls}`
    setImmediate(() => loginFails ? opts.fail({ errMsg: 'login:fail' }) : opts.success({ code }))
  },
  getStorageSync(key) { return storage[key] },
  setStorageSync(key, val) { storage[key] = val },
  setClipboardData(opts) {
    copiedLinks.push(opts.data)
    if (opts && typeof opts.success === 'function') opts.success({})
  },
  showToast(opts) {
    toasts.push(opts && opts.title ? opts.title : '')
  },
  setNavigationBarColor(opts) {
    navBarColors.push(opts)
    if (opts && typeof opts.success === 'function') opts.success({})
  },
  request(opts) {
    const url = new URL(opts.url)
    const p = url.pathname.replace('/api/v1/plugin/WechatSubscribe/portal', '')
    requests.push({ method: opts.method, path: p, url: opts.url, body: opts.data, auth: (opts.header || {}).Authorization })
    let payload = null
    try { payload = opts.data ? JSON.parse(opts.data) : null } catch {}
    if (p === '/api/wechat/login') {
      assert.strictEqual(opts.method, 'POST')
      assert.strictEqual(payload.js_code, `wx-temp-${wxCalls}`)
      assert(!authOk(opts))
      if (payload.code === '123456') linked = true
      if (!linked) return respond(opts, 403, { success: false, message: '请先输入公众号绑定码' })
      return respond(opts, 200, { success: true, data: { token: 'tok123', user: { ...user, wechat_linked: true } } })
    }
    if (p === '/api/emby/register') {
      assert.strictEqual(opts.method, 'POST')
      assert.strictEqual(payload.js_code, `wx-temp-${wxCalls}`, '登录页直连注册必须自动注入 wx.login 临时码')
      assert(!authOk(opts))
      const code = String((payload && payload.invite_code) || '').trim().toUpperCase()
      if (!unusedInvites.has(code)) {
        return respond(opts, 403, { success: false, data: null, message: '邀请码无效或已被使用' })
      }
      unusedInvites.delete(code)
      linked = true
      user = {
        username: payload.username,
        server: '家里 Emby',
        emby_bound: true,
        emby_source: 'emby_register',
        can_unbind_emby: false,
        avatar: null,
        emby_servers: ['家里 Emby', '备用 Emby'],
        emby_url: 'https://emby.example.com',
      }
      return respond(opts, 200, {
        success: true,
        data: { token: 'tok123', user: { ...user, wechat_linked: true }, emby_url: 'https://emby.example.com' },
        message: `Emby 账号 ${payload.username} 注册成功`,
      })
    }
    if (p === '/api/login' && opts.method === 'POST') {
      if (payload && payload.code === '123456') return respond(opts, 200, { success: true, data: { token: 'tok123', user }, message: 'ok' })
      return respond(opts, 401, { success: false, data: null, message: '绑定码无效或已过期' })
    }
    if (!authOk(opts)) return respond(opts, 401, { success: false, data: null, message: '登录已失效，请重新绑定' })
    if (p === '/api/wechat/unlink') {
      linked = false
      return respond(opts, 200, { success: true, data: { unlinked: true } })
    }
    if (p === '/api/me') {
      if (url.searchParams.get('refresh') === '1' && user.emby_bound) {
        user = { ...user, avatar: 'https://example.com/emby-avatar-v2.jpg' }
      }
      return respond(opts, 200, { success: true, data: { ...user, wechat_linked: linked }, message: 'ok' })
    }
    if (p === '/api/me/emby/bind') {
      if (payload && payload.username === 'aber_new' && payload.password === 'goodpass') {
        user = {
          username: 'AberEmby',
          server: payload.server || '家里 Emby',
          emby_bound: true,
          emby_source: 'manual',
          can_unbind_emby: true,
          avatar: 'https://example.com/emby-avatar.jpg',
          emby_servers: ['家里 Emby', '备用 Emby'],
          is_admin: true,
        }
        return respond(opts, 200, { success: true, data: { ...user, wechat_linked: linked }, message: '已绑定 Emby 账号 AberEmby' })
      }
      return respond(opts, 422, { success: false, data: null, message: 'Emby 用户名或密码错误，请检查后重试' })
    }
    if (p === '/api/me/emby/register') {
      assert.strictEqual(opts.method, 'POST')
      const code = String((payload && payload.invite_code) || '').trim().toUpperCase()
      if (!unusedInvites.has(code)) {
        return respond(opts, 403, { success: false, data: null, message: '邀请码无效或已被使用' })
      }
      unusedInvites.delete(code)
      user = {
        username: payload.username,
        server: '家里 Emby',
        emby_bound: true,
        emby_source: 'emby_register',
        can_unbind_emby: true,
        avatar: null,
        emby_servers: ['家里 Emby', '备用 Emby'],
        emby_url: 'https://emby.example.com',
      }
      return respond(opts, 200, {
        success: true,
        data: { user: { ...user, wechat_linked: linked }, emby_url: 'https://emby.example.com' },
        message: `Emby 账号 ${payload.username} 注册成功`,
      })
    }
    if (p === '/api/me/emby/unbind') {
      user = {
        username: '已授权用户',
        server: '',
        emby_bound: false,
        emby_source: '',
        can_unbind_emby: false,
        avatar: null,
        emby_servers: ['家里 Emby', '备用 Emby'],
        is_admin: false,
      }
      return respond(opts, 200, { success: true, data: { ...user, wechat_linked: linked }, message: '已解除 Emby 账号绑定' })
    }
    if (p === '/api/admin/users') {
      const active = adminMockUsers.filter(u => !u.is_disabled).length
      const disabled = adminMockUsers.filter(u => u.is_disabled).length
      const adminCount = adminMockUsers.filter(u => u.is_admin).length
      const linkedCount = adminMockUsers.filter(u => u.portal_linked || u.wechat_linked).length
      return respond(opts, 200, {
        success: true,
        data: {
          server: '备用 Emby',
          servers: ['家里 Emby', '备用 Emby'],
          stats: { total: adminMockUsers.length, active, disabled, admin: adminCount, linked: linkedCount },
          items: adminMockUsers,
        },
        message: 'ok',
      })
    }
    if (p === '/api/admin/users/toggle') {
      assert.strictEqual(opts.method, 'POST')
      const target = adminMockUsers.find(u => u.id === payload.user_id)
      assert(target && !target.is_admin && !target.is_self, '不能操作管理员')
      target.is_disabled = !!payload.disabled
      return respond(opts, 200, { success: true, data: { id: target.id, username: target.username, is_disabled: target.is_disabled }, message: 'ok' })
    }
    if (p === '/api/admin/users/password') {
      assert.strictEqual(opts.method, 'POST')
      assert(payload && payload.password && payload.password.length >= 6, '密码长度校验')
      const target = adminMockUsers.find(u => u.id === payload.user_id)
      assert(target && !target.is_admin && !target.is_self, '不能改密管理员')
      return respond(opts, 200, { success: true, data: { id: target.id, username: target.username, reset: true }, message: 'ok' })
    }
    if (p === '/api/admin/users/unlink') {
      assert.strictEqual(opts.method, 'POST')
      const target = adminMockUsers.find(u => u.id === payload.user_id)
      assert(target && !target.is_self, '不能踢下线自己')
      target.wechat_linked = false
      return respond(opts, 200, { success: true, data: { unlinked: true, sessions_revoked: 1 }, message: 'ok' })
    }
    if (p === '/api/admin/users/bind') {
      assert.strictEqual(opts.method, 'POST')
      const target = adminMockUsers.find(u => u.id === payload.user_id)
      assert(target && !target.is_admin && !target.is_self, '不能绑定管理员')
      if (payload.clear) {
        target.portal_linked = false
        target.wechat_linked = false
        target.openid = ''
        target.source = ''
        return respond(opts, 200, {
          success: true,
          data: { bound: false, cleared: true, user_id: target.id, username: target.username, server: target.server, openid: '', wechat_linked: false, migrated_wechat: false },
          message: 'ok',
        })
      }
      target.portal_linked = true
      target.openid = String(payload.openid || '')
      target.source = 'admin_bind'
      return respond(opts, 200, {
        success: true,
        data: { bound: true, cleared: false, user_id: target.id, username: target.username, server: target.server, openid: target.openid, wechat_linked: target.wechat_linked, migrated_wechat: false },
        message: 'ok',
      })
    }
    if (p === '/api/admin/users/delete') {
      assert.strictEqual(opts.method, 'POST')
      const idx = adminMockUsers.findIndex(u => u.id === payload.user_id)
      assert(idx >= 0 && !adminMockUsers[idx].is_admin && !adminMockUsers[idx].is_self, '不能删除管理员')
      const [removed] = adminMockUsers.splice(idx, 1)
      return respond(opts, 200, { success: true, data: { id: removed.id, username: removed.username, deleted: true }, message: 'ok' })
    }
    if (p === '/api/admin/invites') {
      const unused = adminMockInvites.filter(i => i.status === 'unused').length
      const used = adminMockInvites.filter(i => i.status !== 'unused').length
      return respond(opts, 200, {
        success: true,
        data: {
          stats: { total: adminMockInvites.length, unused, used },
          items: adminMockInvites,
        },
        message: 'ok',
      })
    }
    if (p === '/api/admin/invites/create') {
      assert.strictEqual(opts.method, 'POST')
      const count = Math.max(1, Number((payload && payload.count) || 1))
      const created = []
      for (let i = 0; i < count; i++) {
        const code = `NEWCODE${adminInviteSeq++}`
        adminMockInvites.unshift({ code, status: 'unused', source: 'generated', created_at: 1713305000 + adminInviteSeq, used_at: 0, used_by: '', server: '' })
        created.push(code)
      }
      return respond(opts, 200, { success: true, data: { codes: created, count: created.length }, message: 'ok' })
    }
    if (p === '/api/admin/invites/delete') {
      assert.strictEqual(opts.method, 'POST')
      if (payload && payload.clear_used) {
        const before = adminMockInvites.length
        adminMockInvites = adminMockInvites.filter(i => i.status === 'unused')
        return respond(opts, 200, { success: true, data: { removed: before - adminMockInvites.length }, message: 'ok' })
      }
      const code = String((payload && payload.code) || '').trim().toUpperCase()
      adminMockInvites = adminMockInvites.filter(i => i.code !== code)
      return respond(opts, 200, { success: true, data: { code }, message: 'ok' })
    }
    if (p === '/api/subscriptions/history') {
      const pageNum = Number(url.searchParams.get('page') || '1')
      const countNum = Number(url.searchParams.get('count') || '20')
      const scope = url.searchParams.get('scope') || 'mine'
      const pool = scope === 'all' ? [siteOnlyHistorySub, ...allHistorySubs] : allHistorySubs
      const start = (pageNum - 1) * countNum
      const slice = pool.slice(start, start + countNum)
      return respond(opts, 200, { success: true, data: { items: slice, total: pool.length, page: pageNum, count: countNum, scope }, message: 'ok' })
    }
    if (p === '/api/subscriptions') {
      const pageNum = Number(url.searchParams.get('page') || '1')
      const countNum = Number(url.searchParams.get('count') || '20')
      const scope = url.searchParams.get('scope') || 'mine'
      const pool = scope === 'all' ? [siteOnlySub, ...allSubs] : allSubs
      const start = (pageNum - 1) * countNum
      const slice = pool.slice(start, start + countNum)
      return respond(opts, 200, { success: true, data: { items: slice, total: pool.length, page: pageNum, count: countNum, scope }, message: 'ok' })
    }
    if (p === '/api/media/calendar') {
      const reqMonth = url.searchParams.get('month') || '2026-04'
      const data = calendarByMonth[reqMonth] || calendarByMonth['2026-04']
      const delayMs = reqMonth === '2026-02' ? 60 : 5
      return respond(opts, 200, { success: true, data, message: 'ok' }, delayMs)
    }
    if (p === '/api/media/detail') {
      const rawTitle = url.searchParams.get('title') || '未知影片'
      const mediaType = url.searchParams.get('type') || '电视剧'
      const mediaId = url.searchParams.get('media_id') || '209867'
      const mediaSource = url.searchParams.get('media_source') || 'themoviedb'
      const reqSeason = Number(url.searchParams.get('season') || '1') || 1
      const title = mediaId === '335984' ? '银翼杀手2049（中文译名）' : rawTitle
      return respond(opts, 200, {
        success: true,
        data: {
          title,
          original_title: title === '葬送的芙莉莲' ? '葬送のフリーレン' : '',
          year: url.searchParams.get('year') || '2024',
          type: mediaType,
          media_source: mediaSource,
          media_id: mediaId,
          tmdb_id: Number(mediaId) || 209867,
          imdb_id: 'tt22248376',
          douban_id: '35295405',
          poster: 'https://example.com/detail.jpg',
          backdrop: 'https://example.com/backdrop.jpg',
          vote: 8.9,
          vote_count: 1580,
          overview: `${title} 的完整详情介绍，包含丰富背景与剧情脉络，讲述了主角在漫长旅程中与同伴相遇、理解时间与记忆意义的温柔故事，并在不断的冒险中逐渐揭开世界的真相与羁绊，最终在跨越百年的旅途中重新体会到生命与陪伴的重量。`,
          release_date: '2024-09-29',
          runtime: mediaType === '电影' ? 128 : 24,
          status: mediaType === '电影' ? '已上映' : '连载中',
          tagline: '旅途的意义在于记住同行的人',
          original_language: 'ja',
          languages: ['日本語'],
          studios: ['Madhouse'],
          genres: ['动画', '奇幻', '冒险'],
          countries: ['JP'],
          actors: ['种崎敦美', '市之濑加那', '小林千晃'],
          directors: ['斋藤圭一郎'],
          in_library: true,
          subscribed: mediaId === '901' || mediaId === '1',
          subscribed: mediaId === '1' || mediaId === '901',
          my_subscribed: mediaId === '1' || (mediaId === '901' && Boolean(siteOnlySub.my_subscribed)),
          crew: [
            { name: '斋藤圭一郎', role: 'Director', kind: 'director', avatar: null },
            { name: '铃木智寻', role: 'Writer', kind: 'director', avatar: null },
          ],
          credits: [
            { name: '种崎敦美', role: '芙莉莲', kind: 'actor', avatar: 'https://example.com/va1.jpg' },
            { name: '市之濑加那', role: '菲伦', kind: 'actor', avatar: null },
            { name: '小林千晃', role: '休塔尔克', kind: 'actor', avatar: null },
          ],
          number_of_seasons: mediaType === '电影' ? null : 2,
          number_of_episodes: mediaType === '电影' ? null : 28,
          selected_season: mediaType === '电影' ? null : reqSeason,
          seasons: mediaType === '电影' ? [] : [
            { season_number: 1, name: '第 1 季', episode_count: 28, air_date: '2023-09-29', overview: '第一季简介', poster: null },
            { season_number: 2, name: '第 2 季', episode_count: 12, air_date: '2026-01-10', overview: '第二季简介', poster: null },
          ],
          episodes: mediaType === '电影' ? [] : Array.from({ length: 15 }, (_, idx) => ({
            episode_number: idx + 1,
            name: `S${reqSeason} 第 ${idx + 1} 集故事`,
            still: idx < 2 ? `https://example.com/ep${idx + 1}.jpg` : null,
            air_date: '2023-09-29',
            runtime: 24,
            overview: '',
            vote: 8.6,
          })),
        },
        message: 'ok',
      })
    }
    if (p === '/api/media/trending') {
      const cat = url.searchParams.get('category') || 'all'
      const pageNum = Number(url.searchParams.get('page') || '1')
      const bucket = trendingByCategory[cat] || trendingByCategory.all
      const items = bucket[pageNum] || []
      const hasMore = Boolean(bucket[pageNum + 1] && bucket[pageNum + 1].length > 0)
      return respond(opts, 200, { success: true, data: { category: cat, page: pageNum, items, total: items.length, has_more: hasMore, source: 'tmdb' }, message: 'ok' })
    }
    if (p === '/api/emby/libraries') return respond(opts, 200, { success: true, data: servers, message: 'ok' })
    if (p === '/api/emby/latest') {
      const countNum = Number(url.searchParams.get('count') || '24')
      const actual = Math.min(countNum, 30)
      return respond(opts, 200, { success: true, data: { items: embyItems('最近', actual, 0), keyword: null, count: countNum, has_more: actual < 30 }, message: 'ok' })
    }
    if (p === '/api/emby/items') {
      const start = Number(url.searchParams.get('start') || '0')
      const limit = Number(url.searchParams.get('limit') || '30')
      const total = 34
      const take = Math.max(0, Math.min(limit, total - start))
      const hasMore = start + take < total
      return respond(opts, 200, {
        success: true,
        data: {
          items: embyItems('剧集', take, start),
          total_count: total,
          has_more: hasMore,
          next_start_index: hasMore ? start + take : null,
          server: '家里 Emby',
          library_id: url.searchParams.get('library_id'),
        },
        message: 'ok',
      })
    }
    if (p === '/api/emby/search') return respond(opts, 200, { success: true, data: { items: embyItems('搜索', 6, 0), keyword: url.searchParams.get('keyword') }, message: 'ok' })
    if (p === '/api/media/search') return respond(opts, 200, { success: true, data: { items: candidates, keyword: payload.keyword }, message: 'ok' })
    if (p === '/api/media/subscribe') {
      subscribed.push(payload)
      if (payload && String(payload.media_id) === '901') {
        siteOnlySub.my_subscribed = true
        return respond(opts, 200, {
          success: true,
          data: {
            added: false,
            exists: true,
            my_added: true,
            already_mine: false,
            message: '已加入我的订阅（全站追更中）：全站榜单剧',
          },
          message: 'ok',
        })
      }
      return respond(opts, 200, {
        success: true,
        data: { added: true, exists: false, my_added: true, already_mine: false, message: '订阅已添加' },
        message: 'ok',
      })
    }
    if (p === '/api/media/unsubscribe') {
      if (payload && String(payload.media_id) === '901') {
        siteOnlySub.my_subscribed = false
        return respond(opts, 200, {
          success: true,
          data: {
            removed: true,
            subscribed: true,
            my_subscribed: false,
            message: '已移出我的订阅（全站追更保留）：全站榜单剧',
          },
          message: 'ok',
        })
      }
      return respond(opts, 200, {
        success: true,
        data: { removed: true, subscribed: true, my_subscribed: false, message: '已移出我的订阅（全站追更保留）' },
        message: 'ok',
      })
    }
    if (p === '/api/logout') return respond(opts, 200, { success: true, data: {}, message: 'ok' })
    return respond(opts, 404, { success: false, data: null, message: '未模拟的接口: ' + p })
  },
  createOffscreenCanvas() { return { getContext() { return { font: '', measureText(t) { return { width: String(t).length * 8 } } } } } },
}
function applyPath(obj, path, value) {
  const parts = path.replace(/\[(\d+)\]/g, '.$1').split('.')
  let target = obj
  for (let i = 0; i < parts.length - 1; i++) target = target[parts[i]]
  target[parts[parts.length - 1]] = value
}
let setDataLog = []
let page = {
  data: { root: { id: 1, c: [] }, ov: [] },
  setData(d) {
    setDataLog.push(d)
    for (const [k, v] of Object.entries(d)) {
      applyPath(this.data, k, v === undefined ? undefined : JSON.parse(JSON.stringify(v)))
    }
  },
}
const host = {
  instantiate: async (p, imports) => await WebAssembly.instantiate(wasm, imports),
  measure(font, text) { return String(text).length * 8 },
  device() { return { width: 390, height: 844, pixelRatio: 2, dark: false, os: 'ios' } },
  onThemeChange() { return () => {} },
  onResize() { return () => {} },
  now: () => Date.now(),
  setTimeout: (f, ms) => setTimeout(f, ms),
  clearTimeout: (t) => clearTimeout(t),
  navigateTo: async () => {}, navigateBack: async () => {}, setTitle: () => {},
  offscreenCanvas: () => ({ getContext() { return {} } }),
  error: (m) => { errors.push(String(m)); console.error('HOST ERROR', m) },
  log: (l, m) => { logs.push(String(m)); if (l <= 2) console.error('LOG', l, m) },
}
function sleep(ms) { return new Promise(r => setTimeout(r, ms)) }
function isHidden(node) {
  return !!(node && typeof node.s === 'string' && (node.s.includes('display:none') || node.s.includes('visibility:hidden')))
}
function nodeText(node) {
  if (!node || isHidden(node)) return ''
  let out = ''
  if (node.t && node.t.runs) out += node.t.runs.map(r => r[0]).join('')
  if (node.c) for (const child of node.c) out += nodeText(child)
  return out
}
function flatten(node, acc = []) {
  if (!node || isHidden(node)) return acc
  acc.push(node)
  if (node.c) for (const child of node.c) flatten(child, acc)
  return acc
}
function pageText() { return flatten(page.data.root).map(nodeText).join('\n') }
function pressables() {
  return flatten(page.data.root).filter(n => n.p).map(n => ({
    id: n.id,
    text: nodeText(n).trim(),
    x: (n.f || [0,0,0,0])[0],
    y: (n.f || [0,0,0,0])[1],
    w: (n.f || [0,0,0,0])[2],
    h: (n.f || [0,0,0,0])[3],
  }))
}
function findPressable(label, index = 0) {
  const matches = pressables().filter(n => n.text === label)
  assert(matches.length > index, `无法找到按钮「${label}」，当前按钮: ${JSON.stringify(pressables().filter(n => n.text).slice(0, 30))}`)
  return matches[index]
}
function findPressableContaining(substr, index = 0) {
  const matches = pressables().filter(n => n.text.includes(substr))
  assert(matches.length > index, `无法找到包含「${substr}」的按钮，当前按钮: ${JSON.stringify(pressables().filter(n => n.text).slice(0, 30))}`)
  return matches[index]
}
function assertSaneFrames(stage, { expectPoster = false } = {}) {
  const nodes = flatten(page.data.root)
  let posterImages = 0
  for (const n of nodes) {
    if (Array.isArray(n.f) && n.f.length === 4) {
      const [x, y, w, h] = n.f
      assert(Number.isFinite(w) && Number.isFinite(h), `${stage}: 非有限尺寸 ${JSON.stringify(n.f)}`)
      // Note: children inside a horizontal scroll rail may have x > 390, but their own width must be sane.
      assert(w <= 4000, `${stage}: 节点宽度异常 (${w}) kind=${n.k} id=${n.id} text=${nodeText(n).slice(0, 30)}`)
      assert(h <= 12000, `${stage}: 节点高度异常 (${h}) kind=${n.k} id=${n.id} text=${nodeText(n).slice(0, 30)}`)
      if (n.k === 'image' && n.im && n.im.src) {
        if (n.im.src.startsWith('/assets/icons/')) {
          assert(n.im.src.startsWith('/assets/icons/kb-'), `${stage}: 仅允许使用 Kubai Icons，发现旧图标 ${n.im.src}`)
          assert(w >= 10 && w <= 40 && h >= 10 && h <= 40, `${stage}: 图标尺寸异常 ${w}x${h} src=${n.im.src}`)
          assert(fs.existsSync(path.join(project, n.im.src)), `${stage}: 图标文件缺失 ${n.im.src}`)
        } else {
          assert(w >= 40 && w <= 420 && h >= 40 && h <= 420, `${stage}: 图片尺寸异常 ${w}x${h} src=${n.im.src}`)
          if (w >= 95) posterImages++
        }
      }
    }
    if (n.k === 'scroll' && Array.isArray(n.cs)) {
      const [cw, ch] = n.cs
      if (!n.h) {
        assert(cw <= 395, `${stage}: 纵向 scroll 横向内容宽度溢出 (${cw})`)
        assert(ch <= 12000, `${stage}: 纵向 scroll 高度异常 (${ch})`)
      } else {
        assert(ch <= 420, `${stage}: 横向 scroll 高度异常 (${ch})`)
      }
    }
  }
  const rendered = pageText()
  assert(
    !/[★☆×✕↗‹›🔎🎬📺📭🔥🍿🔌]/.test(rendered),
    `${stage}: 页面文本中不应包含 emoji 或 Unicode 伪图标字符`,
  )
  if (expectPoster) {
    assert(posterImages > 0, `${stage}: 未渲染合理尺寸的海报图片`)
  }
}
async function waitFor(fn, message, timeout = 1500) {
  const start = Date.now()
  while (Date.now() - start < timeout) {
    try { if (fn()) return } catch {}
    await sleep(20)
  }
  throw new Error('等待超时: ' + message + ' 当前页面文本: ' + pageText().slice(0, 600))
}
function findIconButton(src) {
  const buttons = flatten(page.data.root).filter(
    n => n.p && flatten(n).some(c => c.k === 'image' && c.im && c.im.src === src)
  )
  assert.strictEqual(buttons.length, 1, `当前页面应有且仅有 1 个图标按钮 (${src})，实际: ${buttons.length}`)
  const btn = buttons[0]
  const icon = (btn.c || []).find(c => c.k === 'image' && c.im && c.im.src === src)
  assert(icon, `图标按钮缺少直接子图像节点 (${src})`)
  if (typeof btn.s === 'string' && btn.s.includes('border:1px')) {
    assert.deepStrictEqual(btn.bo, [1, 1], `带 1px 边框的图标按钮应上报 border-origin 偏移 [1, 1]，实际: ${JSON.stringify(btn.bo)}`)
  }
  const [boX, boY] = btn.bo || [0, 0]
  const cssLeft = icon.f[0] - boX
  const cssTop = icon.f[1] - boY
  const outerLeft = boX + cssLeft
  const outerRight = btn.f[2] - (outerLeft + icon.f[2])
  const outerTop = boY + cssTop
  const outerBottom = btn.f[3] - (outerTop + icon.f[3])
  assert.strictEqual(outerLeft, outerRight, `图标水平未居中 (${src}): left=${outerLeft}, right=${outerRight}`)
  assert.strictEqual(outerTop, outerBottom, `图标垂直未居中 (${src}): top=${outerTop}, bottom=${outerBottom}`)
  return btn
}
function findSearchIconButton(darkMode = false) {
  const tone = darkMode ? 'dark' : 'light'
  findIconButton(`/assets/icons/kb-rotate-cw-line-${tone}.png`)
  return findIconButton(`/assets/icons/kb-search-line-${tone}.png`)
}
function findPressableWithIcon(src) {
  const buttons = flatten(page.data.root).filter(
    n => n.p && flatten(n).some(c => c.k === 'image' && c.im && c.im.src === src)
  )
  assert(buttons.length >= 1, `找不到包含图标 ${src} 的按钮`)
  return buttons[0]
}
async function press(label, index = 0) {
  const target = findPressable(label, index)
  app.event(target.id, 'onPress')
  await sleep(25)
}
async function pressContaining(substr, index = 0) {
  const target = findPressableContaining(substr, index)
  app.event(target.id, 'onPress')
  await sleep(25)
}
const app = { event: null, text: null, scroll: null }
function assertDockSliderAt(tabIndex, stage) {
  const pill = flatten(page.data.root).find(
    n => typeof n.s === 'string' && /transition-property:[^;]*transform/.test(n.s) && n.s.includes('translateX(')
  )
  assert(pill, `${stage}: 底部 Dock 缺少滑动 Liquid Glass 高亮胶囊 (transition-property:...transform + translateX)`)
  assert(
    pill.s.includes('cubic-bezier(0.22,1,0.36,1)'),
    `${stage}: 底部 Dock 滑块应使用 Kubai ease-out-strong 缓动曲线，实际: ${pill.s}`,
  )
  const m = pill.s.match(/translateX\((-?[\d.]+)(px|%)\)/)
  assert(m, `${stage}: 未解析到 translateX 值: ${pill.s}`)
  const val = Number(m[1])
  if (m[2] === '%') {
    assert(Math.abs(val - tabIndex * 100) <= 0.5, `${stage}: 预期 translateX(${tabIndex * 100}%), 实际 ${m[0]}`)
  } else {
    const expected = pill.f[2] * tabIndex
    assert(Math.abs(val - expected) <= 1.0, `${stage}: 预期 translateX(${expected}px), 实际 ${m[0]} (pill.f=${JSON.stringify(pill.f)})`)
  }
}
async function scrollNearBottom(stage) {
  const vscroll = flatten(page.data.root).find(
    n => n.k === 'scroll' && !n.h && n.sc === true && Array.isArray(n.cs) && Array.isArray(n.f) && n.cs[1] > n.f[3]
  )
  assert(vscroll, `${stage}: 未找到启用滚动监听 (sc=true) 且可滚动的纵向列表`)
  const targetY = Math.max(0, vscroll.cs[1] - vscroll.f[3] - 40)
  app.scroll(vscroll.id, 0, targetY)
  await sleep(30)
}

;(async () => {
  const running = await rt.start(page, host, path.join(project, 'nsh/app.wasm.br'))
  Object.assign(app, running)
  await waitFor(() => pageText().includes('使用绑定码登录'), '登录页')
  assert(pageText().includes('Emby 门户'))
  assert(flatten(page.data.root).some(n => typeof n.s === 'string' && n.s.includes('box-shadow:')), '登录页应渲染立体阴影与玻璃卡片样式')
  assert.strictEqual(wxCalls, 0)
  await press('微信一键登录')
  await waitFor(() => pageText().includes('请先输入公众号绑定码'), '未关联引导')
  const inputNode = flatten(page.data.root).find(n => n.k === 'input')
  assert(inputNode, '找不到绑定码输入框')
  app.text(inputNode.id, 'onChangeText', '123456')
  await sleep(30)
  await press('绑定微信并登录')

  // 1. Home: Broadcast Calendar (Month Grid + Timeline) + 4 horizontal category rails
  await waitFor(() => pageText().includes('放送日历') && pageText().includes('2026年4月') && pageText().includes('葬送的芙莉莲') && pageText().includes('S1E08'), '首页放送日历月历视图')
  await waitFor(() => pageText().includes('流行趋势') && pageText().includes('热门电影') && pageText().includes('热门剧集') && pageText().includes('正在热映'), '首页四个横向分类栏')
  await waitFor(() => pageText().includes('奥本海默') && pageText().includes('星际穿越') && pageText().includes('繁花') && pageText().includes('哪吒2'), '首页各栏海报数据')
  const horizontalScrolls = flatten(page.data.root).filter(n => n.k === 'scroll' && n.h === true)
  assert(horizontalScrolls.length >= 5, `首页应包含日历 + 4 个横向滚动栏，实际: ${horizontalScrolls.length}`)
  assert(!pressables().some(n => n.text === '搜索' && n.y > 700), '底部导航不应包含搜索 Tab')
  assert(
    !flatten(page.data.root).some(
      n => Array.isArray(n.f) && ((Math.abs(n.f[2] - 280) < 2 && Math.abs(n.f[3] - 280) < 2) || (Math.abs(n.f[2] - 304) < 2 && Math.abs(n.f[3] - 304) < 2)) && typeof n.s === 'string' && n.s.includes('pointer-events:none')
    ),
    '全局背景应使用纯色，不应再渲染装饰圆斑图形',
  )
  findSearchIconButton()
  assertDockSliderAt(0, 'home')
  assertSaneFrames('home-rails', { expectPoster: true })

  // Month Grid: test "我的订阅" filter pill toggles between all shows and only my_subscribed shows
  await press('我的订阅')
  await waitFor(
    () => pageText().includes('葬送的芙莉莲') && !pageText().includes('鬼灭之'),
    '开启「我的订阅」筛选后月历仅保留自己订阅的作品',
  )
  await press('18')
  await waitFor(
    () => pageText().includes('4月18日 · 周六') && pageText().includes('当天暂无我的订阅更新'),
    '开启「我的订阅」筛选后非本人订阅日期显示空状态',
  )
  await press('我的订阅')
  await waitFor(
    () => pageText().includes('4月18日 · 周六') && pageText().includes('鬼灭之刃') && pageText().includes('S4E03-E04'),
    '关闭「我的订阅」筛选后恢复全部日历排期',
  )
  // Month Grid: calendar cells show update counts ("1部" / "5部") instead of truncated show titles!
  assert(!pageText().includes('天有更'), '不应显示冗余的 X天有更 文案')
  assert(pressables().some(n => n.text === '171部') && pressables().some(n => n.text === '185部'), '月历格子应展示简洁的更新数量（如 1部 / 5部）而非截断片名')
  await press('185部')
  await waitFor(() => pageText().includes('4月18日 · 周六') && pageText().includes('S4E03-E04'), '月历点击日期查看当日排期')
  {
    const dsCard = pressables().find(n => n.text.includes('鬼灭之刃') && n.text.includes('S4E03-E04'))
    assert(dsCard, '未找到多集更新海报卡片')
    const dsNode = flatten(page.data.root).find(n => n.id === dsCard.id)
    const posterNode = dsNode && flatten(dsNode).find(c => Array.isArray(c.f) && Math.abs(c.f[2] - 112) < 2 && Math.abs(c.f[3] - 168) < 2)
    assert(posterNode, '未找到 112x168 海报容器')
    const epBadge = (posterNode.c || []).find(c => nodeText(c) === 'S4E03-E04')
    const scoreBadge = (posterNode.c || []).find(c => nodeText(c) === '8.7')
    assert(epBadge && scoreBadge && Array.isArray(epBadge.f) && Array.isArray(scoreBadge.f), '海报应同时展示多集角标与评分角标')
    const [ex, ey, ew, eh] = epBadge.f
    const [sx, sy, sw, sh] = scoreBadge.f
    const overlaps = ex < sx + sw && ex + ew > sx && ey < sy + sh && ey + eh > sy
    assert(!overlaps, `多集角标与评分角标不应重叠: ep=${JSON.stringify(epBadge.f)}, score=${JSON.stringify(scoreBadge.f)}`)
    assert(sy < 30 && ey > 120, `评分应在海报右上角且多集角标在左下角分离展示: ep=${JSON.stringify(epBadge.f)}, score=${JSON.stringify(scoreBadge.f)}`)
  }
  await press('19')
  await waitFor(() => pageText().includes('4月19日 · 周日') && pageText().includes('当天无更新'), '月历点击无更新日期显示当天无更新')
  // Switch to Timeline view -> wider 240px columns, Today (4月17日) centered horizontally in 390px viewport
  await press('时间轴')
  await waitFor(
    () => pageText().includes('3月30日') && pageText().includes('三月旧番') && pageText().includes('4月17日') && pageText().includes('4月18日') && pageText().includes('葬送的芙莉莲') && pageText().includes('鬼灭之刃') && pageText().includes('当天无更新') && pageText().includes('5月1日') && pageText().includes('5月2日') && pageText().includes('五月新番'),
    '放送日历时间轴双向自动跨月无缝滚动视图',
  )
  // Verify uniform wider column size (240x384px), 92 continuous columns, centered Today scrollTo, and zero rating overflow
  let timelineScrollNode = null
  const TIMELINE_COL_W = 240
  const TIMELINE_STEP = 252
  const TODAY_CENTER_X = 16 + 47 * TIMELINE_STEP + TIMELINE_COL_W / 2 - 390 / 2 // 11785
  {
    const colHeights = new Set()
    let colCount = 0
    for (const n of flatten(page.data.root)) {
      if (n.k === 'scroll' && n.h && Array.isArray(n.f) && Math.abs(n.f[3] - 392) < 2) {
        timelineScrollNode = n
      }
      if (Array.isArray(n.f) && n.f.length === 4) {
        const [, , w, h] = n.f
        if (Math.abs(w - TIMELINE_COL_W) < 1 && h > 50) {
          colCount++
          colHeights.add(Math.round(h))
        }
      }
    }
    assert.strictEqual(colCount, 31 + 30 + 31, '时间轴应连续拼接 3月+4月+5月 共 92 列: ' + colCount)
    assert.deepStrictEqual([...colHeights], [384], '时间轴每日列卡片高度必须统一为 384px: ' + JSON.stringify([...colHeights]))
    assert(timelineScrollNode && Array.isArray(timelineScrollNode.so), '时间轴应通过 scrollTo 自动定位到今天')
    assert(Math.abs(timelineScrollNode.so[0] - TODAY_CENTER_X) < 2, `时间轴初始 scrollTo 应将今天居中(约${TODAY_CENTER_X}px): ` + JSON.stringify(timelineScrollNode.so))
    assert(!pressables().some(n => n.text === '返回今天'), '今天已在视口居中时不应显示「返回今天」按钮')
    // Verify multi-episode + rating inside 240px timeline card does not overflow right border
    const dsRow = flatten(page.data.root).find(n => n.p && nodeText(n).includes('鬼灭之刃') && nodeText(n).includes('S4E03-E04') && Array.isArray(n.f) && n.f[2] >= 200)
    assert(dsRow, '未找到时间轴内多集剧目行')
    const findAbsXInRow = (node, targetText, accX = 0) => {
      if (!node || isHidden(node)) return null
      if (node.k === 'text' && nodeText(node) === targetText && Array.isArray(node.f)) {
        return { x: accX + node.f[0], w: node.f[2] }
      }
      for (const ch of node.c || []) {
        const hit = findAbsXInRow(ch, targetText, accX + (node === dsRow ? 0 : (Array.isArray(node.f) ? node.f[0] : 0)))
        if (hit) return hit
      }
      return null
    }
    const scoreBox = findAbsXInRow(dsRow, '8.7', 0)
    assert(scoreBox && scoreBox.w > 0, '未找到时间轴内评分节点')
    assert(scoreBox.x + scoreBox.w <= dsRow.f[2] - 4, `时间轴内评分不得超出卡片右边界: score=${JSON.stringify(scoreBox)}, rowW=${dsRow.f[2]}`)
  }
  // Scroll within the SAME month (to April 14 -> idx 44) -> 「返回今天」 button appears immediately & returns to Today centered!
  const APRIL_14_X = 16 + 44 * TIMELINE_STEP + TIMELINE_COL_W / 2 - 390 / 2
  app.scroll(timelineScrollNode.id, APRIL_14_X, 0)
  await waitFor(() => pressables().some(n => n.text === '返回今天'), '时间轴同月内滑动离开今天后应显示「返回今天」按钮')
  await press('返回今天')
  await waitFor(() => !pressables().some(n => n.text === '返回今天'), '点击「返回今天」后回到今天并隐藏按钮')
  {
    const recentered = flatten(page.data.root).find(n => n.id === timelineScrollNode.id)
    assert(recentered && Array.isArray(recentered.so) && Math.abs(recentered.so[0] - TODAY_CENTER_X) < 2, '点击「返回今天」应重新居中今日卡片: ' + JSON.stringify(recentered && recentered.so))
  }
  // Simulate dragging near left edge (x=120) -> shows left skeleton card (NO "同步中" in month header), then loads Feb (2026-02) & compensates scroll-left!
  app.scroll(timelineScrollNode.id, 120, 0)
  await sleep(15)
  {
    assert(!pageText().includes('同步中') && !pageText().includes('Syncing'), '月份标题不应再显示「同步中」文案')
    const nodes = flatten(page.data.root)
    const skeletonCols = nodes.filter(
      n => Array.isArray(n.f) && Math.abs(n.f[2] - TIMELINE_COL_W) < 2 && Math.abs(n.f[3] - 384) < 2 && flatten(n).some(c => typeof c.s === 'string' && c.s.includes('nsh-pulse'))
    )
    assert(skeletonCols.length >= 1, '向左加载更早月份时时间轴左侧应展示 240x384 骨架框占位卡')
  }
  await waitFor(
    () => pageText().includes('2月25日') && pageText().includes('二月经典'),
    '时间轴向左滑近边缘自动加载更早月份(2026-02)',
  )
  {
    const updatedScroll = flatten(page.data.root).find(n => n.id === timelineScrollNode.id)
    assert(updatedScroll && Array.isArray(updatedScroll.so) && Math.abs(updatedScroll.so[0] - (120 + 28 * TIMELINE_STEP)) < 2, '左插2月后应补偿 scroll-left 偏移避免跳动: ' + JSON.stringify(updatedScroll && updatedScroll.so))
  }
  // Return to Today, test "我的订阅" filter inside Timeline view, then test chevron-right jump to May
  await press('返回今天')
  await waitFor(() => pageText().includes('2026年4月') && pageText().includes('葬送的芙莉莲'), '时间轴点击返回今天回到4月')
  await press('我的订阅')
  await waitFor(
    () => pageText().includes('葬送的芙莉莲') && !pageText().includes('鬼灭之刃') && !pageText().includes('五月新番') && pageText().includes('暂无我的订阅'),
    '时间轴开启「我的订阅」筛选后仅显示自己订阅的作品',
  )
  await press('我的订阅')
  await waitFor(
    () => pageText().includes('鬼灭之刃') && pageText().includes('五月新番'),
    '时间轴关闭「我的订阅」筛选后恢复全部排期',
  )
  // Switch month to May -> smoothly scrolls to May (already stitched & requested ?month=2026-05)
  app.event(findIconButton('/assets/icons/kb-chevron-right-line-light.png').id, 'onPress')
  await sleep(25)
  await waitFor(() => pageText().includes('2026年5月') && pageText().includes('5月2日') && pageText().includes('五月新番'), '放送日历切换下月')
  assert(requests.some(r => r.path === '/api/media/calendar' && r.url.includes('month=2026-05')), '未请求 month=2026-05')
  // Tap 返回今天 to return to current month, then test 「查看全部 5 部」 opens dedicated daily subpage without forcing switch to 月历!
  await press('返回今天')
  await waitFor(() => pageText().includes('2026年4月') && pageText().includes('葬送的芙莉莲'), '点击返回今天回到本月')
  assert(!pageText().includes('胆大党'), '时间轴单日列仅展示前 4 部，第 5 部「胆大党」应折叠在「查看全部 5 部」内')
  await press('查看全部 5 部')
  await waitFor(
    () => pageText().includes('4月18日 · 周六') && pageText().includes('共 5 部更新') && pageText().includes('胆大党') && pageText().includes('S2E05'),
    '点击「查看全部 5 部」应推入当日全部更新子页并展示全部 5 部作品',
  )
  assert(!pageText().includes('热门影视'), '进入当日全部子页后应完整覆盖首页而非在首页就地跳回月历')
  // Back from CalendarDay returns directly to Home STILL in Timeline mode (scroll view & 3月/4月/5月 columns preserved!)
  app.event(findIconButton('/assets/icons/kb-chevron-left-line-light.png').id, 'onPress')
  await waitFor(() => pageText().includes('热门影视') && pageText().includes('查看全部 5 部') && pageText().includes('4月17日'), '从当日全部子页返回后应保持时间轴视图不变')
  assert(!pageText().includes('4月18日 · 周六'), '返回后不应被强制切回月历模式')
  // Open dedicated full-screen Calendar subpage via 「完整日历」 pill while keeping Home in Timeline mode underneath!
  await press('完整日历')
  await waitFor(
    () => pageText().includes('本月共 6 部排期') && pageText().includes('4月17日 · 周五') && !pageText().includes('热门影视'),
    '点击「完整日历」应推入独立全屏放送日历子页',
  )
  await press('185部')
  await waitFor(
    () => pageText().includes('4月18日 · 周六') && pageText().includes('共 5 部更新') && pageText().includes('胆大党'),
    '独立放送日历子页点击日期应在下方三列网格展示当日全部作品',
  )
  // Return to Today inside Calendar subpage, then press top-left Back -> Home is STILL in Timeline mode!
  await press('返回今天')
  await waitFor(() => pageText().includes('4月17日 · 周五') && pageText().includes('葬送的芙莉莲'), '独立放送日历子页点击返回今天')
  const calBackBtn = flatten(page.data.root).find(n => n.p && flatten(n).some(c => c.k === 'image' && c.im && c.im.src === '/assets/icons/kb-chevron-left-line-light.png'))
  assert(calBackBtn, '独立放送日历子页应显示左上角返回按钮')
  app.event(calBackBtn.id, 'onPress')
  await waitFor(() => pageText().includes('热门影视') && pageText().includes('查看全部 5 部'), '从独立放送日历子页返回首页后应保持时间轴视图')
  await press('月历')
  await waitFor(() => pageText().includes('4月17日 · 周五') && pageText().includes('S1E08') && pageText().includes('查看全部 1 部'), '切回月历视图并显示当日「查看全部」子页入口')
  await pressContaining('S1E08')
  await waitFor(() => pageText().includes('葬送のフリーレン') && pageText().includes('Madhouse') && pageText().includes('主创团队') && pageText().includes('演员阵容') && pageText().includes('详细信息'), '日历进入详情页完整信息')
  assert(pageText().includes('已入库') && pageText().includes('动画') && pageText().includes('IMDb tt22248376') && pageText().includes('豆瓣 35295405') && pageText().includes('日本語'), '详情页详尽元数据未渲染')
  // Tap IMDb, Douban, and TMDB chips to verify copy-link bridge + toast
  await pressContaining('IMDb tt22248376')
  await pressContaining('豆瓣 35295405')
  await pressContaining('TMDB #209867')
  assert.deepStrictEqual(
    copiedLinks,
    [
      'https://www.imdb.com/title/tt22248376/',
      'https://movie.douban.com/subject/35295405/',
      'https://www.themoviedb.org/tv/209867',
    ],
    `点击外部 ID 应复制对应完整链接，实际为: ${JSON.stringify(copiedLinks)}`
  )
  assert(toasts.some(t => t.includes('IMDb')) && toasts.some(t => t.includes('豆瓣')) && toasts.some(t => t.includes('TMDB')), '复制链接后应弹出对应 Toast 提示')
  assert(!JSON.stringify(storage).includes('__nsh_clipboard__'), '临时剪贴板指令不应写入持久化 storage')
  assert(pageText().includes('斋藤圭一郎') && pageText().includes('Director') && pageText().includes('种崎敦美') && pageText().includes('芙莉莲'), '主创团队与演员阵容未渲染')
  assert(flatten(page.data.root).some(n => typeof n.s === 'string' && n.s.includes('linear-gradient(')), '详情页 Hero 背景应使用原生 CSS linear-gradient 平滑渐变')
  const detailGlassNodes = flatten(page.data.root).filter(n => typeof n.s === 'string' && n.s.includes('backdrop-filter:blur('))
  assert(detailGlassNodes.length >= 2 && detailGlassNodes.length <= 3, '详情页应仅在悬浮底栏与 Hero 顶部悬浮按钮使用 Liquid Glass 毛玻璃，避免滚动卡顿: ' + detailGlassNodes.length)
  assert(!flatten(page.data.root).some(n => typeof n.s === 'string' && n.s.includes('inset 0px 1px 1px')), '不应存在发灰的黑色内阴影 inset_shadow_xs')
  assert(pageText().includes('1. S1 第 1 集故事') && pageText().includes('1-10') && pageText().includes('11-15'), '分集剧照与区间切换未渲染')
  // Switch episode range pill 1-10 -> 11-15
  await press('11-15')
  await waitFor(() => pageText().includes('11. S1 第 11 集故事'), '切换分集区间 11-15')
  // Verify wide centered primary CTA pill + centered 选季 pill, and NO redundant secondary 搜索 pill
  const subPill = findPressable('订阅第 1 季')
  const seasonPill = findPressable('选季')
  assert(!pressables().some(n => n.text === '搜索'), '详情页主按钮下方不应再显示冗余的次级「搜索」按钮')
  const subCenter = subPill.x + subPill.w / 2
  const seasonCenter = seasonPill.x + seasonPill.w / 2
  assert(subPill.w >= 240 && subPill.h >= 40 && Math.abs(subCenter - 195) <= 6 && seasonPill.h <= 36 && Math.abs(seasonCenter - 195) <= 6, `详情页主/次按钮尺寸或居中异常: sub=${subPill.w}x${subPill.h}@x=${subPill.x}, season=${seasonPill.w}x${seasonPill.h}@x=${seasonPill.x}`)
  assert(pageText().includes('展开全部'), '长简介默认应折叠并显示「展开全部」')
  await press('展开全部')
  await waitFor(() => pageText().includes('收起'), '展开简介后显示收起')
  // Expand all seasons list
  await press('全部分季')
  await waitFor(() => pageText().includes('第一季简介') && pageText().includes('第二季简介'), '展开全部分季详情')
  // Progressive expand season picker & switch to season 2 -> refreshes episodes & subscribes season 2
  await press('选季')
  await waitFor(() => pageText().includes('第 2 季'), '展开选季抽屉')
  await press('第 2 季')
  await waitFor(() => pageText().includes('订阅第 2 季') && pageText().includes('1. S2 第 1 集故事'), '切换第2季并加载第2季分集')
  await press('订阅第 2 季')
  await waitFor(() => pageText().includes('订阅已添加'), '详情页订阅第2季反馈')
  assert(subscribed.length === 1 && subscribed[0].season === 2 && subscribed[0].media_id === '209867', '详情页订阅参数不对: ' + JSON.stringify(subscribed))
  assertSaneFrames('detail-from-calendar', { expectPoster: true })
  const detailBack = findIconButton('/assets/icons/kb-chevron-left-line-white.png')
  app.event(detailBack.id, 'onPress')
  await waitFor(() => pageText().includes('放送日历') && pageText().includes('流行趋势'), '详情页返回首页')
  console.log('SUCCESS home calendar, rails & detail')

  // 2. Category "全部" paginated view + Load More + nested Detail -> Back preserves page 2!
  await press('全部', 0)
  await waitFor(() => pageText().includes('已加载 2 部') && pageText().includes('奥本海默') && pageText().includes('加载更多'), '流行趋势全部列表页')
  assertSaneFrames('category-more-p1', { expectPoster: true })
  await press('加载更多')
  await waitFor(() => pageText().includes('银翼杀手2049') && pageText().includes('已加载 3 部'), '分类列表加载第2页')
  assert(requests.some(r => r.path === '/api/media/trending' && r.url.includes('page=2')), '未请求 trending page=2')
  // Open detail from page 2 item (returns localized title), then go back -> grid card updates live!
  await pressContaining('银翼杀手2049')
  await waitFor(() => pageText().includes('详细信息') && pageText().includes('银翼杀手2049（中文译名）'), '从分类列表进入详情页加载中文标题')
  app.event(findIconButton('/assets/icons/kb-chevron-left-line-white.png').id, 'onPress')
  await waitFor(() => pageText().includes('已加载 3 部') && pageText().includes('银翼杀手2049（中文译名）'), '详情返回分类网格同步更新中文标题')
  app.event(findIconButton('/assets/icons/kb-chevron-left-line-light.png').id, 'onPress')
  await waitFor(() => pageText().includes('放送日历'), '分类列表返回首页')
  console.log('SUCCESS category more pagination & back stack')

  // 3. Subscriptions tab: default scope=mine, infinite scroll, scope=all toggle, history & view toggle
  await press('订阅')
  await waitFor(() => pageText().includes('我的订阅') && pageText().includes('追更中 22 · 已入库 22') && pageText().includes('加载更多'), '订阅第1页及加载更多按钮')
  assertDockSliderAt(1, 'subscriptions')
  assert(requests.some(r => r.path === '/api/subscriptions' && r.url.includes('scope=mine')), '订阅默认应请求 scope=mine')
  assert(pageText().includes('订阅中') && pageText().includes('未开始') && pageText().includes('已入库 25/30 集'), '订阅状态与进度')
  findSearchIconButton()
  assertSaneFrames('subscriptions-grid-p1', { expectPoster: true })
  // Trigger automatic infinite scroll near bottom (no manual click on 加载更多)
  await scrollNearBottom('subscriptions-active')
  await waitFor(() => pageText().includes('追更剧集 22') && pageText().includes('已展示全部 22 项'), '订阅触底自动加载第2页')
  assert(requests.some(r => r.path === '/api/subscriptions' && r.url.includes('page=2') && r.url.includes('scope=mine')), '未通过触底滚动请求 subscriptions page=2')
  // Toggle scope: 我的 -> 全部 -> 我的
  await press('全部')
  await waitFor(() => pageText().includes('全站订阅') && pageText().includes('全站榜单剧') && pageText().includes('追更中 23 · 已入库 23'), '切换到全部订阅视角')
  assert(requests.some(r => r.path === '/api/subscriptions' && r.url.includes('scope=all')), '未请求 subscriptions scope=all')
  // Tap site-only subscription -> Detail shows 全站追更中 + 加入我的订阅
  await pressContaining('全站榜单剧')
  await waitFor(() => pageText().includes('加入我的订阅') && pageText().includes('全站追更中'), '全站榜单剧详情页应提示加入我的订阅')
  app.event(findIconButton('/assets/icons/kb-chevron-left-line-white.png').id, 'onPress')
  await waitFor(() => pageText().includes('全站订阅') && pageText().includes('全站榜单剧'), '详情返回全站订阅页')
  // Switch back to 我的 scope (unseen badge must still be intact)
  await press('我的', 0)
  await waitFor(() => pageText().includes('我的订阅') && pageText().includes('追更中 22 · 已入库 22') && pageText().includes('+2'), '切回我的订阅且未读水位未被全站视图污染')
  await scrollNearBottom('subscriptions-active-mine-2')
  await waitFor(() => pageText().includes('追更剧集 22') && pageText().includes('已展示全部 22 项'), '切回我的订阅后触底自动加载第2页')
  // Tap subscription card -> opens Detail
  await pressContaining('沙丘2')
  await waitFor(() => pageText().includes('详细信息') && pageText().includes('沙丘2') && pageText().includes('订阅状态：未开始'), '订阅卡片进入详情页')
  app.event(findIconButton('/assets/icons/kb-chevron-left-line-white.png').id, 'onPress')
  await waitFor(() => pageText().includes('我的订阅') && pageText().includes('追更剧集 22'), '详情返回订阅页保留已加载列表')
  // Verify unseen new-arrival banner & badge on active tab
  await waitFor(() => pageText().includes('最近有 2 部订阅已完成入库') && pageText().includes('+2') && pageText().includes('已入库 25/30 集'), '新入库提醒条、未读徽标与剧集进度')
  app.event(findPressableWithIcon('/assets/icons/kb-layout-list-line-muted-light.png').id, 'onPress')
  await sleep(30)
  await waitFor(() => flatten(page.data.root).some(n => n.k === 'image' && n.im && n.im.src === '/assets/icons/kb-layout-list-line-accent.png') && pageText().includes('已入库 25/30 集'), '切换到列表视图与剧集进度')
  assert(String(storage.__nsh_app_storage__ || '').includes('emby_portal_subs_view') && String(storage.__nsh_app_storage__ || '').includes('list'), '视图偏好未持久化')
  // Switch to 已入库 via banner -> marks seen & shows completed list + load more
  await pressContaining('已完成入库')
  await waitFor(() => pageText().includes('星际穿越') && pageText().includes('漫长的季节') && pageText().includes('全 12 集已入库') && !pageText().includes('+2'), '切换到已入库并清除未读提醒')
  assert(String(storage.__nsh_app_storage__ || '').includes('"502"'), '已读水位未更新到最新历史 ID 502')
  await press('加载更多')
  await waitFor(() => pageText().includes('已入库旧片 20'), '已入库分页加载第 2 页')
  // Tap completed item -> Detail shows 已入库 context badge
  await pressContaining('星际穿越')
  await waitFor(() => pageText().includes('详细信息') && pageText().includes('星际穿越') && pageText().includes('入库于 2026-12-31'), '已入库卡片进入详情页')
  app.event(findIconButton('/assets/icons/kb-chevron-left-line-white.png').id, 'onPress')
  await waitFor(() => pageText().includes('已入库旧片 20'), '详情返回已入库保留列表')
  app.event(findPressableWithIcon('/assets/icons/kb-layout-grid-line-muted-light.png').id, 'onPress')
  await sleep(30)
  await waitFor(() => flatten(page.data.root).some(n => n.k === 'image' && n.im && n.im.src === '/assets/icons/kb-layout-grid-line-accent.png'), '切回网格视图')
  await press('追更中 22')
  await waitFor(() => pageText().includes('三体') && !pageText().includes('最近有 2 部订阅已完成入库'), '切回追更中且已读提醒不再重复出现')
  console.log('SUCCESS subscriptions pagination, history, unseen badge, detail & view toggle')

  // 4. Emby tab: latest load-more, library load-more, click to Detail, Emby search
  await press('媒体库')
  await waitFor(() => pageText().includes('最近入库') && pageText().includes('家里 Emby') && pageText().includes('最近 24'), '媒体库最近入库第1批')
  assert(pageText().includes('已看 45%') && pageText().includes('加载更多'), '最近入库进度与加载更多')
  findSearchIconButton()
  assertSaneFrames('emby-latest-p1', { expectPoster: true })
  // Verify 3-column poster grid layout (first 3 items share row 1; 4th wraps to row 2)
  {
    const parentOf = new Map()
    ;(function indexParents(node) {
      if (!node || !Array.isArray(node.c)) return
      for (const ch of node.c) {
        parentOf.set(ch, node)
        indexParents(ch)
      }
    })(page.data.root)
    const cols = ['最近 1', '最近 2', '最近 3', '最近 4'].map((title) => {
      const box = flatten(page.data.root).find(n => n.p && nodeText(n).includes(title))
      assert(box, '缺少媒体库网格项: ' + title)
      const col = parentOf.get(box)
      const row = parentOf.get(col)
      return { title, box, col, row }
    })
    assert(cols[0].row === cols[1].row && cols[1].row === cols[2].row, '媒体库前 3 项应在同一行容器中')
    assert(cols[0].col.f[0] < cols[1].col.f[0] && cols[1].col.f[0] < cols[2].col.f[0],
      '媒体库前 3 项应从左到右 3 列排列: ' + JSON.stringify(cols.slice(0, 3).map(c => c.col.f)))
    assert(cols[3].row !== cols[0].row && cols[3].row.f[1] > cols[0].row.f[1] + 100,
      '第 4 项应换到第二行: row1=' + cols[0].row.f[1] + ' row2=' + cols[3].row.f[1])
  }
  // Verify Emby library chips stay on a single horizontally scrollable row (no wrap)
  {
    const chipNames = ['最近入库', '电视剧', '电影', '综艺', '合集', 'アニメ', '纪录片']
    const parentOf = new Map()
    ;(function indexParents(node) {
      if (!node || !Array.isArray(node.c)) return
      for (const ch of node.c) {
        parentOf.set(ch, node)
        indexParents(ch)
      }
    })(page.data.root)
    const chips = chipNames.map((name) => {
      const box = flatten(page.data.root).find(n => n.p && nodeText(n) === name)
      assert(box, '缺少媒体库标签: ' + name)
      return { name, box }
    })
    const y0 = chips[0].box.f[1]
    for (let i = 1; i < chips.length; i++) {
      assert(Math.abs(chips[i].box.f[1] - y0) <= 1, '媒体库标签不应换行: ' + chips[i].name + ' y=' + chips[i].box.f[1] + ' vs ' + y0)
      assert(chips[i].box.f[0] > chips[i - 1].box.f[0], '媒体库标签应从左到右排列: ' + chips[i].name)
    }
    const rowBox = parentOf.get(chips[0].box)
    const scrollBox = parentOf.get(rowBox)
    assert(scrollBox && scrollBox.k === 'scroll' && scrollBox.h === true, '媒体库标签容器必须是横向滚动 scroll-view')
    assert(Array.isArray(scrollBox.cs) && scrollBox.cs[0] > scrollBox.f[2], '媒体库标签横向内容宽应超出视口以支持左右滑动: cs=' + JSON.stringify(scrollBox.cs) + ' f=' + JSON.stringify(scrollBox.f))
  }
  assertDockSliderAt(2, 'emby')
  await scrollNearBottom('emby-latest')
  await waitFor(() => pageText().includes('最近 30') && pageText().includes('已展示全部 30 项'), '最近入库触底自动加载更多')
  assert(requests.some(r => r.path === '/api/emby/latest' && r.url.includes('count=48')), '未请求 emby/latest count=48')

  await press('电视剧')
  await waitFor(() => pageText().includes('剧集 1') && pageText().includes('剧集 30') && pageText().includes('加载更多'), '电视剧媒体库第1页')
  await scrollNearBottom('emby-library-items')
  await waitFor(() => pageText().includes('剧集 34') && pageText().includes('已展示全部 34 项'), '电视剧媒体库触底自动加载第2页')
  assert(requests.some(r => r.path === '/api/emby/items' && r.url.includes('start=30')), '未请求 emby/items start=30')
  // Tap Emby card -> opens Detail
  await pressContaining('剧集 1')
  await waitFor(() => pageText().includes('详细信息') && pageText().includes('媒体库：家里 Emby'), 'Emby卡片进入详情页')
  app.event(findIconButton('/assets/icons/kb-chevron-left-line-white.png').id, 'onPress')
  await waitFor(() => pageText().includes('剧集 34'), '详情返回媒体库保留第2页内容')

  // Single top-right Search button on Emby tab toggles the animated in-library search drawer (no duplicate search UI)
  assert(!flatten(page.data.root).some(n => n.k === 'input'), '媒体库页默认不应额外常驻第二个搜索栏')
  {
    const nodes = flatten(page.data.root)
    const closedDrawer = nodes.find(
      n => typeof n.s === 'string' && n.s.includes('top,height') && n.s.includes('translateY(-10px)') && n.f[3] === 0
    )
    assert(closedDrawer, '媒体库搜索抽屉收起时应保留 height=0 + top,height 过渡容器，避免展开突兀跳变')
    const glidingSiblings = nodes.filter(
      n => typeof n.s === 'string' && n.s.includes('top,height') && n.s.includes('cubic-bezier(0.22,1,0.36,1)')
    )
    assert(glidingSiblings.length >= 3, '媒体库搜索抽屉、分类标签栏与内容列表应同步启用 top,height 联动平滑过渡')
  }
  app.event(findSearchIconButton().id, 'onPress')
  await waitFor(() => flatten(page.data.root).some(n => n.k === 'input'), '点击媒体库顶部搜索按钮应展开库内搜索栏')
  {
    const openDrawer = flatten(page.data.root).find(
      n => typeof n.s === 'string' && n.s.includes('top,height') && n.s.includes('overflow:hidden') && n.f[3] === 52
    )
    assert(openDrawer, '展开媒体库搜索栏后抽屉应平滑过渡至 52px 高度')
  }
  // Toggle close (icon is Accent while open) & verify smooth collapse back to 0px before searching
  app.event(findIconButton('/assets/icons/kb-search-line-accent.png').id, 'onPress')
  await waitFor(() => !flatten(page.data.root).some(n => n.k === 'input'), '再次点击搜索按钮应收起库内搜索栏')
  {
    const reClosed = flatten(page.data.root).find(
      n => typeof n.s === 'string' && n.s.includes('top,height') && n.s.includes('translateY(-10px)') && n.f[3] === 0
    )
    assert(reClosed, '收起媒体库搜索栏后抽屉应恢复 height=0 + translateY(-10px) 状态')
  }
  app.event(findSearchIconButton().id, 'onPress')
  await waitFor(() => flatten(page.data.root).some(n => n.k === 'input'), '重新展开库内搜索栏')
  const embyInput = flatten(page.data.root).find(n => n.k === 'input')
  app.text(embyInput.id, 'onChangeText', '测试')
  await sleep(20)
  app.text(embyInput.id, 'onSubmitEditing', '测试')
  await waitFor(() => pageText().includes('的库内搜索结果') && pageText().includes('搜索 1'), '媒体库搜索结果')
  await press('返回媒体库')
  await waitFor(() => pageText().includes('剧集 1'), '返回媒体库列表')
  console.log('SUCCESS emby pagination, detail & search')

  // 5. Global Search via top-right icon button on Home tab
  await press('首页')
  await waitFor(() => pageText().includes('放送日历'), '切回首页')
  const searchBtn = findSearchIconButton()
  app.event(searchBtn.id, 'onPress')
  await waitFor(() => pageText().includes('热门搜索') && pageText().includes('热门发现') && pageText().includes('搜索订阅'), '搜索页热门发现')
  assert(
    flatten(page.data.root).some(n => typeof n.s === 'string' && n.s.includes('nsh-enter-rise')),
    '子页面进入时应携带 nsh-enter-rise 平滑上浮入场动画',
  )
  assertDockSliderAt(0, 'home-return')
  await press('三体')
  await waitFor(() => pageText().includes('找到 3 个结果') && pageText().includes('选季') && pageText().includes('全部 3') && pageText().includes('电影 2') && pageText().includes('剧集 1'), '搜索结果与类型筛选条')
  assert(pageText().includes('全站追更中') && pageText().includes('加入我的订阅'), '搜索结果应区分全站追更中与加入我的订阅')
  assert(!pressables().some(n => n.text === '详情'), '搜索结果卡片不应再显示冗余的「详情」按钮')
  // Test instant type filter: 电影 2 -> only movies shown, then back to 全部 3
  await press('电影 2')
  await waitFor(() => pageText().includes('沙丘') && pageText().includes('全站榜单剧') && !pageText().includes('选季'), '搜索结果按电影筛选')
  await press('全部 3')
  await waitFor(() => pageText().includes('选季'), '切回全部搜索结果')
  await press('选季')
  await waitFor(() => pageText().includes('第 2 季'), '搜索页展开季数选择')
  await press('第 2 季')
  await press('订阅第 2 季')
  await waitFor(() => pageText().includes('订阅已添加'), '搜索页剧集订阅反馈')
  // Join existing site-wide subscription, then toggle off back to site-wide-only state on search card AND detail screen
  await press('加入我的订阅')
  await waitFor(() => pageText().includes('已加入我的订阅（全站追更中）'), '搜索页加入全站追更订阅')
  await press('已订阅')
  await waitFor(() => pageText().includes('已移出我的订阅（全站追更保留）') && pageText().includes('全站追更中') && pageText().includes('加入我的订阅'), '搜索页点击已订阅应恢复为全站追更中/加入我的订阅状态')
  // Open detail page for siteOnlySub (901), join mine -> then click 已订阅 to return to site-wide-only state
  await pressContaining('全站榜单剧')
  await waitFor(() => pageText().includes('全站追更中 · 点击加入我的订阅列表') && pageText().includes('加入我的订阅'), '详情页应显示全站追更中与加入我的订阅')
  await press('加入我的订阅')
  await waitFor(() => pressables().some(n => n.text === '已订阅') && !pageText().includes('全站追更中 · 点击加入我的订阅列表'), '详情页加入我的订阅后应切换为已订阅')
  await press('已订阅')
  await waitFor(() => pageText().includes('全站追更中 · 点击加入我的订阅列表') && pressables().some(n => n.text === '加入我的订阅'), '详情页点击已订阅后应切回全站追更中与加入我的订阅')
  app.event(findIconButton('/assets/icons/kb-chevron-left-line-white.png').id, 'onPress')
  await waitFor(() => pageText().includes('找到 3 个结果'), '从详情页返回搜索结果页')
  // Subscribe brand-new movie
  await press('订阅')
  await waitFor(() => subscribed.length === 5, '搜索页电影订阅')
  // Inline Kubai Close clear button returns to discovery view with persisted 最近搜索
  app.event(findPressableWithIcon('/assets/icons/kb-x-line-muted-light.png').id, 'onPress')
  await sleep(25)
  await waitFor(() => pageText().includes('最近搜索') && pageText().includes('清空') && pageText().includes('三体'), '清空搜索后展示最近搜索历史')
  assert(String(storage.__nsh_app_storage__ || '').includes('emby_portal_search_history'), '搜索历史未持久化')
  await press('清空')
  await waitFor(() => !pageText().includes('最近搜索'), '清空搜索历史生效')
  app.event(findIconButton('/assets/icons/kb-chevron-left-line-light.png').id, 'onPress')
  await waitFor(() => pageText().includes('热门影视') && pageText().includes('放送日历'), '搜索页返回上一页首页')
  console.log('SUCCESS search & subscribe')

  // 6. Profile: Emby account bind/unbind with real avatar, Dark Mode toggle, Chinese/English i18n toggle, Sign Out
  await press('我的')
  await waitFor(() => pageText().includes('退出登录') && pageText().includes('我的订阅') && pageText().includes('22') && pageText().includes('Emby 账号绑定'), '我的页面与 Emby 绑定卡片')
  assert(!pageText().includes('管理中心'), '普通非管理员用户在「我的」页不应看到管理中心入口')
  assertDockSliderAt(3, 'profile')
  findSearchIconButton()

  // Unbind Emby account -> falls back to allowlist profile
  await press('解除绑定')
  await waitFor(() => pageText().includes('解除 Emby 绑定？') && pageText().includes('确认解除') && pageText().includes('取消'), '解除 Emby 绑定应弹出居中确认弹窗')
  await press('确认解除')
  await waitFor(() => pageText().includes('已授权用户') && pageText().includes('白名单授权') && pageText().includes('绑定 Emby 账号') && pageText().includes('邀请码注册'), '解绑 Emby 后应恢复为白名单授权并同时显示绑定与邀请码注册入口')

  // Profile screen direct Emby registration with one-time invite code + Emby URL copy
  await press('邀请码注册')
  await waitFor(() => pageText().includes('立即注册'), '「我的」页点击邀请码注册应展开注册表单')
  {
    const regInputs = flatten(page.data.root).filter(n => n.k === 'input')
    assert.strictEqual(regInputs.length, 4, `「我的」页注册表单应包含 4 个输入框，实际: ${regInputs.length}`)
    assert.strictEqual(regInputs[2].in && regInputs[2].in.pw, true, '注册密码框应启用隐藏输入')
    assert.strictEqual(regInputs[3].in && regInputs[3].in.pw, true, '确认密码框应启用隐藏输入')
    app.text(regInputs[0].id, 'onChangeText', 'BADCODE')
    app.text(regInputs[1].id, 'onChangeText', 'profile_reg')
    app.text(regInputs[2].id, 'onChangeText', 'secret123')
    app.text(regInputs[3].id, 'onChangeText', 'secret123')
    await sleep(20)
    await press('立即注册')
    await waitFor(() => pageText().includes('邀请码无效或已被使用'), '无效邀请码应提示错误且保留表单')
    app.text(regInputs[0].id, 'onChangeText', 'ONEUSEME1')
    await sleep(20)
    await press('立即注册')
    await waitFor(
      () => pageText().includes('profile_reg') && pageText().includes('邀请码直连注册') && pageText().includes('复制地址') && !pageText().includes('立即注册'),
      '「我的」页使用一次性邀请码注册后应自动绑定并展示 Emby 地址复制按钮',
    )
    const clipBefore = copiedLinks.length
    await press('复制地址')
    await waitFor(() => copiedLinks.length > clipBefore, '点击复制地址应调用 wx.setClipboardData')
    assert.strictEqual(copiedLinks[copiedLinks.length - 1], 'https://emby.example.com')
    // Unbind back to allowlist so the existing Emby bind test below still runs end-to-end
    await press('解除绑定')
    await waitFor(() => pageText().includes('解除 Emby 绑定？') && pageText().includes('确认解除'), '解除直连注册绑定弹窗')
    await press('确认解除')
    await waitFor(() => pageText().includes('已授权用户') && pageText().includes('绑定 Emby 账号'), '解除后恢复白名单继续测试绑定表单')
  }

  // Open Emby bind form, verify masked password input, wrong password error, then successful bind with avatar
  await press('绑定 Emby 账号')
  await waitFor(() => pageText().includes('验证并绑定') && pageText().includes('备用 Emby'), '展开 Emby 账号验证表单及服务器选择')
  await press('备用 Emby')
  const profileInputs = flatten(page.data.root).filter(n => n.k === 'input')
  assert.strictEqual(profileInputs.length, 2, `Emby 绑定表单应包含用户名和密码两个输入框，实际: ${profileInputs.length}`)
  assert.strictEqual(profileInputs[1].in && profileInputs[1].in.pw, true, 'Emby 密码框必须启用 masked/password 隐藏输入')
  // Regression: typing username then focusing password (blurring username) must sync node.v
  // in page.data so WeChat's <input value="{{node.v}}"> does not clear the username field.
  const userInputId = profileInputs[0].id
  const passInputId = profileInputs[1].id
  app.event(userInputId, 'onFocus')
  await sleep(25)
  const setDataBeforeType = setDataLog.length
  app.text(userInputId, 'onChangeText', 'aber_new')
  await sleep(25)
  assert(
    !setDataLog.slice(setDataBeforeType).some(d => Object.keys(d).some(k => k.endsWith('.v'))),
    '输入过程中不应重复通过 setData 回写 .v，避免光标跳动',
  )
  app.event(userInputId, 'onBlur')
  app.event(passInputId, 'onFocus')
  await sleep(30)
  const userInputAfterBlur = flatten(page.data.root).find(n => n.id === userInputId)
  assert.strictEqual(userInputAfterBlur && userInputAfterBlur.v, 'aber_new', '点击密码框导致用户名失焦后，page.data 中的用户名 v 不应被清空')
  assert.strictEqual(userInputAfterBlur && userInputAfterBlur.fo, false, '失焦后用户名输入框 fo 应更新为 false')
  app.text(passInputId, 'onChangeText', 'badpass')
  app.event(passInputId, 'onBlur')
  await sleep(30)
  await press('验证并绑定')
  await waitFor(() => pageText().includes('Emby 用户名或密码错误'), '密码错误应在表单下方提示且不退出登录')
  const userInputAfterErr = flatten(page.data.root).find(n => n.id === userInputId)
  assert.strictEqual(userInputAfterErr && userInputAfterErr.v, 'aber_new', '渲染错误提示后用户名输入框的值仍应保留')
  app.event(passInputId, 'onFocus')
  app.text(passInputId, 'onChangeText', 'goodpass')
  app.event(passInputId, 'onBlur')
  await sleep(20)
  await press('验证并绑定')
  await waitFor(() => pageText().includes('AberEmby') && pageText().includes('备用 Emby') && pageText().includes('Emby 账号验证绑定') && !pageText().includes('验证并绑定'), '验证通过后应同步真实用户名、服务器、验证方式并收起表单')
  assert(
    flatten(page.data.root).some(n => n.k === 'image' && n.im && n.im.src === 'https://example.com/emby-avatar.jpg'),
    '绑定成功后「我的」页头像应渲染真实 Emby 头像图片',
  )
  app.event(findIconButton('/assets/icons/kb-rotate-cw-line-light.png').id, 'onPress')
  await waitFor(
    () => flatten(page.data.root).some(n => n.k === 'image' && n.im && n.im.src === 'https://example.com/emby-avatar-v2.jpg'),
    '点击「我的」页刷新按钮应触发 /api/me?refresh=1 并同步最新 Emby 头像',
  )
  assert(requests.some(r => r.path === '/api/me' && r.url.includes('refresh=1')), '刷新「我的」页应携带 refresh=1')
  assertSaneFrames('profile-emby-bound')

  // Admin Center end-to-end flow (only shown after binding an Emby admin account!)
  await waitFor(() => pageText().includes('管理中心') && pageText().includes('管理员'), '绑定 Emby 管理员后「我的」页应展示管理中心入口卡片')
  await pressContaining('管理中心')
  await waitFor(
    () => pageText().includes('用户管理 (3)') && pageText().includes('AberEmby') && pageText().includes('alice_member') && pageText().includes('bob_guest'),
    '进入管理中心应加载用户列表与统计信息',
  )
  assert(pageText().includes('管理员与当前账号受安全保护'), '管理员自身账号应展示安全保护提示')
  // Filter users via live search input
  {
    const adminSearch = flatten(page.data.root).find(n => n.k === 'input')
    assert(adminSearch, '管理中心应包含用户搜索输入框')
    app.text(adminSearch.id, 'onChangeText', 'alice')
    await waitFor(() => pageText().includes('alice_member') && !pageText().includes('bob_guest'), '搜索框应实时过滤用户列表')
    app.text(adminSearch.id, 'onChangeText', '')
    await waitFor(() => pageText().includes('bob_guest'), '清空搜索应恢复全部用户')
  }
  // Toggle disable on alice_member
  await press('禁用账号')
  await waitFor(() => pageText().includes('已禁用') && pageText().includes('启用账号'), '禁用用户后状态应切换为已禁用并显示启用账号')
  // Reset password inline form on alice_member
  await press('重置密码')
  await waitFor(() => pageText().includes('确认改密'), '点击重置密码应展开内联改密表单')
  {
    const pwInputs = flatten(page.data.root).filter(n => n.k === 'input' && n.in && n.in.pw === true)
    assert.strictEqual(pwInputs.length, 2, '改密表单应包含 2 个隐藏密码输入框')
    app.text(pwInputs[0].id, 'onChangeText', 'newpass88')
    app.text(pwInputs[1].id, 'onChangeText', 'newpass88')
    await sleep(20)
    await press('确认改密')
    await waitFor(() => !pageText().includes('确认改密'), '改密成功后应收起内联改密表单')
    assert(requests.some(r => r.path === '/api/admin/users/password'), '未调用密码重置接口')
  }
  // Kick & Unlink WeChat via confirmation modal
  await press('解绑踢下线')
  await waitFor(() => pageText().includes('踢下线「alice_member」？') && pageText().includes('确认解绑'), '解绑踢下线应弹出确认弹窗')
  await press('确认解绑')
  await waitFor(() => !pageText().includes('确认解绑') && requests.some(r => r.path === '/api/admin/users/unlink'), '确认解绑后应调用踢下线接口')
  // Bind & clear Official Account OpenID on bob_guest, then delete bob_guest via confirmation modal
  {
    const searchInput = flatten(page.data.root).find(n => n.k === 'input')
    app.text(searchInput.id, 'onChangeText', 'bob')
    await waitFor(() => pageText().includes('bob_guest') && !pageText().includes('alice_member'), '筛选 bob_guest')
    await press('绑定 OpenID')
    await waitFor(() => pageText().includes('确认绑定'), '点击绑定 OpenID 应展开内联输入框')
    const bindInputs = flatten(page.data.root).filter(n => n.k === 'input' && n.id !== searchInput.id)
    assert.strictEqual(bindInputs.length, 1, '绑定 OpenID 面板应有 1 个输入框')
    app.text(bindInputs[0].id, 'onChangeText', 'oWxBob888')
    await sleep(20)
    await press('确认绑定')
    await waitFor(() => pageText().includes('OpenID: oWxBob888') && pageText().includes('管理员绑定') && pageText().includes('更换 OpenID'), '绑定 OpenID 成功后应展示 OpenID 与管理员绑定来源')
    assert(requests.some(r => r.path === '/api/admin/users/bind'), '未调用管理员绑定 OpenID 接口')
    await press('更换 OpenID')
    await waitFor(() => pageText().includes('清除绑定'), '已绑定用户展开更换 OpenID 面板应包含清除绑定按钮')
    await press('清除绑定')
    await waitFor(() => !pageText().includes('OpenID: oWxBob888') && pageText().includes('绑定 OpenID'), '清除绑定后应恢复为未绑定状态')
    await press('删除账号')
    await waitFor(() => pageText().includes('删除用户「bob_guest」？') && pageText().includes('永久删除'), '删除用户应弹出危险确认弹窗')
    await press('永久删除')
    await waitFor(() => !pageText().includes('永久删除') && requests.some(r => r.path === '/api/admin/users/delete'), '确认删除后应调用删除接口')
    app.text(searchInput.id, 'onChangeText', '')
    await waitFor(() => pageText().includes('用户管理 (2)') && !pageText().includes('bob_guest'), '删除后用户总数应更新为 2 且列表移除 bob_guest')
  }
  // Switch to Invites tab -> create 1 (auto-copy), delete unused, clear used
  await pressContaining('邀请码 (')
  await waitFor(() => pageText().includes('ADMINFREE1') && pageText().includes('ADMINUSED1') && pageText().includes('生成 1 个邀请码'), '切到邀请码标签应展示可用与已用邀请码')
  {
    const btn1 = findPressable('生成 1 个邀请码')
    const btn5 = findPressable('批量生成 5 个')
    const btnClr = findPressable('清理已用')
    assert(Math.abs(btn1.h - btn5.h) < 1 && Math.abs(btn1.h - btnClr.h) < 1, `邀请码按钮高度应一致: ${btn1.h} vs ${btn5.h} vs ${btnClr.h}`)
    assert(Math.abs(btn1.y - btn5.y) < 1 && Math.abs(btn1.y - btnClr.y) < 1, `邀请码按钮应在同一水平行: ${btn1.y} vs ${btn5.y} vs ${btnClr.y}`)
    assert(Math.abs(btn1.w - btn5.w) <= 2, `两个生成按钮宽度应一致: ${btn1.w} vs ${btn5.w}`)
  }
  {
    const clipBefore = copiedLinks.length
    await press('生成 1 个邀请码')
    await waitFor(() => pageText().includes('NEWCODE1') && copiedLinks.length > clipBefore, '生成 1 个邀请码应刷新列表并自动复制到剪贴板')
    assert.strictEqual(copiedLinks[copiedLinks.length - 1], 'NEWCODE1')
    await press('清理已用')
    await waitFor(() => !pageText().includes('ADMINUSED1'), '点击清理已用应移除已使用的邀请码')
  }
  // Return to Profile screen cleanly
  app.event(findIconButton('/assets/icons/kb-chevron-left-line-light.png').id, 'onPress')
  await waitFor(() => pageText().includes('退出登录') && pageText().includes('管理中心'), '从管理中心返回应回到「我的」页')
  console.log('SUCCESS admin center users & invites management')

  // Switch Appearance -> Dark Mode
  {
    const dockLight = flatten(page.data.root).find(n => n.dk)
    assert(dockLight && dockLight.dk.dark === false, '浅色模式下 Dock 滑块应为浅色主题')
  }
  await press('深色')
  await waitFor(() => flatten(page.data.root).some(n => n.k === 'image' && n.im && n.im.src === '/assets/icons/kb-rotate-cw-line-dark.png'), '切换深色模式后图标应自动切换暗色变体')
  assert(navBarColors.some(c => c.backgroundColor === '#0B111C' && c.frontColor === '#ffffff'), '切换深色模式应同步微信导航栏为深色')
  {
    const dockDark = flatten(page.data.root).find(n => n.dk)
    assert(dockDark && dockDark.dk.dark === true, '深色模式下 Dock 滑块 dk.dark 必须为 true，避免弹出刺眼白色浅色高亮')
  }
  assertSaneFrames('profile-dark-mode')

  // Switch Language -> English
  await press('English')
  await waitFor(() => pageText().includes('Appearance & Language') && pageText().includes('Sign Out') && pageText().includes('Home') && pageText().includes('Library'), '切换到英文界面')
  await press('Home')
  await waitFor(() => pageText().includes('Calendar') && pageText().includes('Full') && pageText().includes('Trending') && pageText().includes('Apr 2026'), '首页英文国际化文案与日期')
  assertSaneFrames('home-dark-en', { expectPoster: true })
  await press('Profile')
  await waitFor(() => pageText().includes('Appearance & Language'), '返回英文个人页')

  // Restore Simplified Chinese & System theme
  await press('中文')
  await waitFor(() => pageText().includes('显示与语言') && pageText().includes('退出登录'), '切回简体中文')
  await press('跟随系统')
  await waitFor(() => flatten(page.data.root).some(n => n.k === 'image' && n.im && n.im.src === '/assets/icons/kb-rotate-cw-line-light.png'), '切回跟随系统主题')

  // Sign Out modal confirmation (verify centered modal + concentric radii, cancel first, then confirm)
  await press('退出登录')
  await waitFor(
    () => pageText().includes('退出当前账号？') && pageText().includes('确认退出') && pageText().includes('取消'),
    '退出登录应弹出居中二次确认弹窗',
  )
  assertSaneFrames('profile-logout-modal')
  {
    const nodes = flatten(page.data.root)
    const modalCard = nodes.find(n => typeof n.s === 'string' && n.s.includes('border-radius:28px'))
    const confirmBtn = nodes.find(n => nodeText(n) === '确认退出')
    assert(modalCard, '确认弹窗卡片应使用 28px (RAD_3XL) 外圆角')
    assert(
      confirmBtn && typeof confirmBtn.s === 'string' && confirmBtn.s.includes('border-radius:12px'),
      `弹窗内确认按钮应使用同心 12px (28 - 16) 内圆角，实际: ${confirmBtn && confirmBtn.s}`,
    )
    assert(
      modalCard.f[1] > 180 && modalCard.f[1] + modalCard.f[3] < 660,
      `确认弹窗应居中显示在视窗中部，实际 frame: ${JSON.stringify(modalCard.f)}`,
    )
    assert(
      modalCard.s.includes('nsh-enter-pop') && modalCard.s.includes('cubic-bezier(0.2,1.32,0.35,1)'),
      `确认弹窗卡片应使用弹性弹出动画 (nsh-enter-pop)，实际: ${modalCard.s}`,
    )
    assert(
      nodes.some(n => typeof n.s === 'string' && n.s.includes('nsh-enter-fade')),
      '确认弹窗蒙层应使用淡入动画 (nsh-enter-fade)',
    )
  }
  await press('取消')
  await waitFor(() => pageText().includes('退出登录') && !pageText().includes('确认退出'), '取消退出应关闭弹窗并留在个人页')
  await press('退出登录')
  await waitFor(() => pageText().includes('退出当前账号？') && pageText().includes('确认退出'), '再次打开退出确认弹窗')
  await press('确认退出')
  await waitFor(() => pageText().includes('使用绑定码登录'), '确认退出后返回登录页')
  assert(!String(storage.__nsh_app_storage__ || '').includes('tok123'))
  await press('微信一键登录')
  await waitFor(() => pageText().includes('放送日历'), '退出后免码登录')
  assert.strictEqual(wxCalls, 3)
  await press('我的')
  await press('解除微信关联')
  await waitFor(() => pageText().includes('解除微信关联？') && pageText().includes('确认解除'), '解除微信关联应弹出居中确认弹窗')
  await press('确认解除')
  await waitFor(() => pageText().includes('微信一键登录'), '解除后回到登录页')
  loginFails = true
  const beforeFailure = requests.length
  await press('微信一键登录')
  await waitFor(() => pageText().includes('微信登录失败'), '微信不可用提示')
  assert.strictEqual(requests.length, beforeFailure)
  const inputNode2 = flatten(page.data.root).find(n => n.k === 'input')
  app.text(inputNode2.id, 'onChangeText', '000000')
  await sleep(20)
  await press('仅用绑定码登录')
  await waitFor(() => pageText().includes('绑定码无效或已过期'), '错误绑定码提示')
  app.text(inputNode2.id, 'onChangeText', '123456')
  await press('仅用绑定码登录')
  await waitFor(() => pageText().includes('放送日历'), '仅用绑定码登录')

  // Login screen direct Emby registration with one-time invite code & auto WeChat link
  await press('我的')
  await press('退出登录')
  await waitFor(() => pageText().includes('确认退出'), '退出确认弹窗')
  await press('确认退出')
  await waitFor(() => pageText().includes('邀请码注册 Emby'), '登录页应显示邀请码注册 Emby 入口')
  loginFails = false
  await press('邀请码注册 Emby')
  await waitFor(() => pageText().includes('创建账号并登录'), '登录页展开邀请码注册表单')
  {
    const loginRegInputs = flatten(page.data.root).filter(n => n.k === 'input')
    assert.strictEqual(loginRegInputs.length, 4, `登录页注册表单应有 4 个输入框，实际: ${loginRegInputs.length}`)
    assert.strictEqual(loginRegInputs[2].in && loginRegInputs[2].in.pw, true, '登录页注册密码框应启用隐藏输入')
    assert.strictEqual(loginRegInputs[3].in && loginRegInputs[3].in.pw, true, '登录页确认密码框应启用隐藏输入')
    // Mismatched confirm password caught client-side
    app.text(loginRegInputs[0].id, 'onChangeText', 'ONEUSELOG1')
    app.text(loginRegInputs[1].id, 'onChangeText', 'fresh_emby')
    app.text(loginRegInputs[2].id, 'onChangeText', 'pass1234')
    app.text(loginRegInputs[3].id, 'onChangeText', 'pass9999')
    await sleep(20)
    await press('创建账号并登录')
    await waitFor(() => pageText().includes('两次输入的密码不一致'), '两次密码不一致应本地拦截提示')
    // Already-used invite code rejected by backend
    app.text(loginRegInputs[0].id, 'onChangeText', 'ONEUSEME1')
    app.text(loginRegInputs[3].id, 'onChangeText', 'pass1234')
    await sleep(20)
    await press('创建账号并登录')
    await waitFor(() => pageText().includes('邀请码无效或已被使用'), '已核销的一次性邀请码不可再次使用')
    // Valid unused one-time invite code succeeds & auto-logs into Home
    app.text(loginRegInputs[0].id, 'onChangeText', 'ONEUSELOG1')
    await sleep(20)
    await press('创建账号并登录')
    await waitFor(() => pageText().includes('放送日历'), '登录页凭有效一次性邀请码注册后应自动进入首页')
    await press('我的')
    await waitFor(
      () => pageText().includes('fresh_emby') && pageText().includes('邀请码直连注册') && pageText().includes('https://emby.example.com'),
      '直连注册进入「我的」页应展示新用户名、邀请码直连注册方式及 Emby 地址',
    )
    assertSaneFrames('profile-direct-registered')
  }
  console.log('SUCCESS profile, logout, unlink, direct Emby register & login failover')

  if (errors.length) throw new Error('宿主错误: ' + errors.join('; '))
  console.log('ALL FLOW OK requests=' + requests.length)
  app.stop()
  process.exit(0)
})().catch(async e => {
  console.error('TEST FAILED:', e.stack || e)
  try { console.error('PAGE TEXT:', pageText().slice(0, 2000)) } catch {}
  try { app.stop() } catch {}
  process.exit(1)
})
