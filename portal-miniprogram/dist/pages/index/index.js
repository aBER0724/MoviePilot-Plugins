// A page of the NSH app. The first shows NSH's root view, and starts the
// app (`nsh/nsh-mp.js`), which keeps `root` up to date; each screen the
// app pushes over a stack's first opens this page again with the screen's
// id (`?screen=`), showing that screen, so the Mini Program's navigation
// bar, back button and gestures go back from it. The top page also shows
// the views over the app in the root (`ov`: popups, modals). Taps and
// scrolls of the views come back as `nsh` events of the `nsh-node`
// components.
const { start, running } = require('../../nsh/nsh-mp.js')

function startErrorText(error) {
  if (!error) return '未知错误'
  if (typeof error === 'string') return error
  return error.errMsg || error.message || String(error)
}

function startEnvText() {
  const parts = []
  try {
    const base = typeof wx.getAppBaseInfo === 'function' ? wx.getAppBaseInfo() || {} : (wx.getSystemInfoSync ? wx.getSystemInfoSync() : {})
    const device = typeof wx.getDeviceInfo === 'function' ? wx.getDeviceInfo() || {} : base || {}
    if (base.SDKVersion) parts.push(`基础库 ${base.SDKVersion}`)
    if (base.version) parts.push(`微信 ${base.version}`)
    if (device.platform) parts.push(`${device.platform}${device.system ? ' ' + device.system : ''}`)
    parts.push(typeof WXWebAssembly === 'undefined' ? '无 WXWebAssembly' : 'WXWebAssembly 可用')
  } catch (_) {}
  return parts.join(' · ')
}

Page({
  data: { root: { id: 1, c: [] }, ov: [], screen: false, booting: false, bootError: '', bootEnv: '' },

  onLoad(query) {
    if (query && query.screen) {
      this.screen = Number(query.screen)
      this.app = running()
      this.setData({ screen: true })
      if (this.app) this.app.attach(this, this.screen)
      return
    }
    this.boot()
  },

  boot() {
    // Startup failures stay visible on the page instead of a blank white screen.
    this.setData({ root: { id: 1, c: [] }, ov: [], booting: true, bootError: '', bootEnv: '' })
    const failed = (error) => {
      console.error('nsh: the app did not start', error)
      this.app = null
      this.setData({
        booting: false,
        bootError: startErrorText(error),
        bootEnv: startEnvText(),
      })
    }
    try {
      start(this)
        .then((app) => {
          this.app = app
          this.setData({ booting: false })
        })
        .catch(failed)
    } catch (error) {
      failed(error)
    }
  },

  onRetry() {
    if (this.app) {
      try { this.app.stop() } catch (_) {}
      this.app = null
    }
    this.boot()
  },

  onUnload() {
    if (!this.app) return
    if (this.screen != null) this.app.detach(this.screen)
    else this.app.stop()
  },

  onNsh(e) {
    if (!this.app) return
    const { kind, id, x, y, text } = e.detail
    if (kind === 'scroll') this.app.scroll(id, x, y)
    else if (kind === 'onChangeText' || kind === 'onSubmitEditing') this.app.text(id, kind, text)
    else {
      if (kind === 'onBlur' && typeof text === 'string' && (this.app.tree.typed.get(id) || '') !== text) {
        this.app.text(id, 'onChangeText', text)
      }
      this.app.event(id, kind)
    }
  },
})
