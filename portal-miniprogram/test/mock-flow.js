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

const user = { username: 'aBER', server: '家里 Emby' }
const subs = {
  items: [
    { id: 1, name: '三体', year: '2023', type: '电视剧', season: 2, poster: null, backdrop: null, vote: 8.7, description: '科幻剧集', state: '正在订阅', last_update: '2026-12-30 12:00', date: '2026-01-01', total_episode: 30, lack_episode: 5, media_source: 'tmdb', media_id: '1' },
    { id: 2, name: '沙丘2', year: '2024', type: '电影', season: null, poster: 'https://example.com/p.jpg', backdrop: null, vote: 8.1, description: '', state: '', last_update: '', date: '2026-02-02', total_episode: null, lack_episode: null, media_source: 'tmdb', media_id: '2' },
  ],
  total: 2,
}
const servers = {
  servers: [{
    name: '家里 Emby', type: 'emby', libraries: [
      { server: '家里 Emby', id: 'lib-movie', item_id: '1', name: '电影', type: 'movies', item_count: 12, image: null },
      { server: '家里 Emby', id: 'lib-tv', item_id: '2', name: '电视剧', type: 'tvshows', item_count: 5, image: null },
    ],
  }],
}
function embyItems(prefix) {
  return Array.from({ length: 6 }, (_, i) => ({
    item_id: `${prefix}-${i}`, server: '家里 Emby', title: `${prefix} ${i + 1}`, year: '2024',
    type: 'Movie', item_type: 'Movie', image: null, backdrop: null, overview: '简介内容',
    subtitle: i === 0 ? '第 1 季 · 第 2 集' : '', rating: 7.5, played: false, played_percentage: i === 0 ? 45.2 : 0,
    season_number: i === 0 ? 1 : null, episode_number: i === 0 ? 2 : null, percent: null,
  }))
}
const candidates = [
  { title: '三体', year: '2023', type: '电视剧', media_source: 'tmdb', media_id: '1', number_of_seasons: 2, poster: null, backdrop: null, overview: '科幻剧集', vote: 8.7 },
  { title: '沙丘', year: '2021', type: '电影', media_source: 'tmdb', media_id: '2', number_of_seasons: null, poster: null, backdrop: null, overview: '沙丘简介', vote: 8.0 },
]
let subscribed = []

function respond(opts, status, envelope) {
  const body = JSON.stringify(envelope)
  setTimeout(() => opts.success({ statusCode: status, header: { 'content-type': 'application/json' }, data: body }), 5)
}
function authOk(opts) {
  const headers = opts.header || {}
  const auth = headers.Authorization || headers.authorization || ''
  return auth === 'Bearer tok123'
}
let wxCalls = 0
let linked = false
let loginFails = false
global.wx = {
  login(opts) {
    const code = `wx-temp-${++wxCalls}`
    setImmediate(() => loginFails ? opts.fail({errMsg: 'login:fail'}) : opts.success({code}))
  },
  getStorageSync(key) { return storage[key] },
  setStorageSync(key, val) { storage[key] = val },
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
      return respond(opts, 200, { success: true, data: { token: 'tok123', user: {...user, wechat_linked: true} } })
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
    if (p === '/api/me') return respond(opts, 200, { success: true, data: {...user, wechat_linked: linked}, message: 'ok' })
    if (p === '/api/subscriptions') return respond(opts, 200, { success: true, data: subs, message: 'ok' })
    if (p === '/api/emby/libraries') return respond(opts, 200, { success: true, data: servers, message: 'ok' })
    if (p === '/api/emby/latest') return respond(opts, 200, { success: true, data: { items: embyItems('最近'), keyword: null }, message: 'ok' })
    if (p === '/api/emby/items') return respond(opts, 200, { success: true, data: { items: embyItems('剧集'), total_count: 6, has_more: false, next_start_index: null, server: '家里 Emby', library_id: url.searchParams.get('library_id') }, message: 'ok' })
    if (p === '/api/emby/search') return respond(opts, 200, { success: true, data: { items: embyItems('搜索'), keyword: url.searchParams.get('keyword') }, message: 'ok' })
    if (p === '/api/media/search') return respond(opts, 200, { success: true, data: { items: candidates, keyword: payload.keyword }, message: 'ok' })
    if (p === '/api/media/subscribe') {
      subscribed.push(payload)
      return respond(opts, 200, { success: true, data: { added: true, exists: false, message: '订阅已添加' }, message: 'ok' })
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
let page = {
  data: { root: { id: 1, c: [] }, ov: [] },
  setData(d) { for (const [k, v] of Object.entries(d)) applyPath(this.data, k, v) },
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
function nodeText(node) {
  if (!node) return ''
  let out = ''
  if (node.t && node.t.runs) out += node.t.runs.map(r => r[0]).join('')
  if (node.c) for (const child of node.c) out += nodeText(child)
  return out
}
function flatten(node, acc = []) {
  if (!node) return acc
  acc.push(node)
  if (node.c) for (const child of node.c) flatten(child, acc)
  return acc
}
function pageText() { return flatten(page.data.root).map(nodeText).join('\n') }
function pressables() {
  return flatten(page.data.root).filter(n => n.p).map(n => ({ id: n.id, text: nodeText(n).trim(), y: (n.f || [0,0,0,0])[1], h: (n.f || [0,0,0,0])[3] }))
}
function findPressable(label, index = 0) {
  const matches = pressables().filter(n => n.text === label)
  assert(matches.length > index, `无法找到按钮「${label}」，当前按钮: ${JSON.stringify(pressables().filter(n=>n.text))}`)
  return matches[index]
}
async function waitFor(fn, message, timeout = 1500) {
  const start = Date.now()
  while (Date.now() - start < timeout) {
    try { if (fn()) return } catch {}
    await sleep(20)
  }
  throw new Error('等待超时: ' + message + ' 当前页面文本: ' + pageText().slice(0, 500))
}
async function press(label, index = 0) {
  const target = findPressable(label, index)
  app.event(target.id, 'onPress')
  await sleep(20)
}
const app = { event: null, text: null }

;(async () => {
  const running = await rt.start(page, host, path.join(project, 'nsh/app.wasm.br'))
  // rt.start returns app; page.setData is used; our running holds methods
  Object.assign(app, running)
  await waitFor(() => pageText().includes('使用绑定码登录'), '登录页')
  assert(pageText().includes('Emby 门户'))
  assert.strictEqual(wxCalls, 0)
  await press('微信一键登录')
  await waitFor(() => pageText().includes('请先输入公众号绑定码'), '未关联引导')
  // input binding
  const inputNode = flatten(page.data.root).find(n => n.k === 'input')
  assert(inputNode, '找不到绑定码输入框')
  app.text(inputNode.id, 'onChangeText', '123456')
  await sleep(30)
  await press('绑定微信并登录')
  await waitFor(() => pageText().includes('我的订阅'), '登录后订阅页')
  assert(linked && wxCalls === 2)
  assert(!JSON.stringify(storage).includes('wx-temp-'))
  await waitFor(() => pageText().includes('三体') && pageText().includes('沙丘2'), '订阅列表')
  assert(String(storage.__nsh_app_storage__ || '').includes('tok123') && String(storage.__nsh_app_storage__ || '').includes('emby_portal_token'), '登录 token 未写入存储: ' + JSON.stringify(storage))
  assert(pageText().includes('共 2 部订阅'))
  assert(pageText().includes('正在订阅'), '订阅状态未显示')
  assert(pageText().includes('已更新 25/30 集'), '订阅进度未显示')
  const images = flatten(page.data.root).filter(n => n.k === 'image')
  assert(images.some(n => n.im && n.im.src === 'https://example.com/p.jpg'), '海报图片节点未渲染')
  console.log('SUCCESS subscriptions')
  // Emby tab
  await press('媒体库')
  await waitFor(() => pageText().includes('最近入库') && pageText().includes('家里 Emby'), '媒体库初始页')
  await waitFor(() => pageText().includes('最近 1'), '最近入库内容')
  assert(pageText().includes('电影') && pageText().includes('电视剧'), '媒体库筛选 chip 未显示')
  assert(pageText().includes('已看 45%'), '播放进度未显示')
  const libRequestsBefore = requests.length
  await press('电视剧')
  await waitFor(() => pageText().includes('剧集 1'), '电视剧媒体库条目')
  assert(requests.some(r => r.path === '/api/emby/items' && r.url.includes('library_id=lib-tv')), '未请求 lib-tv')
  console.log('SUCCESS emby libraries')
  // Emby search via input submit
  const embyInput = flatten(page.data.root).find(n => n.k === 'input')
  assert(embyInput, '找不到媒体库搜索输入框')
  app.text(embyInput.id, 'onChangeText', '测试')
  await sleep(20)
  app.text(embyInput.id, 'onSubmitEditing', '测试')
  await waitFor(() => pageText().includes('在全部媒体库中搜索'), '媒体库搜索模式')
  await waitFor(() => pageText().includes('搜索 1'), '媒体库搜索结果')
  assert(requests.some(r => r.path === '/api/emby/search' && r.url.includes('keyword=%E6%B5%8B%E8%AF%95')), '未请求 emby/search')
  await press('返回媒体库')
  await waitFor(() => pageText().includes('剧集 1'), '返回媒体库列表')
  console.log('SUCCESS emby search')
  // Search tab
  const navSearch = pressables().filter(n => n.text === '搜索' && n.h > 20 && n.h < 40)
  assert(navSearch.length === 1, '找不到底部搜索导航: ' + JSON.stringify(pressables().filter(n => n.text === '搜索')))
  app.event(navSearch[0].id, 'onPress')
  await waitFor(() => pageText().includes('怎么用') && pageText().includes('搜索订阅'), '搜索页')
  assert(pageText().includes('三体') && pageText().includes('沙丘') && pageText().includes('繁花'), '快捷搜索芯片未显示')
  await press('三体')
  await waitFor(() => pageText().includes('找到 2 个结果'), '搜索结果')
  await waitFor(() => pageText().includes('选择季数') && pageText().includes('第 2 季'), '季数选择')
  assert(pageText().includes('搜索第') === false)
  await press('第 2 季')
  await sleep(20)
  await press('订阅第 2 季')
  await waitFor(() => pageText().includes('订阅已添加'), '订阅反馈')
  assert(subscribed.length === 1, '订阅请求数不对: ' + JSON.stringify(subscribed))
  assert(subscribed[0].season === 2 && subscribed[0].media_id === '1' && subscribed[0].type === '电视剧', '订阅请求参数不对: ' + JSON.stringify(subscribed[0]))
  // second candidate movie subscribe
  await press('添加订阅')
  await waitFor(() => pageText().includes('订阅已添加'), '电影订阅反馈')
  await sleep(40)
  assert(subscribed.length === 2, '电影订阅请求未发出: ' + JSON.stringify(subscribed))
  assert(subscribed[1].season === undefined || subscribed[1].season === null, '电影不应带 season: ' + JSON.stringify(subscribed[1]))
  console.log('SUCCESS search & subscribe')
  // Profile tab
  const navProfile = pressables().filter(n => n.text === '我的' && n.h > 20 && n.h < 40)
  assert(navProfile.length === 1)
  app.event(navProfile[0].id, 'onPress')
  await waitFor(() => pageText().includes('退出登录'), '我的页面')
  assert(pageText().includes('aBER') && pageText().includes('家里 Emby'), '用户信息未显示')
  await press('退出登录')
  await waitFor(() => pageText().includes('使用绑定码登录'), '退出后登录页')
  assert(!String(storage.__nsh_app_storage__ || '').includes('tok123'), '退出后 token 未清除: ' + JSON.stringify(storage))
  assert(requests.some(r => r.path === '/api/logout'), '未调用登出接口')
  console.log('SUCCESS profile & logout')
  assert(linked)
  await press('微信一键登录')
  await waitFor(() => pageText().includes('我的订阅'), '退出后免码登录')
  assert.strictEqual(wxCalls, 3)
  await press('我的')
  await press('解除微信关联')
  assert(linked)
  await press('确认解除')
  await waitFor(() => pageText().includes('微信一键登录'), '解除后回到登录页')
  assert(!linked && !storage.__nsh_app_storage__.includes('tok123'))
  loginFails = true
  const beforeFailure = requests.length
  await press('微信一键登录')
  await waitFor(() => pageText().includes('微信登录失败'), '微信不可用提示')
  assert.strictEqual(requests.length, beforeFailure)
  console.log('SUCCESS WeChat first link, passwordless login, unlink & failover')
  // wrong code error message
  const inputNode2 = flatten(page.data.root).find(n => n.k === 'input')
  app.text(inputNode2.id, 'onChangeText', '000000')
  await sleep(20)
  await press('仅用绑定码登录')
  await waitFor(() => pageText().includes('绑定码无效或已过期'), '错误绑定码提示')
  app.text(inputNode2.id, 'onChangeText', '123456')
  await press('仅用绑定码登录')
  await waitFor(() => pageText().includes('我的订阅'), '仅用绑定码登录')
  assert(!linked && wxCalls === 4)
  console.log('SUCCESS login error')
  const realErrors = errors.filter(e => e !== 'probe-import')
  if (realErrors.length) throw new Error('宿主错误: ' + realErrors.join('; '))
  console.log('ALL FLOW OK requests=' + requests.length)
  app.stop()
  process.exit(0)
})().catch(async e => {
  console.error('TEST FAILED:', e.stack || e)
  try { console.error('PAGE TEXT:', pageText().slice(0, 2000)) } catch {}
  try { console.error('ERRORS:', errors) } catch {}
  try { console.error('REQUESTS:', JSON.stringify(requests)) } catch {}
  process.exit(1)
})
