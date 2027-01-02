// The tree of views the render layer draws, kept in the logic layer as
// plain objects, and the `setData` paths that bring the render layer up to
// date after each batch of operations (`crates/nsh-miniprogram/
// src/encode.rs` lists them).
//
// A node is `{ id, k, f, s, c, ... }`: default falsy/null fields are omitted
// so `setData` JSON stays compact, unchanged fields are skipped, and tail
// appends emit element paths instead of replacing the entire `.c` array.

'use strict'

/** NSH's root view (`nsh_core::ROOT_ID`). */
const ROOT_ID = 1

/** Where modals are drawn: over the top page (`overlays`). */
const MODALS = 'modals'

/** The bits of op `e` (`encode::events`). */
const PRESS = 1
const PRESS_IN_OUT = 2
const LONG_PRESS = 4
const SCROLL = 8

/** `nsh_core::tailwind::state` bits the field reports. */
const STATE_PRESSED = 1
const STATE_FOCUSED = 4

function node(id, kind) {
  return { id, k: kind, f: [0, 0, 0, 0], s: '', c: [] }
}

function sameValue(a, b) {
  if (a === b) return true
  if (a == null || b == null) return false
  if (Array.isArray(a) && Array.isArray(b)) {
    if (a.length !== b.length) return false
    for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return false
    return true
  }
  if (typeof a === 'object' && typeof b === 'object') {
    if ('src' in a && 'src' in b) return a.src === b.src && a.mode === b.mode
    if ('runs' in a && 'runs' in b) {
      if (a.x !== b.x || a.y !== b.y) return false
      if (a.runs.length !== b.runs.length || a.styles.length !== b.styles.length) return false
      return JSON.stringify(a) === JSON.stringify(b)
    }
    if ('active' in a && 'active' in b && 'ids' in a && 'ids' in b) {
      return (
        a.active === b.active &&
        a.dark === b.dark &&
        a.left === b.left &&
        a.w === b.w &&
        a.h === b.h &&
        a.ids.length === b.ids.length &&
        a.ids.every((v, i) => v === b.ids[i])
      )
    }
  }
  return false
}

function isDockTrack(n) {
  if (!n || n.k !== 'view' || !n.c || n.c.length !== 5) return false
  const pill = n.c[0]
  if (!pill || pill.p || typeof pill.s !== 'string' || pill.s.indexOf('transition-property:transform') < 0) return false
  return !!(n.c[1].p && n.c[2].p && n.c[3].p && n.c[4].p)
}

function parseDockActive(css, slotW) {
  const m = /translateX\((-?\d+(?:\.\d+)?)(%|px)\)/.exec(css || '')
  if (!m) return 0
  const v = Number(m[1])
  const idx = m[2] === '%' ? Math.round(v / 100) : (slotW > 0 ? Math.round(v / slotW) : 0)
  return idx < 0 ? 0 : idx > 3 ? 3 : idx
}

class Tree {
  constructor() {
    this.root = node(ROOT_ID, 'view')
    this.nodes = new Map([[ROOT_ID, this.root]])
    // Kept apart from the nodes, which `setData` copies whole.
    this.parents = new Map()
    // What canvases draw (`cv`): drawn in the logic layer, never sent to
    // the render layer, whose nodes only say they have one (`cv: true`).
    this.drawings = new Map()
    /** The states the core tracks by view (`tailwind::state` bits), and
     * the ones each view shows. */
    this.tracked = new Map()
    this.states = new Map()
    /** Inputs' edits by the user (counts), current text, and last value sent via setData. */
    this.edits = new Map()
    this.typed = new Map()
    this.sentV = new Map()
    /** Scroll views' offsets, as last scrolled. */
    this.offsets = new Map()
    // Canvases whose drawing changed in the last batch.
    this.redraw = new Set()
    // A stack's screens, bottom to top. The stack's node shows only the
    // first: each screen over it is the root of a page of its own
    // (`pages`), which the Mini Program pushes with its navigation.
    this.screens = new Map()
    // Modals (dialogs, sheets), wherever the app placed them: shown over
    // the top page, as the native platforms show them in a window of
    // their own, never inside the view that holds them.
    this.modals = []
    // Cached floating Liquid Glass Dock track id (if mounted).
    this.dockId = null
  }

  /** Whether `id` is a screen pushed over its stack's first: a page root. */
  isPage(id) {
    const parentId = this.parents.get(id)
    const screens = parentId != null && this.screens.get(parentId)
    return !!screens && screens.findIndex((n) => n.id === id) > 0
  }

  /** The pages over the root's, bottom to top: pushed screens' ids. */
  pages() {
    const out = []
    const visit = (n) => {
      const screens = this.screens.get(n.id)
      if (screens) {
        screens.forEach((screen, i) => {
          if (i > 0) out.push(screen.id)
          visit(screen)
        })
        return
      }
      for (const child of n.c) visit(child)
    }
    visit(this.root)
    return out
  }

  /** The views over the app's content in the root (overlays, modals),
   * which the top page shows. */
  overlays() {
    return this.root.c.slice(1).concat(this.modals)
  }

  /**
   * Applies one batch's operations; returns the `setData` object that
   * updates the render layer (empty when nothing it shows changed).
   */
  apply(ops) {
    this.add(ops)
    return this.take().pages.get(ROOT_ID) || {}
  }

  ensureChanges() {
    if (!this.changes) {
      this.changes = { structure: new Set(), appends: new Map(), fields: new Map() }
    }
    return this.changes
  }

  /**
   * Applies one batch's operations, keeping what changed for `take`: the
   * batches of a turn go to the render layer together, with paths
   * computed once the tree is as the last one left it.
   */
  add(ops) {
    const { structure, appends, fields } = this.ensureChanges()
    const touch = (id, field) => {
      if (!fields.has(id)) fields.set(id, new Set())
      fields.get(id).add(field)
    }
    for (const op of ops) {
      const id = op[1]
      switch (op[0]) {
        case 'c':
          this.nodes.set(id, node(id, op[2]))
          break
        case 'i': {
          const parent = this.nodes.get(id)
          const child = this.nodes.get(op[2])
          if (!parent || !child) break
          this.detach(child, structure, appends)
          if (child.k === 'modal') {
            this.modals.push(child)
            this.parents.set(child.id, parent.id)
            structure.add(MODALS)
            break
          }
          const list = parent.k === 'stack' ? this.stackScreens(parent.id) : parent.c
          const before = op[3] == null ? -1 : list.findIndex((n) => n.id === op[3])
          if (before < 0) {
            if (parent.k !== 'stack' && !structure.has(parent.id)) {
              if (!appends.has(parent.id)) appends.set(parent.id, list.length)
            } else {
              appends.delete(parent.id)
              structure.add(parent.id)
            }
            list.push(child)
          } else {
            list.splice(before, 0, child)
            appends.delete(parent.id)
            structure.add(parent.id)
          }
          this.parents.set(child.id, parent.id)
          if (parent.k === 'stack') {
            parent.c = list.slice(0, 1)
            appends.delete(parent.id)
            structure.add(parent.id)
          }
          break
        }
        case 'r': {
          const child = this.nodes.get(id)
          if (child) this.detach(child, structure, appends)
          break
        }
        case 'd': {
          const child = this.nodes.get(id)
          if (child) this.detach(child, structure, appends)
          if (this.dockId === id) this.dockId = null
          this.nodes.delete(id)
          this.drawings.delete(id)
          this.offsets.delete(id)
          this.edits.delete(id)
          this.tracked.delete(id)
          this.states.delete(id)
          this.typed.delete(id)
          this.sentV.delete(id)
          fields.delete(id)
          appends.delete(id)
          break
        }
        case 'f':
          this.set(id, 'f', [op[2], op[3], op[4], op[5]], touch)
          if (this.drawings.has(id)) this.redraw.add(id)
          break
        case 's': {
          this.set(id, 's', op[2], touch)
          const bo = op[3] || null
          this.set(id, 'bo', bo, touch)
          break
        }
        case 't':
          this.set(id, 't', op[2], touch)
          break
        case 'e': {
          const bits = op[2]
          this.set(id, 'p', (bits & PRESS) !== 0, touch)
          this.set(id, 'io', (bits & PRESS_IN_OUT) !== 0, touch)
          this.set(id, 'lp', (bits & LONG_PRESS) !== 0, touch)
          this.set(id, 'sc', (bits & SCROLL) !== 0, touch)
          break
        }
        case 'sc':
          this.set(id, 'h', op[2], touch)
          break
        case 'ss':
          this.set(id, 'cs', [op[2], op[3]], touch)
          break
        case 'ts': {
          // States the core tracks: the field reports presses (`tp`); the
          // runtime reports an input's focus.
          this.tracked.set(id, op[2])
          this.set(id, 'tp', (op[2] & STATE_PRESSED) !== 0, touch)
          break
        }
        case 'in':
          this.set(id, 'in', op[2], touch)
          break
        case 'iv': {
          // A value the app set before the user's latest edit is stale; one
          // equal to what the field shows is not sent again (which would
          // move the caret).
          const [, , text, count] = op
          if (count < (this.edits.get(id) || 0)) break
          if (this.typed.get(id) === text) break
          this.typed.set(id, text)
          this.set(id, 'v', text, touch)
          break
        }
        case 'ic':
          this.set(id, 'ic', [op[2], op[3], op[4], op[5]], touch)
          break
        case 'fo':
          this.set(id, 'fo', op[2], touch)
          break
        case 'a':
          // Animated properties, over the style's.
          this.set(id, 'a', op[2], touch)
          break
        case 'st':
          this.scrollTo(id, op[2], op[3], op[4], touch)
          break
        case 'sb': {
          const [x, y] = this.offsets.get(id) || [0, 0]
          this.scrollTo(id, x + op[2], y + op[3], false, touch)
          break
        }
        case 'cv':
          this.drawings.set(id, op[2])
          this.redraw.add(id)
          break
        case 'scr': {
          const screen = this.nodes.get(id)
          if (!screen) break
          const config = op[2]
          this.set(id, 'title', config.title || '', touch)
          // The page's `header` slot, which the core lays out at its top:
          // drawn in the screen, over its content.
          const header = config.header != null ? this.nodes.get(config.header) : null
          if (header && this.parents.get(header.id) !== id) {
            this.detach(header, structure, appends)
            screen.c.push(header)
            this.parents.set(header.id, id)
            appends.delete(id)
            structure.add(id)
          }
          break
        }
        case 'im':
          this.set(id, 'im', op[2] == null ? null : { src: op[2], mode: op[3] }, touch)
          break
        default:
          break
      }
    }
  }

  /** View `id` is (or no longer is) in `state` (a bit): the new states
   * to report, or null when the core does not track it or nothing changed. */
  state(id, state, on) {
    if (((this.tracked.get(id) || 0) & state) === 0) return null
    const old = this.states.get(id) || 0
    const now = on ? old | state : old & ~state
    if (now === old) return null
    this.states.set(id, now)
    return now
  }

  /** The user edited input `id` to `text`: returns the edit's count. */
  edited(id, text) {
    const count = (this.edits.get(id) || 0) + 1
    this.edits.set(id, count)
    this.typed.set(id, text)
    // Keep the logic-layer node's `v` current without emitting setData on
    // keystrokes (which moves the caret); structural updates and the next
    // field flush (e.g. blur) then send the latest text instead of a stale "".
    const n = this.nodes.get(id)
    if (n) n.v = text
    return count
  }

  /** Queues `v` for `setData` if `page.data` is behind the user's latest edit. */
  syncValue(id) {
    if (!this.typed.has(id)) return
    const n = this.nodes.get(id)
    if (!n || n.k !== 'input') return
    const text = this.typed.get(id)
    if (n.v !== text) n.v = text
    if ((this.sentV.get(id) || '') === (text || '')) return
    const { fields } = this.ensureChanges()
    if (!fields.has(id)) fields.set(id, new Set())
    fields.get(id).add('v')
  }

  /** Scroll view `id` was scrolled to `(x, y)` (by the user or the app). */
  scrolled(id, x, y) {
    this.offsets.set(id, [x, y])
  }

  // A scroll view scrolls when its `scroll-top` / `scroll-left` change:
  // an offset equal to the one set last, after the user scrolled away from
  // it, is set a hair apart so it still changes.
  scrollTo(id, x, y, animated, touch) {
    const node = this.nodes.get(id)
    if (!node) return
    const last = node.so
    if (last && last[0] === x && last[1] === y) y += 0.01
    this.set(id, 'so', [x, y, !!animated], touch)
    this.offsets.set(id, [x, y])
  }

  /** Sets `field` of node `id` to `value` outside a batch (a canvas's
   * picture), for the next `take`. */
  update(id, field, value) {
    const { fields } = this.ensureChanges()
    this.set(id, field, value, (i, f) => {
      if (!fields.has(i)) fields.set(i, new Set())
      fields.get(i).add(f)
    })
  }

  /** Screen-relative X coordinate of node `id` by summing parent frames. */
  absX(id) {
    let x = 0
    let cur = id
    while (cur != null && cur !== ROOT_ID && !this.isPage(cur)) {
      const n = this.nodes.get(cur)
      if (!n) break
      x += (n.f && n.f[0]) || 0
      cur = this.parents.get(cur)
    }
    return Math.round(x * 100) / 100
  }

  /** Detects the floating Dock track and keeps its `dk` metadata synced. */
  syncDock(structure, fields, appends) {
    const touch = (id, field) => {
      if (!fields.has(id)) fields.set(id, new Set())
      fields.get(id).add(field)
    }
    const check = (id) => {
      const n = this.nodes.get(id)
      if (!isDockTrack(n)) return false
      this.dockId = id
      const pill = n.c[0]
      const parent = this.nodes.get(this.parents.get(id))
      const parentStyle = (parent && parent.s) || ''
      const pillStyle = pill.s || ''
      const isDark =
        pillStyle.indexOf('52,211,153') >= 0 ||
        pillStyle.indexOf('255,255,255') >= 0 ||
        parentStyle.indexOf('20,31,46') >= 0
      const w = n.f[2] || 0
      const dk = {
        active: parseDockActive(pillStyle, w / 4),
        dark: isDark,
        left: this.absX(id),
        w,
        h: n.f[3] || 0,
        ids: [n.c[1].id, n.c[2].id, n.c[3].id, n.c[4].id],
      }
      this.set(id, 'dk', dk, touch)
      return true
    }
    if (this.dockId != null && check(this.dockId)) return
    this.dockId = null
    for (const id of structure) {
      if (id !== MODALS && check(id)) return
    }
    for (const id of appends.keys()) {
      if (check(id)) return
    }
    for (const id of fields.keys()) {
      const pid = this.parents.get(id)
      if (pid != null && check(pid)) return
    }
  }

  /** What changed since the last `take` (`paths`). */
  take() {
    const changes = this.changes
    this.changes = null
    if (!changes) return { pages: new Map(), overlays: false, titles: new Map() }
    this.syncDock(changes.structure, changes.fields, changes.appends)
    return this.paths(changes.structure, changes.fields, changes.appends)
  }

  set(id, field, value, touch) {
    const n = this.nodes.get(id)
    if (!n) return
    const prev = n[field]
    // Omit default falsy/null fields that were never set on the node.
    if (prev === undefined && (value === false || value === null || value === '')) return
    if (sameValue(prev, value)) return
    n[field] = value
    touch(id, field)
  }

  stackScreens(id) {
    if (!this.screens.has(id)) this.screens.set(id, [])
    return this.screens.get(id)
  }

  detach(child, structure, appends) {
    const parentId = this.parents.get(child.id)
    if (parentId == null) return
    if (child.k === 'modal') {
      const i = this.modals.indexOf(child)
      if (i >= 0) this.modals.splice(i, 1)
      this.parents.delete(child.id)
      structure.add(MODALS)
      return
    }
    const parent = this.nodes.get(parentId)
    if (parent) {
      const list = parent.k === 'stack' ? this.stackScreens(parent.id) : parent.c
      const i = list.indexOf(child)
      if (i >= 0) list.splice(i, 1)
      if (parent.k === 'stack') parent.c = list.slice(0, 1)
      if (appends) appends.delete(parent.id)
      structure.add(parent.id)
    }
    this.parents.delete(child.id)
  }

  /** The data path of node `id` in its page (`root.c[2].c[0]`), or null
   * when detached. */
  path(id) {
    const place = this.place(id)
    return place && place.path
  }

  /** The page node `id` is drawn in (the root's: `ROOT_ID`, or a pushed
   * screen's id) and its path there; null when detached. */
  place(id) {
    const steps = []
    let current = id
    while (current !== ROOT_ID && !this.isPage(current)) {
      const n = this.nodes.get(current)
      if (!n) return null
      if (n.k === 'modal') return { page: MODALS, path: null }
      const parentId = this.parents.get(current)
      if (parentId == null) return null
      const parent = this.nodes.get(parentId)
      const i = parent.c.findIndex((n) => n.id === current)
      if (i < 0) return null
      steps.push(i)
      current = parentId
    }
    return { page: current, path: 'root' + steps.reverse().map((i) => `.c[${i}]`).join('') }
  }

  /** Whether an ancestor of `id` (or `id` itself, `self`) sends it whole. */
  covered(id, structure, appends, self) {
    const own = this.nodes.get(id)
    if (!self && own && own.k === 'modal') return false
    if (!self && this.isPage(id)) return false
    if (self && structure.has(id)) return true
    let childId = id
    let current = this.parents.get(id)
    while (current != null) {
      if (structure.has(current)) return true
      if (appends && appends.has(current)) {
        const p = this.nodes.get(current)
        const start = appends.get(current)
        const idx = p ? p.c.findIndex((x) => x.id === childId) : -1
        if (idx >= start) return true
      }
      // A page's root or a modal: what is above it is drawn elsewhere.
      if (this.isPage(current)) return false
      const n = this.nodes.get(current)
      if (n && n.k === 'modal') return false
      childId = current
      current = this.parents.get(current)
    }
    return false
  }

  /**
   * What changed as `setData` objects by page (`Map` of a page's root id:
   * `ROOT_ID` or a pushed screen's), whether the overlays changed
   * (`overlays`, which the top page shows), and the titles of screens
   * that changed (`titles`).
   */
  paths(structure, fields, appends) {
    const pages = new Map()
    let overlays = false
    const titles = new Map()
    const put = (place, key, value) => {
      // In a modal: the overlays go whole.
      if (place.page === MODALS) {
        overlays = true
        return
      }
      if (!pages.has(place.page)) pages.set(place.page, {})
      pages.get(place.page)[`${place.path}${key}`] = value
      // Under the root's views but its first: an overlay.
      if (place.page === ROOT_ID && /^root\.c\[(\d+)\]/.test(place.path) && !place.path.startsWith('root.c[0]')) {
        overlays = true
      }
    }
    for (const id of structure) {
      if (id === ROOT_ID || id === MODALS) overlays = true
      if (id === MODALS) continue
      if (this.covered(id, structure, appends, false)) continue
      const place = this.place(id)
      if (place != null) put(place, '.c', this.nodes.get(id).c)
    }
    if (appends) {
      for (const [id, start] of appends) {
        if (structure.has(id)) continue
        if (id === ROOT_ID) overlays = true
        if (this.covered(id, structure, appends, false)) continue
        const p = this.nodes.get(id)
        if (!p || start >= p.c.length) continue
        const place = this.place(id)
        if (place == null) continue
        if (start === 0) {
          put(place, '.c', p.c)
        } else {
          for (let i = start; i < p.c.length; i++) {
            put(place, `.c[${i}]`, p.c[i])
          }
        }
      }
    }
    for (const id of this.typed.keys()) {
      const n = this.nodes.get(id)
      if (!n || n.k !== 'input') continue
      if (this.covered(id, structure, appends, false)) {
        this.sentV.set(id, n.v)
      }
    }
    for (const [id, names] of fields) {
      if (names.has('title')) titles.set(id, this.nodes.get(id).title)
      // Sent with a parent's children (`covered`): the node object is the
      // same one, already up to date.
      if (this.covered(id, structure, appends, false)) continue
      const place = this.place(id)
      if (place == null) continue
      const n = this.nodes.get(id)
      // If any field of an input node is flushed via setData (e.g. `fo` on
      // blur), include its current `v` so WeChat does not reset <input> to
      // a stale value still sitting in page.data.
      if (n && n.k === 'input' && this.typed.has(id) && (this.sentV.get(id) || '') !== (n.v || '')) {
        names.add('v')
      }
      for (const name of names) {
        put(place, `.${name}`, n[name])
        if (name === 'v') this.sentV.set(id, n[name])
      }
    }
    return { pages, overlays, titles }
  }
}

module.exports = { Tree, ROOT_ID, STATE_PRESSED, STATE_FOCUSED }
