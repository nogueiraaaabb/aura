import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { registerHooks } from 'node:module'
import test from 'node:test'

registerHooks({
  resolve(specifier, context, next) {
    return next(specifier === './controls' ? specifier + '.ts' : specifier, context)
  },
})

const {
  GRAPHICS_BY_KEY,
  GRAPHICS_CONTROLS,
  GRAPHICS_PAGES,
  applyControlValue,
  formatSliderValue,
  graphicsOptionLabel,
  isTruthy,
  renderGraphicsView,
  sliderBounds,
} = await import('../src/graphics.ts')

const read = file => readFileSync(new URL(file, import.meta.url), 'utf8')
const escHtml = value =>
  String(value).replace(/[&<>"']/g, ch => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[ch])

test('graphics controls mirror the Rust bindings table', () => {
  const source = read('../src-tauri/src/graphics_settings.rs')
  const bindings = [...source.matchAll(/BindingDef \{ section: "([^"]*)", key: "([^"]+)", default_value: "([^"]+)" \}/g)].map(
    match => ({ section: match[1], key: match[2], defaultValue: match[3] }),
  )
  assert.equal(bindings.length, 44)
  assert.equal(GRAPHICS_CONTROLS.length, bindings.length)
  assert.deepEqual(
    GRAPHICS_CONTROLS.map(def => ({ section: def.section, key: def.key, defaultValue: def.defaultValue })),
    bindings,
  )
  assert.equal(new Set(GRAPHICS_CONTROLS.map(def => def.key)).size, GRAPHICS_CONTROLS.length)
  assert.equal(Object.keys(GRAPHICS_BY_KEY).length, GRAPHICS_CONTROLS.length)
})

test('every control belongs to a rendered page card and has a usable control definition', () => {
  const cards = new Set(GRAPHICS_PAGES.flatMap(page => page.cards.map(card => card.id)))
  for (const def of GRAPHICS_CONTROLS) {
    assert.ok(cards.has(def.card), `${def.key} card ${def.card}`)
    assert.ok(GRAPHICS_PAGES.some(page => page.id === def.page && page.cards.some(card => card.id === def.card)))
    assert.ok(def.label.length > 0)
    assert.ok(def.hint.length > 0)
    if (def.kind === 'select') {
      assert.ok((def.options ?? []).length > 0, def.key)
      assert.ok(def.options.includes(def.defaultValue), `${def.key} default is one of its options`)
    } else if (def.kind === 'slider') {
      assert.ok(Number.isFinite(def.min) && Number.isFinite(def.max) && def.max > def.min, def.key)
      assert.ok(Number.isFinite(def.step) && def.step > 0, def.key)
      assert.equal(applyControlValue(def, def.defaultValue, { frameGenerationOnValue: '2x' }), def.defaultValue)
    } else {
      assert.equal(def.defaultValue, 'off', def.key)
      assert.ok(def.onValue, def.key)
    }
  }
  const counts = Object.fromEntries(GRAPHICS_PAGES.map(page => [page.id, page.cards.length]))
  assert.deepEqual(counts, { performance: 3, resolution: 2, lod: 2, shadows: 3, world: 3 })
  const pageCards = GRAPHICS_PAGES.map(page => page.cards.map(card => card.id)).flat()
  assert.equal(new Set(pageCards).size, pageCards.length)
})

test('preset tables in Rust contain only known keys with the documented overrides', () => {
  const source = read('../src-tauri/src/graphics_settings.rs')
  const block = source.slice(source.indexOf('const GTX_1660_PRESET_ENTRIES'), source.indexOf('pub fn gtx_1660_preset'))
  const entries = [...block.matchAll(/\("([^"]*)", "([^"]+)", "([^"]+)"\)/g)].map(match => ({
    section: match[1],
    key: match[2],
    value: match[3],
  }))
  assert.equal(entries.length, 41)
  for (const entry of entries) {
    const def = GRAPHICS_BY_KEY[entry.key]
    assert.ok(def, `preset key ${entry.key}`)
    assert.equal(def.section, entry.section, `${entry.key} section`)
    const normalized = applyControlValue(def, entry.value, { frameGenerationOnValue: '2x' })
    assert.equal(normalized, entry.value, `${entry.key} preset value`)
  }
})

test('value normalisation matches the AuraSettings controls', () => {
  for (const truthy of ['on', 'On', '2x', '3x', 'true', 'yes', 'enabled']) assert.ok(isTruthy(truthy), truthy)
  for (const falsy of ['', '  ', 'off', 'OFF', '0', 'false', 'No', 'none', 'Disabled', null, undefined]) {
    assert.ok(!isTruthy(falsy), String(falsy))
  }

  const holder = { frameGenerationOnValue: '2x' }
  const frameGeneration = GRAPHICS_BY_KEY.frame_generation
  assert.equal(applyControlValue(frameGeneration, '4x', holder), '4x')
  assert.equal(holder.frameGenerationOnValue, '4x')
  assert.equal(applyControlValue(frameGeneration, 'off', holder), 'off')
  assert.equal(holder.frameGenerationOnValue, '4x')
  assert.equal(applyControlValue(frameGeneration, ' 3x ', holder), '3x')
  assert.equal(applyControlValue(GRAPHICS_BY_KEY.motion_blur, 'on', holder), 'on')
  assert.equal(applyControlValue(GRAPHICS_BY_KEY.motion_blur, 'false', holder), 'off')

  assert.equal(applyControlValue(GRAPHICS_BY_KEY.upscaler_mode, 'BALANCED', holder), 'balanced')
  assert.equal(applyControlValue(GRAPHICS_BY_KEY.upscaler_mode, 'custom mode', holder), 'custom mode')
  assert.equal(applyControlValue(GRAPHICS_BY_KEY.upscaler_mode, '', holder), 'quality')

  const sharpening = GRAPHICS_BY_KEY.upscaler_sharpening
  assert.equal(applyControlValue(sharpening, '0.7', holder), '0.7')
  assert.equal(applyControlValue(sharpening, 'not a number', holder), '0.6')
  assert.equal(applyControlValue(sharpening, 'NaN', holder), '0')
  assert.equal(applyControlValue(sharpening, 'Infinity', holder), '0')
  assert.equal(applyControlValue(sharpening, '-Infinity', holder), '0')
  assert.equal(applyControlValue(sharpening, 'inf', holder), '0.6')
  assert.equal(applyControlValue(sharpening, 'nan', holder), '0.6')
  assert.equal(applyControlValue(sharpening, '0x10', holder), '0.6')
  assert.equal(applyControlValue(sharpening, '1.5', holder), '1.5')
  assert.equal(applyControlValue(sharpening, '-0.125', holder), '-0.13')

  const drawScale = GRAPHICS_BY_KEY.draw_scale
  assert.equal(applyControlValue(drawScale, '80%', holder), '80%')
  assert.equal(applyControlValue(drawScale, '82.6', holder), '83%')
  assert.equal(applyControlValue(drawScale, '', holder), '75%')
  assert.equal(applyControlValue(GRAPHICS_BY_KEY.taa, '1.6', holder), '2')

  assert.deepEqual(sliderBounds(sharpening, '1.5'), { min: 0, max: 1.5, value: 1.5, text: '1.5', pct: 100 })
  assert.deepEqual(sliderBounds(sharpening, '-0.5'), { min: -0.5, max: 1, value: -0.5, text: '-0.5', pct: 0 })
  assert.equal(sliderBounds(sharpening, 'NaN').text, '0')
  assert.equal(sliderBounds(drawScale, '120%').pct, (100 / 130) * 100)
  assert.equal(formatSliderValue(drawScale, 82.6), '83%')
  assert.equal(formatSliderValue(drawScale, 82.5), '82%')
  assert.equal(formatSliderValue(drawScale, 83.5), '84%')
  assert.equal(formatSliderValue(sharpening, 0.30000000000000004), '0.3')
  assert.equal(formatSliderValue(sharpening, 0.005), '0.01')
  assert.equal(formatSliderValue(sharpening, 0.125), '0.13')
  assert.equal(formatSliderValue(sharpening, -0.125), '-0.13')

  assert.equal(graphicsOptionLabel('fsr'), 'FSR')
  assert.equal(graphicsOptionLabel('xess'), 'XeSS')
  assert.equal(graphicsOptionLabel('1280x720'), '1280×720')
  assert.equal(graphicsOptionLabel('2 levels down'), '2 Levels Down')
  assert.equal(graphicsOptionLabel('0.25'), '0.25')
})

function sampleModel(overrides = {}) {
  return {
    loaded: true,
    loading: false,
    saving: false,
    dataDirSet: true,
    path: 'C:\\Games\\data\\7952987A\\settings.ini',
    backupDir: 'C:\\Games\\data\\7952987A\\backups',
    exists: true,
    values: Object.fromEntries(GRAPHICS_CONTROLS.map(def => [def.key, def.defaultValue])),
    frameGenerationOnValue: '2x',
    stateLabel: 'Synced with settings.ini',
    stateDot: 'ok',
    dirty: false,
    status: { message: 'Loaded current values from settings.ini. Nothing is written until you click Save Changes.', kind: 'info' },
    backupStatus: 'A timestamped .bak backup is created automatically before every save.',
    presets: { gtx1660: {}, fourGb: {} },
    ...overrides,
  }
}

test('render output includes every control once, presets, status and action buttons', () => {
  const html = renderGraphicsView(sampleModel())
  const ids = [...html.matchAll(/\bid="([^"]+)"/g)].map(match => match[1])
  assert.equal(new Set(ids).size, ids.length, 'ids are unique')
  for (const def of GRAPHICS_CONTROLS) {
    assert.ok(html.includes(`data-gfx-row="${def.key}"`) || html.includes(`data-gfx-row="${def.key}"`), def.key)
    assert.ok(ids.includes(`gfx-${def.key}`), def.key)
  }
  assert.equal((html.match(/class="setting-row gfx-row"/g) ?? []).length, GRAPHICS_CONTROLS.length)
  for (const page of GRAPHICS_PAGES) {
    assert.ok(html.includes(escHtml(page.title)))
    for (const card of page.cards) {
      assert.ok(html.includes(escHtml(card.title)))
      assert.ok(html.includes(escHtml(card.subtitle)))
    }
  }
  assert.ok(html.includes('GTX 1660 6 GB · 30 FPS Smooth'))
  assert.ok(html.includes('4 GB cards · 30 FPS'))
  assert.ok(html.includes('Target hardware · GTX 1660 Ti / 6 GB VRAM · 16 GB RAM'))
  assert.ok(html.includes('data-action="gfx-reload"'))
  assert.ok(html.includes('data-action="gfx-open-file"'))
  assert.ok(html.includes('data-action="gfx-save"'))
  assert.ok(html.includes('C:\\Games\\data\\7952987A\\backups\\settings.ini.bak_yyyyMMdd_HHmmss'))
  assert.ok(!html.includes(' disabled'))
})

test('render output handles custom values, escaping and disabled states', () => {
  const values = Object.fromEntries(GRAPHICS_CONTROLS.map(def => [def.key, def.defaultValue]))
  values.frame_rate = '60'
  values.upscaler_mode = '<custom>'
  values.frame_generation = '3x'
  values.draw_scale = '80%'
  const html = renderGraphicsView(
    sampleModel({
      values,
      frameGenerationOnValue: '3x',
      path: 'C:\\Games\\<data>\\settings.ini',
    }),
  )
  assert.ok(html.includes('<option value="60" selected>60</option>'))
  assert.ok(html.includes('<option value="30">30</option>'))
  assert.ok(html.includes('&lt;custom&gt;'))
  assert.ok(!html.includes('<custom>'))
  assert.ok(html.includes('On · 3x'))
  assert.ok(html.includes('value="80"'))
  assert.ok(html.includes('80%'))
  assert.ok(html.includes('C:\\Games\\&lt;data&gt;\\settings.ini'))

  const loading = renderGraphicsView(sampleModel({ loaded: false, loading: true, stateDot: 'live', stateLabel: 'Loading…' }))
  assert.ok(loading.includes('data-action="gfx-save" disabled'))
  assert.ok(loading.includes('data-action="gfx-reload" disabled'))
  assert.ok(loading.includes('data-action="gfx-preset-gtx1660" disabled'))
  assert.ok(loading.includes('Loading…'))
})
