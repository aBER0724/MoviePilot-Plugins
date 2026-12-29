// The Mini Program's side of nsh-platform-miniprogram, in the logic layer:
// loads the app's WebAssembly module (the engine and the app, NSH's core
// in Rust), gives it what it imports, runs it when it asks (`schedule`,
// `request_frame`), applies each commit to the tree the page draws
// (`tree.js`, `setData`) and hands the user's taps back as events.
//
// `start(page)` runs the app in `page`, a `Page` whose data has `root`
// (`pages/index/index.js`). Everything the Mini Program provides comes
// through `host`, so tests run it on Node with stand-ins.

'use strict'

const { Tree, ROOT_ID, STATE_PRESSED, STATE_FOCUSED } = require('./tree.js')
const canvases = require('./canvas.js')

/** The module the runner builds, in the package (brotli-compressed). */
const WASM_PATH = '/nsh/app.wasm.br'
/** The Mini Program storage key holding the app's key-value storage JSON. */
const STORAGE_KEY = '__nsh_app_storage__'

function utf8Decode(bytes) {
  let out = ''
  for (let i = 0; i < bytes.length; ) {
    const b = bytes[i++]
    let cp
    if (b < 0x80) cp = b
    else if (b < 0xe0) cp = ((b & 0x1f) << 6) | (bytes[i++] & 0x3f)
    else if (b < 0xf0) cp = ((b & 0x0f) << 12) | ((bytes[i++] & 0x3f) << 6) | (bytes[i++] & 0x3f)
    else
      cp =
        ((b & 0x07) << 18) | ((bytes[i++] & 0x3f) << 12) | ((bytes[i++] & 0x3f) << 6) | (bytes[i++] & 0x3f)
    out += String.fromCodePoint(cp)
  }
  return out
}

function utf8Encode(text) {
  const out = []
  for (const ch of text) {
    const cp = ch.codePointAt(0)
    if (cp < 0x80) out.push(cp)
    else if (cp < 0x800) out.push(0xc0 | (cp >> 6), 0x80 | (cp & 0x3f))
    else if (cp < 0x10000) out.push(0xe0 | (cp >> 12), 0x80 | ((cp >> 6) & 0x3f), 0x80 | (cp & 0x3f))
    else
      out.push(0xf0 | (cp >> 18), 0x80 | ((cp >> 12) & 0x3f), 0x80 | ((cp >> 6) & 0x3f), 0x80 | (cp & 0x3f))
  }
  return Uint8Array.from(out)
}

/** Rough text width when a real 2D canvas is unavailable (older base library). */
function estimateTextWidth(font, text) {
  const match = /([0-9.]+)px/.exec(font || '')
  const size = match ? parseFloat(match[1]) || 14 : 14
  let width = 0
  for (const ch of text || '') {
    const cp = ch.codePointAt(0)
    width += cp > 0x2e80 ? size : cp > 0x7f ? size * 0.62 : size * 0.55
  }
  return width
}

/** The Mini Program's APIs this runtime uses. */
function wxHost() {
  /* global wx, WXWebAssembly */
  // Keep the host usable on real devices with an older base library: every
  // optional capability degrades separately instead of failing the whole page.
  let measureContext = null
  let measureTried = false
  const measure = (font, text) => {
    if (!measureTried) {
      measureTried = true
      try {
        if (typeof wx.createOffscreenCanvas === 'function') {
          const canvas = wx.createOffscreenCanvas({ type: '2d', width: 1, height: 1 })
          measureContext = canvas && canvas.getContext ? canvas.getContext('2d') : null
        }
      } catch (_) {
        measureContext = null
      }
    }
    if (measureContext) {
      try {
        measureContext.font = font
        return measureContext.measureText(text).width
      } catch (_) {
        measureContext = null
      }
    }
    return estimateTextWidth(font, text)
  }
  const started = Date.now()
  return {
    instantiate: (path, imports) => {
      if (typeof WXWebAssembly === 'undefined' || !WXWebAssembly || typeof WXWebAssembly.instantiate !== 'function') {
        return Promise.reject(new Error('当前微信版本不支持 WXWebAssembly（需要基础库 2.14.0 及以上，请升级微信后重试）'))
      }
      return WXWebAssembly.instantiate(path, imports)
    },
    measure,
    device() {
      let info = {}
      let sys = {}
      try {
        if (typeof wx.getWindowInfo === 'function') info = wx.getWindowInfo() || {}
        else if (typeof wx.getSystemInfoSync === 'function') info = wx.getSystemInfoSync() || {}
      } catch (_) {
        info = {}
      }
      let appBase = {}
      try {
        appBase = typeof wx.getAppBaseInfo === 'function' ? wx.getAppBaseInfo() || {} : {}
      } catch (_) {
        appBase = {}
      }
      let device = {}
      try {
        device = typeof wx.getDeviceInfo === 'function' ? wx.getDeviceInfo() || {} : {}
      } catch (_) {
        device = {}
      }
      if (!info.windowWidth || !device.platform || !appBase.theme) {
        try {
          if (typeof wx.getSystemInfoSync === 'function') sys = wx.getSystemInfoSync() || {}
        } catch (_) {
          sys = {}
        }
      }
      const merged = Object.assign({}, sys, info)
      const theme = appBase.theme || sys.theme || 'light'
      return {
        width: merged.windowWidth || merged.screenWidth || 375,
        height: merged.windowHeight || merged.screenHeight || 667,
        pixelRatio: merged.pixelRatio || 2,
        dark: theme === 'dark',
        os: osOf(device.platform || sys.platform || '', device.system || sys.system || ''),
      }
    },
    // Each returns a function that stops listening.
    onThemeChange: (f) => {
      if (!wx.onThemeChange) return () => {}
      wx.onThemeChange(f)
      return () => wx.offThemeChange && wx.offThemeChange(f)
    },
    onResize: (f) => {
      if (!wx.onWindowResize) return () => {}
      wx.onWindowResize(f)
      return () => wx.offWindowResize && wx.offWindowResize(f)
    },
    now: () => Date.now() - started,
    setTimeout: (f, ms) => setTimeout(f, ms),
    clearTimeout: (t) => clearTimeout(t),
    navigateTo: (url) => new Promise((resolve) => wx.navigateTo({ url, complete: resolve })),
    navigateBack: (delta) => new Promise((resolve) => wx.navigateBack({ delta, complete: resolve })),
    setTitle: (title) => wx.setNavigationBarTitle({ title }),
    // One canvas for every drawing: each is drawn, read and shown at once.
    offscreenCanvas: (() => {
      let canvas = null
      return () => {
        if (canvas) return canvas
        try {
          if (typeof wx.createOffscreenCanvas === 'function') {
            canvas = wx.createOffscreenCanvas({ type: '2d', width: 1, height: 1 })
          }
        } catch (_) {
          canvas = null
        }
        return canvas
      }
    })(),
    error: (message) => console.error(message),
    log: (level, message) => (level <= 2 ? console.warn(message) : console.log(message)),
  }
}

/**
 * NSH's OS of `wx.getDeviceInfo()`'s `platform` (`ios`, `android`, `mac`,
 * `windows`, `ohos`, ...; `devtools` in WeChat DevTools, whose `system`
 * names the simulated device's, `"iOS 17.0"`).
 */
function osOf(platform = '', system = '') {
  const name = platform === 'devtools' ? system.split(' ')[0].toLowerCase() : platform
  if (name === 'android' || name === 'ohos') return 'android'
  if (name === 'mac' || name === 'macos') return 'macos'
  if (name === 'windows') return 'windows'
  if (name === 'linux') return 'linux'
  return 'ios'
}

/** The code of an OS for the module (`ffi.rs`, `os_of`). */
const OS_CODES = { ios: 0, android: 1, macos: 2, windows: 3, linux: 4 }

/** Seconds east of UTC of local time at `ms` (NSH's `local_offset`). */
function localOffset(ms) {
  return -new Date(ms).getTimezoneOffset() * 60
}

/**
 * Starts the app in `page`; resolves to the running app (`event`,
 * `scroll`, `stop`).
 */
function start(page, host = wxHost(), path = WASM_PATH) {
  const tree = new Tree()
  let exports = null
  let pumpTimer = null
  let frameTimer = null
  let stopped = false
  const bootErrors = []
  const stats = { batches: 0, ops: 0, flushes: 0, lastError: '', initResult: null, startResult: null,
    probeState: '', probeAdd: null, probe3: null, probe5: null, stage: null, initStage: null,
    importProbe: null, bootNote: '', memLog: '', dbg: '' }
  try { page.__nshStats = stats } catch (_) {}
  const httpTasks = new Map()
  let storage = {}
  try {
    const raw = wx.getStorageSync(STORAGE_KEY)
    if (raw && typeof raw === 'object') storage = raw
    else if (typeof raw === 'string' && raw) storage = JSON.parse(raw)
  } catch (e) {
    storage = {}
  }
  const saveStorage = () => {
    try {
      wx.setStorageSync(STORAGE_KEY, JSON.stringify(storage))
    } catch (e) {
      host.error('nsh storage write failed: ' + (e && e.message ? e.message : e))
    }
  }
  // What the batches of one turn change, sent to the render layer in one
  // `setData` when the turn ends: a pump commits several batches, and each
  // `setData` crosses to the render layer.
  const ratio = host.device().pixelRatio || 2
  let flushQueued = false
  // The Mini Program's pages: the root's (`page`), then one per screen
  // pushed over a stack's first (`Tree.pages`), by the screen's id once it
  // loaded (`attach`). `opened`: the pushed screens the Mini Program
  // navigated to, bottom to top; `leaving`: the ones the app popped, whose
  // pages are going back.
  const pages = new Map([[ROOT_ID, page]])
  const opened = []
  const leaving = new Set()
  // Screens the user went back from, until the app removes them: never
  // navigated to again meanwhile.
  const dismissed = new Set()
  let navigating = Promise.resolve()
  const top = () => pages.get(opened.length ? opened[opened.length - 1] : ROOT_ID)
  // The root's page draws the root's views itself: only modals are over
  // it; a pushed screen's page draws every overlay.
  const showOverlays = (target) => {
    if (target) target.setData({ ov: target === page ? tree.modals : tree.overlays() })
  }
  // Pages follow the app's stacks: screens pushed are navigated to, the
  // ones it popped are gone back from (in order, one navigation at a time).
  const syncPages = () => {
    const all = tree.pages()
    const live = new Set(all)
    for (const id of dismissed) if (!live.has(id)) dismissed.delete(id)
    const want = all.filter((id) => !dismissed.has(id))
    let common = 0
    while (common < opened.length && common < want.length && opened[common] === want[common]) common++
    const back = opened.length - common
    if (back > 0) {
      const gone = opened.splice(common, back)
      for (const id of gone) leaving.add(id)
      navigating = navigating.then(() => host.navigateBack(back))
    }
    for (const id of want.slice(common)) {
      opened.push(id)
      navigating = navigating.then(() => host.navigateTo(`/pages/index/index?screen=${id}`))
    }
  }
  const flush = () => {
    flushQueued = false
    if (stopped) return
    const { pages: changes, overlays, titles } = tree.take()
    stats.flushes += 1
    for (const [id, data] of changes) {
      const target = pages.get(id)
      if (target && Object.keys(data).length > 0) {
        try {
          target.setData(data)
        } catch (error) {
          stats.lastError = 'setData: ' + ((error && (error.errMsg || error.message)) || String(error))
        }
      }
    }
    if (overlays) showOverlays(top())
    const topId = opened.length ? opened[opened.length - 1] : null
    for (const [id, title] of titles) {
      // The navigation bar shows the top page's title.
      if (id === topId || (topId == null && !tree.isPage(id))) host.setTitle(title)
    }
    syncPages()
  }
  // A batch's operations: the tree takes them now, the pages at the end of
  // the turn (one setData per page however many batches came).
  const apply = (ops) => {
    stats.batches += 1
    stats.ops += Array.isArray(ops) ? ops.length : 0
    tree.add(ops)
    if (tree.redraw.size > 0) {
      canvases.render(tree, tree.redraw, ratio, host.offscreenCanvas, (id, url) => tree.update(id, 'cv', url))
      tree.redraw.clear()
    }
    queueFlush()
  }
  const queueFlush = () => {
    if (!flushQueued) {
      flushQueued = true
      Promise.resolve().then(flush)
    }
  }
  const read = (ptr, len) => utf8Decode(new Uint8Array(exports.memory.buffer, ptr, len))
  const imports = {
    nsh: {
      now_ms: () => host.now(),
      date_now_ms: () => Date.now(),
      local_offset: localOffset,
    },
    nsh_mp: {
      submit(ptr, len) {
        apply(JSON.parse(read(ptr, len)))
      },
      request_frame() {
        if (frameTimer != null || stopped) return
        frameTimer = host.setTimeout(() => {
          frameTimer = null
          if (!stopped) exports.nsh_mp_frame()
        }, 16)
      },
      schedule(ms) {
        if (pumpTimer != null) host.clearTimeout(pumpTimer)
        pumpTimer = null
        if (ms < 0 || stopped) return
        pumpTimer = host.setTimeout(() => {
          pumpTimer = null
          if (!stopped) exports.nsh_mp_pump()
        }, Math.max(0, Math.ceil(ms)))
      },
      report_error: (ptr, len) => {
        const message = read(ptr, len)
        bootErrors.push(message)
        host.error(message)
      },
      measure_text: (fp, fl, tp, tl) => host.measure(read(fp, fl), read(tp, tl)),
      log: (level, ptr, len) => host.log(level, read(ptr, len)),
      http_start(id, methodPtr, methodLen, urlPtr, urlLen, headersPtr, headersLen, bodyPtr, bodyLen, follow) {
        if (stopped) return
        const method = read(methodPtr, methodLen)
        const url = read(urlPtr, urlLen)
        const headerPairs = JSON.parse(read(headersPtr, headersLen) || '[]')
        const header = {}
        for (const [k, v] of headerPairs) header[k] = v
        const body =
          bodyLen > 0 ? utf8Decode(new Uint8Array(exports.memory.buffer, bodyPtr, bodyLen)) : undefined
        // Only an explicit opt-in POST can request a temporary WeChat code.
        // Keep it in the logic layer, never in page data or persistent storage.
        const withLogin = header['X-NSH-Wx-Login'] === '1'
        delete header['X-NSH-Wx-Login']
        httpTasks.set(id, null)
        const finish = (ok, status, headers, data, error) => {
          // A synchronous host error must not re-enter an active WASM pump.
          Promise.resolve().then(() => {
            if (!stopped && httpTasks.delete(id)) finishHttp(id, ok, status, url, headers, data, error)
          })
        }
        const send = (data) => {
          if (stopped || !httpTasks.has(id)) return
          try {
            const task = wx.request({
              url, method, header, data, dataType: 'text', responseType: 'text', timeout: 30000,
              success(res) {
                finish(true, res.statusCode, res.header || {}, typeof res.data === 'string' ? res.data : JSON.stringify(res.data || ''), '')
              },
              fail(err) { finish(false, 0, {}, '', (err && err.errMsg) || 'network request failed') },
            })
            httpTasks.set(id, task)
          } catch (_) {
            finish(false, 0, {}, '', '网络请求失败')
          }
        }
        if (!withLogin) return send(body)
        const fail = () => finish(false, 0, {}, '', '微信登录失败，请重试或仅用绑定码登录')
        if (method !== 'POST' || !url.startsWith('https://') || typeof wx.login !== 'function') return fail()
        try {
          const payload = JSON.parse(body || '{}')
          wx.login({
            timeout: 10000,
            success(res) {
              if (!res || !res.code) return fail()
              payload.js_code = res.code
              send(JSON.stringify(payload))
            },
            fail,
          })
        } catch (_) { fail() }
      },
      http_cancel(id) {
        const task = httpTasks.get(id)
        httpTasks.delete(id)
        if (task && typeof task.abort === 'function') task.abort()
      },
      storage_write(op, keyPtr, keyLen, valuePtr, valueLen) {
        const key = read(keyPtr, keyLen)
        const value = read(valuePtr, valueLen)
        if (op === 2) storage = {}
        else if (op === 1) delete storage[key]
        else storage[key] = value
        saveStorage()
      },
    },
  }
  const withString = (text, f) => {
    const bytes = utf8Encode(text)
    const ptr = exports.nsh_mp_alloc(bytes.length)
    new Uint8Array(exports.memory.buffer, ptr, bytes.length).set(bytes)
    try {
      f(ptr, bytes.length)
    } finally {
      exports.nsh_mp_free(ptr, bytes.length)
    }
  }
  const finishHttp = (id, ok, status, url, headers, body, error) => {
    if (!exports || stopped) return
    const headerJson = JSON.stringify(Object.entries(headers || {}))
    const bodyBytes = utf8Encode(body || '')
    const errorBytes = utf8Encode(error || '')
    const headerBytes = utf8Encode(headerJson)
    const urlBytes = utf8Encode(url || '')
    const hPtr = exports.nsh_mp_alloc(headerBytes.length)
    new Uint8Array(exports.memory.buffer, hPtr, headerBytes.length).set(headerBytes)
    const uPtr = exports.nsh_mp_alloc(urlBytes.length)
    new Uint8Array(exports.memory.buffer, uPtr, urlBytes.length).set(urlBytes)
    const bPtr = exports.nsh_mp_alloc(bodyBytes.length)
    new Uint8Array(exports.memory.buffer, bPtr, bodyBytes.length).set(bodyBytes)
    const ePtr = exports.nsh_mp_alloc(errorBytes.length)
    new Uint8Array(exports.memory.buffer, ePtr, errorBytes.length).set(errorBytes)
    try {
      exports.nsh_mp_http_done(
        id,
        ok ? 1 : 0,
        status || 0,
        uPtr,
        urlBytes.length,
        hPtr,
        headerBytes.length,
        bPtr,
        bodyBytes.length,
        ePtr,
        errorBytes.length,
      )
    } finally {
      exports.nsh_mp_free(hPtr, headerBytes.length)
      exports.nsh_mp_free(uPtr, urlBytes.length)
      exports.nsh_mp_free(bPtr, bodyBytes.length)
      exports.nsh_mp_free(ePtr, errorBytes.length)
    }
  }
  // Width, height and ratio are passed as integers scaled by 100: real
  // WeChat WXWebAssembly runtimes can mis-marshal exported f32 parameters.
  const fixed = (value) => Math.round((Number(value) || 0) * 100)
  const device = () => {
    const d = host.device()
    return [fixed(d.width), fixed(d.height), fixed(d.pixelRatio), d.dark ? 1 : 0, OS_CODES[d.os] || 0]
  }
  // Exported wasm functions read their numeric parameters from linear memory:
  // some real WeChat runtimes mis-marshal multi-argument / f32 exports.
  const callWithParams = (values, fn) => {
    const ptr = exports.nsh_mp_alloc(values.length * 4)
    new Int32Array(exports.memory.buffer, ptr, values.length).set(values)
    try {
      return fn(ptr)
    } finally {
      exports.nsh_mp_free(ptr, values.length * 4)
    }
  }
  let instantiating
  try {
    instantiating = host.instantiate(path, imports)
  } catch (error) {
    instantiating = Promise.reject(error)
  }
  return Promise.resolve(instantiating).then((result) => {
    exports = (result.instance || result).exports
    withString(JSON.stringify(storage), (ptr, len) => exports.nsh_mp_set_storage(ptr, len))
    stats.initResult = exports.nsh_mp_init()
    if (exports.nsh_mp_probe_stage) stats.initStage = exports.nsh_mp_probe_stage()
    if (exports.nsh_mp_probe_import) {
      try {
        stats.importProbe = exports.nsh_mp_probe_import()
      } catch (error) {
        stats.importProbe = 'err:' + ((error && (error.message || error.errMsg)) || error)
      }
    }
    if (exports.nsh_mp_probe_add) {
      stats.probeAdd = exports.nsh_mp_probe_add(20, 22)
      if (exports.nsh_mp_probe3) stats.probe3 = exports.nsh_mp_probe3(1, 2, 3)
      if (exports.nsh_mp_probe5) stats.probe5 = exports.nsh_mp_probe5(1, 2, 3, 4, 5)
      if (exports.nsh_mp_probe_state) {
        stats.probeState = exports.nsh_mp_probe_state() + ',' + exports.nsh_mp_probe_state()
      }
    }
    const startResult = callWithParams(device(), (ptr) => exports.nsh_mp_start(ptr))
    stats.startResult = startResult
    if (exports.nsh_mp_probe_stage) stats.stage = exports.nsh_mp_probe_stage()
    stats.bootNote = bootErrors.length ? bootErrors.join('|').slice(0, 80) : ''
    if (startResult !== 1) {
      const log = []
      const dbgOnly = []
      const probe = (label, fn) => { try { log.push(label + ':' + fn()) } catch (_) { log.push(label + ':E') } }
      const probe0 = (label, fn) => { try { dbgOnly.push(label + ':' + fn()) } catch (_) { dbgOnly.push(label + ':E') } }
      if (exports.nsh_mp_probe_grow) {
        probe('g1', () => exports.nsh_mp_probe_grow(1))
        probe('g4', () => exports.nsh_mp_probe_grow(4))
        probe('g16', () => exports.nsh_mp_probe_grow(16))
      }
      if (exports.nsh_mp_probe_alloc) {
        for (const kb of [16, 64, 128, 256, 512]) probe('a' + kb, () => exports.nsh_mp_probe_alloc(kb))
      }
      log.push('pg' + Math.round(exports.memory.buffer.byteLength / 65536))
      stats.memLog = log.join(',')
      if (exports.nsh_mp_probe_app_stage) probe0('regst', () => exports.nsh_mp_probe_app_stage())
      stats.dbg = dbgOnly.join(',')
      const reasons = {
        101: '应用状态未保留（init 后丢失）',
        102: '应用未注册（nsh_mp_init 未执行）',
        103: '引擎启动失败',
        104: '启动参数为空',
        105: '应用工厂返回空',
      }
      const known = reasons[startResult]
      const detail = known || (bootErrors.length ? bootErrors.join('；') : '未知错误码')
      throw new Error(`the app did not start（code=${startResult}：${detail}）`)
    }
    const update = () => !stopped && callWithParams(device(), (ptr) => exports.nsh_mp_device(ptr))
    const unlisten = [host.onThemeChange(update), host.onResize(update)]
    const app = {
      tree,
      /** Applies operations as if a batch had sent them (tests). */
      apply,
      /** The page of pushed screen `id` loaded (`pages/index`): it shows
       * the screen, and the overlays while it is on top. */
      attach(target, id) {
        pages.set(id, target)
        const screen = tree.nodes.get(id)
        target.setData({ root: screen || { id, c: [] }, ov: tree.overlays() })
        if (screen && screen.title) host.setTitle(screen.title)
      },
      /** The page of pushed screen `id` unloaded: the user went back
       * (the navigation bar's back button, a swipe, Android's back), unless
       * the app popped it. */
      detach(id) {
        pages.delete(id)
        if (leaving.delete(id)) return
        const i = opened.indexOf(id)
        if (i >= 0) for (const gone of opened.splice(i)) dismissed.add(gone)
        else dismissed.add(id)
        this.event(id, 'onBackRequest')
        this.event(id, 'onDismiss')
      },
      /** An event on view `id`: `onPress`, `onPressIn`, `onPressOut`,
       * `onLongPress`, an input's `onFocus` and `onBlur`. */
      event(id, name) {
        // The user's focus changes are the field's own: `fo` follows them,
        // so the app's next `focus()` changes it again.
        if (name === 'onFocus' || name === 'onBlur') {
          tree.update(id, 'fo', name === 'onFocus')
          queueFlush()
          this.state(id, STATE_FOCUSED, name === 'onFocus')
        }
        if (name === 'onPressIn' || name === 'onPressOut') this.state(id, STATE_PRESSED, name === 'onPressIn')
        // Touches on a view that only tracks its pressed state.
        if (name === 'onPressIn' || name === 'onPressOut') {
          const node = tree.nodes.get(id)
          if (!node || !node.io) return
        }
        if (!stopped) withString(name, (ptr, len) => exports.nsh_mp_event(id, ptr, len))
      },
      /** Input `id`: the user edited it (`onChangeText`) or pressed its
       * return key (`onSubmitEditing`); `text` is its whole text. */
      text(id, name, text) {
        if (stopped) return
        const count = name === 'onChangeText' ? tree.edited(id, text) : tree.edits.get(id) || 0
        withString(name, (np, nl) =>
          withString(text, (tp, tl) => exports.nsh_mp_text(id, np, nl, tp, tl, count)),
        )
      },
      /** View `id` entered or left `state` (a `tailwind::state` bit). */
      state(id, state, on) {
        const states = tree.state(id, state, on)
        if (states != null && !stopped) exports.nsh_mp_states(id, states)
      },
      /** Scroll view `id` is at `(x, y)`. */
      scroll(id, x, y) {
        tree.scrolled(id, x, y)
        if (!stopped) exports.nsh_mp_scroll(id, fixed(x), fixed(y))
      },
      stop() {
        stopped = true
        for (const off of unlisten) if (typeof off === 'function') off()
        if (pumpTimer != null) host.clearTimeout(pumpTimer)
        if (frameTimer != null) host.clearTimeout(frameTimer)
        if (current === app) current = null
      },
    }
    current = app
    return app
  })
}

/** The running app, which the pages of pushed screens attach to. */
let current = null
const running = () => current

module.exports = { start, running, osOf, utf8Decode, utf8Encode }
