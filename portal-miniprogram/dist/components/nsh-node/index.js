// One view of the NSH app at the frame the engine laid it out at
// (`node.f`), with its decoration (`node.s`), its drawing (`node.cv`, a
// picture), its text's lines (`node.t`), an input's field (`node.in`)
// and its children: this component again
// (`index.json`). Taps on views that take presses and scrolls of scroll
// views go to the page as `nsh` events, which bubble across the
// components' boundaries (`composed`) to the page's one listener.

Component({
  options: { addGlobalClass: false },
  // `page`: the root of a pushed screen's page, at the page's origin.
  // `ox` / `oy`: parent's left/top border widths, converting NSH border-box
  // child frames into CSS padding-box positioning.
  properties: {
    node: Object,
    page: Boolean,
    ox: { type: Number, value: 0 },
    oy: { type: Number, value: 0 },
  },
  // Only push programmatic scroll offsets to <scroll-view> when node.so
  // actually changes; binding scroll-top="" directly causes WeChat to snap
  // the scroll view back to 0 whenever any descendant updates via setData.
  observers: {
    'node.so': function (so) {
      if (!so) return
      const prev = this._lastSo
      if (prev && prev[0] === so[0] && prev[1] === so[1] && !!prev[2] === !!so[2]) return
      this._lastSo = [so[0], so[1], !!so[2]]
      this.setData({ sl: so[0], st: so[1], sa: !!so[2] })
    },
  },
  lifetimes: {
    detached() {
      if (this._scrollTimer) {
        clearTimeout(this._scrollTimer)
        this._scrollTimer = null
      }
    },
  },
  methods: {
    send(detail) {
      this.triggerEvent('nsh', detail, { bubbles: true, composed: true })
    },
    onTap() {
      this.send({ kind: 'onPress', id: this.data.node.id })
    },
    onDockHover() {
      try {
        if (typeof wx !== 'undefined' && typeof wx.vibrateShort === 'function') {
          wx.vibrateShort({ type: 'light' })
        }
      } catch (_) {}
    },
    onDockSelect(e) {
      const idx = e && typeof e.index === 'number' ? e.index : -1
      const dk = this.data.node && this.data.node.dk
      if (!dk || !Array.isArray(dk.ids) || idx < 0 || idx >= dk.ids.length) return
      const id = dk.ids[idx]
      if (id != null) {
        this.send({ kind: 'onPress', id })
      }
    },
    onLongPress() {
      this.send({ kind: 'onLongPress', id: this.data.node.id })
    },
    onTouchStart() {
      this.send({ kind: 'onPressIn', id: this.data.node.id })
    },
    onTouchEnd() {
      this.send({ kind: 'onPressOut', id: this.data.node.id })
    },
    onInput(e) {
      this.send({ kind: 'onChangeText', id: this.data.node.id, text: e.detail.value })
    },
    onConfirm(e) {
      this.send({ kind: 'onSubmitEditing', id: this.data.node.id, text: e.detail.value })
    },
    onFocus() {
      this.send({ kind: 'onFocus', id: this.data.node.id })
    },
    onBlur(e) {
      const text = e && e.detail && typeof e.detail.value === 'string' ? e.detail.value : undefined
      this.send({ kind: 'onBlur', id: this.data.node.id, text })
    },
    emitScroll(x, y) {
      if (!this.data.node) return
      this._lastScrollSent = Date.now()
      this._lastScrollX = x
      this._lastScrollY = y
      this.send({ kind: 'scroll', id: this.data.node.id, x, y })
    },
    onScroll(e) {
      const d = (e && e.detail) || {}
      const x = Number(d.scrollLeft) || 0
      const y = Number(d.scrollTop) || 0
      this._lastScrollX = x
      this._lastScrollY = y
      const node = this.data.node || {}
      const vh = (node.f && node.f[3]) || 0
      const sh = Number(d.scrollHeight) || (node.cs && node.cs[1]) || 0
      const nearBottom = !node.h && sh > 0 && y + vh + 260 >= sh
      const now = Date.now()
      if (nearBottom || !this._lastScrollSent || now - this._lastScrollSent >= 100) {
        if (this._scrollTimer) {
          clearTimeout(this._scrollTimer)
          this._scrollTimer = null
        }
        this.emitScroll(x, y)
        return
      }
      if (!this._scrollTimer) {
        this._scrollTimer = setTimeout(() => {
          this._scrollTimer = null
          this.emitScroll(this._lastScrollX || 0, this._lastScrollY || 0)
        }, 100)
      }
    },
    onScrollToLower() {
      if (this._scrollTimer) {
        clearTimeout(this._scrollTimer)
        this._scrollTimer = null
      }
      const node = this.data.node || {}
      const f = node.f || [0, 0, 0, 0]
      const cs = node.cs || [f[2], f[3]]
      const x = node.h ? Math.max(this._lastScrollX || 0, cs[0] - f[2]) : (this._lastScrollX || 0)
      const y = node.h ? (this._lastScrollY || 0) : Math.max(this._lastScrollY || 0, cs[1] - f[3])
      this.emitScroll(x, y)
    },
  },
})
