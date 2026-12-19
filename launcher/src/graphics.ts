import { icons } from './controls'

export type GraphicsPageId = 'performance' | 'resolution' | 'lod' | 'shadows' | 'world'
export type GraphicsControlKind = 'select' | 'toggle' | 'frameGeneration' | 'slider'
export type GraphicsSliderFormat = 'decimal' | 'integer' | 'percent'
export type GraphicsStatusKind = 'info' | 'success' | 'warning' | 'error'
export type GraphicsDotKind = 'ok' | 'warn' | 'danger' | 'live' | 'hollow'

export interface GraphicsControlDef {
  section: '' | 'picture' | 'untested'
  key: string
  label: string
  hint: string
  kind: GraphicsControlKind
  defaultValue: string
  page: GraphicsPageId
  card: string
  options?: readonly string[]
  onValue?: string
  min?: number
  max?: number
  step?: number
  format?: GraphicsSliderFormat
}

export interface GraphicsCardMeta {
  id: string
  title: string
  subtitle: string
}

export interface GraphicsPageMeta {
  id: GraphicsPageId
  title: string
  subtitle: string
  cards: readonly GraphicsCardMeta[]
}

export interface GraphicsPresets {
  gtx1660: Record<string, string>
  fourGb: Record<string, string>
}

export interface GraphicsSettingsPayload {
  path: string
  backupDir: string
  exists: boolean
  values: Record<string, string>
  presets: GraphicsPresets
}

export interface GraphicsSaveResult {
  path: string
  backupPath: string | null
  updated: number
  unchanged: number
}

export interface GraphicsStatus {
  message: string
  kind: GraphicsStatusKind
}

export interface FrameGenerationState {
  frameGenerationOnValue: string
}

const QUALITY = ['low', 'medium', 'high', 'ultra'] as const
const OFF_ON = ['off', 'on'] as const
const LOD_VALUES = ['0.25', '0.5', '0.75', '1', '1.5', '2', '4'] as const

export const GRAPHICS_PAGES: readonly GraphicsPageMeta[] = [
  {
    id: 'performance',
    title: 'Performance',
    subtitle: 'Frame pacing, upscaling and sharpening tuned for a smooth 30 FPS on a GTX 1660 Ti.',
    cards: [
      {
        id: 'frame-pacing',
        title: 'Frame pacing',
        subtitle: 'Lock the frame rate and keep frame generation off for consistent frame times on a 6 GB GTX 1660 Ti.',
      },
      {
        id: 'upscaling',
        title: 'Upscaling & anti-aliasing',
        subtitle:
          'FSR Quality (2/3 render scale) with RCAS sharpening around 0.6 gives the sharpest clean 720p image while GPU headroom stays high.',
      },
      {
        id: 'motion',
        title: 'Motion & response',
        subtitle: 'Small presentation extras that still cost GPU time on a 1660 Ti.',
      },
    ],
  },
  {
    id: 'resolution',
    title: 'Resolution & Textures',
    subtitle: 'Output resolution, render scale, texture quality and texture detail.',
    cards: [
      {
        id: 'output',
        title: 'Output & render scale',
        subtitle:
          'Keep output at 1280x720; draw_scale controls object/grass draw distance and small-object culling (75% is the tuned value), not render resolution.',
      },
      {
        id: 'textures',
        title: 'Textures',
        subtitle: 'Low textures and texture detail keep streaming pressure inside 6 GB of VRAM.',
      },
    ],
  },
  {
    id: 'lod',
    title: 'LOD & Crowd',
    subtitle: 'Level of detail, vegetation, crowd density and streaming pressure for 6 GB VRAM.',
    cards: [
      {
        id: 'geometry',
        title: 'Geometry & level of detail',
        subtitle: 'Tighter detail distances cut draw calls and CPU pressure while keeping nearby geometry clean.',
      },
      {
        id: 'crowd',
        title: 'Vegetation, crowd & streaming',
        subtitle: 'Grass density, cull thresholds and texture upgrade streaming for 16 GB RAM and 6 GB VRAM.',
      },
    ],
  },
  {
    id: 'shadows',
    title: 'Shadows & Ray Tracing',
    subtitle: 'Shadow and ray-tracing options that cost the most on a GTX 1660 Ti.',
    cards: [
      {
        id: 'rt',
        title: 'Ray tracing & BVH',
        subtitle:
          'GTX 16 series has no hardware RT; keeping dynamic RT shadows and BVH work off avoids software ray-tracing stalls.',
      },
      {
        id: 'shadow-maps',
        title: 'Shadow maps',
        subtitle:
          'Disable long and particle shadows, keep RT shadow switches off and the remaining shadow maps at low for a stable 30 FPS.',
      },
      {
        id: 'gi',
        title: 'Global illumination & lighting',
        subtitle: 'Low lighting and reflection quality saves significant shader time on a 1660 Ti.',
      },
    ],
  },
  {
    id: 'world',
    title: 'World & Effects',
    subtitle: 'Reflections, volumetrics, water, particles and remaining quality settings.',
    cards: [
      {
        id: 'reflections',
        title: 'Reflections & volumetrics',
        subtitle: 'Mirror, volumetric fog and volumetric lighting quality; low values keep interiors and night scenes smooth.',
      },
      {
        id: 'water',
        title: 'Water & surfaces',
        subtitle:
          'Water simulation and shading options are GPU heavy; medium subsurface scattering keeps skin and foliage natural.',
      },
      {
        id: 'effects',
        title: 'Particles, decals & samples',
        subtitle: 'Low particle and decal quality, with a single SSRO sample, avoids extra full-screen passes.',
      },
    ],
  },
]

export const GRAPHICS_CONTROLS: readonly GraphicsControlDef[] = [
  // Performance · Frame pacing
  {
    section: '',
    key: 'frame_rate',
    label: 'Frame rate cap (locked 30 FPS)',
    hint: 'frame_rate · root section · locked at 30 FPS; the launcher always exports LARP_FRAME_RATE=30',
    kind: 'select',
    defaultValue: '30',
    options: ['30'],
    page: 'performance',
    card: 'frame-pacing',
  },
  {
    section: '',
    key: 'frame_generation',
    label: 'Frame generation',
    hint: 'frame_generation · root section · keep Off on GTX 16 series; defaults to off, turns On as 2x',
    kind: 'frameGeneration',
    defaultValue: 'off',
    onValue: '2x',
    page: 'performance',
    card: 'frame-pacing',
  },
  {
    section: '',
    key: 'frame_generator',
    label: 'Frame generator',
    hint: 'frame_generator · root section · only used when frame generation is on (xess, fsr or dlss)',
    kind: 'select',
    defaultValue: 'xess',
    options: ['xess', 'fsr', 'dlss'],
    page: 'performance',
    card: 'frame-pacing',
  },
  // Performance · Upscaling & anti-aliasing
  {
    section: '',
    key: 'upscaler',
    label: 'Upscaler',
    hint: 'upscaler · root section · FSR is the reliable upscaler on a GTX 1660 Ti (off = game default TAAU)',
    kind: 'select',
    defaultValue: 'fsr',
    options: ['fsr', 'xess', 'dlss', 'off'],
    page: 'performance',
    card: 'upscaling',
  },
  {
    section: '',
    key: 'upscaler_mode',
    label: 'Upscaler mode',
    hint: 'upscaler_mode · root section · quality (2/3 res) is sharper at 720p; balanced (0.58) gives more headroom',
    kind: 'select',
    defaultValue: 'quality',
    options: ['native', 'ultra quality', 'quality', 'balanced', 'performance', 'ultra performance'],
    page: 'performance',
    card: 'upscaling',
  },
  {
    section: 'picture',
    key: 'upscaler_sharpening',
    label: 'Upscaler sharpening',
    hint: 'upscaler_sharpening · [picture] · 0 (off/soft) to 1 (crisp); FSR uses RCAS, 0.6 is sharp without ringing',
    kind: 'slider',
    defaultValue: '0.6',
    min: 0,
    max: 1,
    step: 0.1,
    format: 'decimal',
    page: 'performance',
    card: 'upscaling',
  },
  {
    section: '',
    key: 'taa',
    label: 'TAA',
    hint: 'taa · root section · temporal anti-aliasing level (0, 1 or 2)',
    kind: 'slider',
    defaultValue: '2',
    min: 0,
    max: 2,
    step: 1,
    format: 'integer',
    page: 'performance',
    card: 'upscaling',
  },
  // Performance · Motion & response
  {
    section: '',
    key: 'motion_blur',
    label: 'Motion blur',
    hint: 'motion_blur · root section · off keeps the 30 FPS image clean',
    kind: 'toggle',
    defaultValue: 'off',
    onValue: 'on',
    page: 'performance',
    card: 'motion',
  },
  {
    section: '',
    key: 'motion_blur_limit',
    label: 'Motion blur limit',
    hint: 'motion_blur_limit · root section · strength when motion blur is on',
    kind: 'select',
    defaultValue: '4',
    options: ['4', '8', '12', '16', '24', '32'],
    page: 'performance',
    card: 'motion',
  },
  // Resolution & Textures · Output & render scale
  {
    section: '',
    key: 'resolution',
    label: 'Resolution',
    hint: "resolution · root section · 'default' follows the display; 1280x720 lowers VRAM and GPU load",
    kind: 'select',
    defaultValue: 'default',
    options: ['default', '1280x720', '1664x936', '1920x1080', '1920x1200', '2560x1440', '3840x2160'],
    page: 'resolution',
    card: 'output',
  },
  {
    section: 'picture',
    key: 'draw_scale',
    label: 'Draw scale (draw distance)',
    hint: 'draw_scale · [picture] · scales object/grass detail distances and small-object culling below 100% (not render resolution); the launcher passes it via LARP_DRAW_SCALE so 75% works',
    kind: 'slider',
    defaultValue: '75%',
    min: 20,
    max: 150,
    step: 5,
    format: 'percent',
    page: 'resolution',
    card: 'output',
  },
  // Resolution & Textures · Textures
  {
    section: '',
    key: 'texture_quality',
    label: 'Texture quality',
    hint: 'texture_quality · root section · low keeps texture memory inside 6 GB',
    kind: 'select',
    defaultValue: 'low',
    options: QUALITY,
    page: 'resolution',
    card: 'textures',
  },
  {
    section: 'picture',
    key: 'texture_detail',
    label: 'Texture detail',
    hint: 'texture_detail · [picture] · 1 level down matches the 6 GB baseline; 2 levels down for 4 GB cards',
    kind: 'select',
    defaultValue: '1 level down',
    options: ['default', 'full', '1 level down', '2 levels down'],
    page: 'resolution',
    card: 'textures',
  },
  // LOD & Crowd · Geometry & level of detail
  {
    section: 'untested',
    key: 'lod_scale',
    label: 'LOD scale',
    hint: 'lod_scale · [untested] · lower shortens geometry detail distances; 0.5 keeps CPU draws inside the 30 FPS budget',
    kind: 'select',
    defaultValue: '0.5',
    options: LOD_VALUES,
    page: 'lod',
    card: 'geometry',
  },
  {
    section: 'untested',
    key: 'tree_quality',
    label: 'Tree quality',
    hint: 'tree_quality · [untested] · low reduces tree and foliage draw cost',
    kind: 'select',
    defaultValue: 'low',
    options: QUALITY,
    page: 'lod',
    card: 'geometry',
  },
  {
    section: 'untested',
    key: 'imposter_quality',
    label: 'Imposter quality',
    hint: 'imposter_quality · [untested] · low uses cheaper distant billboards',
    kind: 'select',
    defaultValue: 'low',
    options: QUALITY,
    page: 'lod',
    card: 'geometry',
  },
  // LOD & Crowd · Vegetation, crowd & streaming
  {
    section: 'untested',
    key: 'grass_lod',
    label: 'Grass LOD',
    hint: 'grass_lod · [untested] · dense grass is expensive; 0.25 is the stable budget value',
    kind: 'select',
    defaultValue: '0.25',
    options: LOD_VALUES,
    page: 'lod',
    card: 'crowd',
  },
  {
    section: 'untested',
    key: 'small_cull_threshold',
    label: 'Small cull threshold',
    hint: 'small_cull_threshold · [untested] · culls very small distant meshes earlier; higher saves more CPU/GPU',
    kind: 'select',
    defaultValue: '4',
    options: ['0', '0.5', '1', '2', '4'],
    page: 'lod',
    card: 'crowd',
  },
  {
    section: 'untested',
    key: 'vehicle_hd_count',
    label: 'HD vehicle count',
    hint: 'vehicle_hd_count · [untested] · number of high-detail vehicles kept at once',
    kind: 'select',
    defaultValue: '1',
    options: ['0', '1', '2', '3', '4', '6', '8'],
    page: 'lod',
    card: 'crowd',
  },
  {
    section: 'untested',
    key: 'max_tex_upgrades_per_frame',
    label: 'Max texture upgrades / frame',
    hint: 'max_tex_upgrades_per_frame · [untested] · lower values smooth streaming spikes and RAM use',
    kind: 'select',
    defaultValue: '20',
    options: ['1', '2', '5', '10', '20', '40'],
    page: 'lod',
    card: 'crowd',
  },
  // Shadows & Ray Tracing · Ray tracing & BVH
  {
    section: 'untested',
    key: 'rt_dynamic_shadows',
    label: 'RT dynamic shadows',
    hint: 'rt_dynamic_shadows · [untested] · keep off on GTX 16 series (no hardware RT)',
    kind: 'select',
    defaultValue: 'off',
    options: OFF_ON,
    page: 'shadows',
    card: 'rt',
  },
  {
    section: 'untested',
    key: 'rt_lod_light_shadows',
    label: 'RT LOD light shadows',
    hint: 'rt_lod_light_shadows · [untested] · keep off for 30 FPS stability',
    kind: 'select',
    defaultValue: 'off',
    options: OFF_ON,
    page: 'shadows',
    card: 'rt',
  },
  {
    section: '',
    key: 'rt_directional_shadows',
    label: 'RT directional shadows',
    hint: 'rt_directional_shadows · root section · low avoids costly directional RT shadow work',
    kind: 'select',
    defaultValue: 'low',
    options: QUALITY,
    page: 'shadows',
    card: 'rt',
  },
  {
    section: '',
    key: 'rt_local_shadows',
    label: 'RT local shadows',
    hint: 'rt_local_shadows · root section · low avoids costly local light RT shadow work',
    kind: 'select',
    defaultValue: 'low',
    options: QUALITY,
    page: 'shadows',
    card: 'rt',
  },
  {
    section: '',
    key: 'bvh_quality',
    label: 'BVH quality',
    hint: 'bvh_quality · root section · low builds a smaller acceleration structure for software RT',
    kind: 'select',
    defaultValue: 'low',
    options: QUALITY,
    page: 'shadows',
    card: 'rt',
  },
  // Shadows & Ray Tracing · Shadow maps
  {
    section: 'untested',
    key: 'shadow_long_shadows',
    label: 'Long shadows',
    hint: 'shadow_long_shadows · [untested] · keep off to avoid long-range shadow passes',
    kind: 'select',
    defaultValue: 'off',
    options: OFF_ON,
    page: 'shadows',
    card: 'shadow-maps',
  },
  {
    section: 'untested',
    key: 'shadow_particle_shadows',
    label: 'Particle shadows',
    hint: 'shadow_particle_shadows · [untested] · keep off; particle shadow maps cause stutter',
    kind: 'select',
    defaultValue: 'off',
    options: OFF_ON,
    page: 'shadows',
    card: 'shadow-maps',
  },
  {
    section: 'untested',
    key: 'shadow_grass_shadows',
    label: 'Grass shadows',
    hint: 'shadow_grass_shadows · [untested] · low keeps grass shadow casters cheap',
    kind: 'select',
    defaultValue: 'low',
    options: QUALITY,
    page: 'shadows',
    card: 'shadow-maps',
  },
  {
    section: 'untested',
    key: 'shadow_soft_shadows',
    label: 'Soft shadows',
    hint: 'shadow_soft_shadows · [untested] · low uses a cheaper shadow filter',
    kind: 'select',
    defaultValue: 'low',
    options: QUALITY,
    page: 'shadows',
    card: 'shadow-maps',
  },
  {
    section: 'untested',
    key: 'directional_shadow_quality',
    label: 'Directional shadow quality',
    hint: 'directional_shadow_quality · [untested] · sun shadow map resolution',
    kind: 'select',
    defaultValue: 'low',
    options: QUALITY,
    page: 'shadows',
    card: 'shadow-maps',
  },
  {
    section: 'untested',
    key: 'local_shadow_quality',
    label: 'Local shadow quality',
    hint: 'local_shadow_quality · [untested] · local light shadow map resolution',
    kind: 'select',
    defaultValue: 'low',
    options: QUALITY,
    page: 'shadows',
    card: 'shadow-maps',
  },
  // Shadows & Ray Tracing · Global illumination & lighting
  {
    section: 'untested',
    key: 'global_illumination_quality',
    label: 'Global illumination quality',
    hint: 'global_illumination_quality · [untested] · low cuts indirect lighting cost',
    kind: 'select',
    defaultValue: 'low',
    options: QUALITY,
    page: 'shadows',
    card: 'gi',
  },
  {
    section: 'untested',
    key: 'lighting_quality',
    label: 'Lighting quality',
    hint: 'lighting_quality · [untested] · low is the main GPU saving for 6 GB cards',
    kind: 'select',
    defaultValue: 'low',
    options: QUALITY,
    page: 'shadows',
    card: 'gi',
  },
  {
    section: 'untested',
    key: 'reflection_quality',
    label: 'Reflection quality',
    hint: 'reflection_quality · [untested] · low uses cheaper screen-space reflections',
    kind: 'select',
    defaultValue: 'low',
    options: QUALITY,
    page: 'shadows',
    card: 'gi',
  },
  // World & Effects · Reflections & volumetrics
  {
    section: 'untested',
    key: 'mirror_quality',
    label: 'Mirror quality',
    hint: 'mirror_quality · [untested] · low reduces mirror reflection resolution',
    kind: 'select',
    defaultValue: 'low',
    options: QUALITY,
    page: 'world',
    card: 'reflections',
  },
  {
    section: 'untested',
    key: 'volumetrics_quality',
    label: 'Volumetrics quality',
    hint: 'volumetrics_quality · [untested] · fog and light-shaft resolution',
    kind: 'select',
    defaultValue: 'low',
    options: QUALITY,
    page: 'world',
    card: 'reflections',
  },
  {
    section: 'untested',
    key: 'volumetrics_lighting_quality',
    label: 'Volumetric lighting quality',
    hint: 'volumetrics_lighting_quality · [untested] · low keeps volumetric lighting cheap',
    kind: 'select',
    defaultValue: 'low',
    options: QUALITY,
    page: 'world',
    card: 'reflections',
  },
  // World & Effects · Water & surfaces
  {
    section: 'untested',
    key: 'water_quality',
    label: 'Water quality',
    hint: 'water_quality · [untested] · low reduces water shading cost',
    kind: 'select',
    defaultValue: 'low',
    options: QUALITY,
    page: 'world',
    card: 'water',
  },
  {
    section: 'untested',
    key: 'water_lighting_quality',
    label: 'Water lighting quality',
    hint: 'water_lighting_quality · [untested] · low reduces water light passes',
    kind: 'select',
    defaultValue: 'low',
    options: QUALITY,
    page: 'world',
    card: 'water',
  },
  {
    section: 'untested',
    key: 'water_simulation_quality',
    label: 'Water simulation quality',
    hint: 'water_simulation_quality · [untested] · low uses a cheaper simulation grid',
    kind: 'select',
    defaultValue: 'low',
    options: QUALITY,
    page: 'world',
    card: 'water',
  },
  {
    section: 'untested',
    key: 'subsurface_scatter_quality',
    label: 'Subsurface scattering quality',
    hint: 'subsurface_scatter_quality · [untested] · medium keeps skin and foliage looking natural',
    kind: 'select',
    defaultValue: 'medium',
    options: QUALITY,
    page: 'world',
    card: 'water',
  },
  // World & Effects · Particles, decals & samples
  {
    section: 'untested',
    key: 'particle_quality',
    label: 'Particle quality',
    hint: 'particle_quality · [untested] · low cuts particle overdraw',
    kind: 'select',
    defaultValue: 'low',
    options: QUALITY,
    page: 'world',
    card: 'effects',
  },
  {
    section: 'untested',
    key: 'decal_quality',
    label: 'Decal quality',
    hint: 'decal_quality · [untested] · low reduces decal rendering cost',
    kind: 'select',
    defaultValue: 'low',
    options: QUALITY,
    page: 'world',
    card: 'effects',
  },
  {
    section: 'untested',
    key: 'ssro_sample_count',
    label: 'SSRO sample count',
    hint: 'ssro_sample_count · [untested] · 1 sample avoids extra screen-space reflection passes',
    kind: 'select',
    defaultValue: '1',
    options: ['1', '2', '4', '8'],
    page: 'world',
    card: 'effects',
  },
]

export const GRAPHICS_BY_KEY: Record<string, GraphicsControlDef> = Object.fromEntries(
  GRAPHICS_CONTROLS.map(def => [def.key, def]),
)

export function isTruthy(value: string | null | undefined): boolean {
  const text = String(value ?? '').trim()
  if (!text) return false
  if (text === '0') return false
  return !['off', 'false', 'no', 'none', 'disabled'].includes(text.toLowerCase())
}

export function parseNumber(text: string | null | undefined): number | null {
  let value = String(text ?? '').trim()
  if (!value) return null
  if (value.endsWith('%')) value = value.slice(0, -1).trim()
  if (!value) return null
  const parsed = Number(value)
  return Number.isFinite(parsed) ? parsed : null
}

/** Mirrors WPF `double.TryParse(..., NumberStyles.Float, InvariantCulture)`. */
function parseSliderNumber(text: string | null | undefined): { value: number; nonFinite: boolean } | null {
  let raw = String(text ?? '').trim()
  if (!raw) return null
  if (raw.endsWith('%')) raw = raw.slice(0, -1).trim()
  if (!raw) return null
  if (raw === 'NaN' || raw === 'Infinity' || raw === '-Infinity') return { value: Number(raw), nonFinite: true }
  if (!/^[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?$/.test(raw)) return null
  const parsed = Number(raw)
  return Number.isFinite(parsed) ? { value: parsed, nonFinite: false } : null
}

/** Mirrors .NET `Math.Round(double)` (banker's rounding to even). */
function roundHalfEven(value: number): number {
  const floor = Math.floor(value)
  const diff = value - floor
  if (diff < 0.5) return floor
  if (diff > 0.5) return floor + 1
  return floor % 2 === 0 ? floor : floor + 1
}

/** Mirrors .NET `ToString("0", InvariantCulture)` after `Math.Round`. */
function formatWhole(value: number): string {
  const rounded = roundHalfEven(value)
  return String(rounded === 0 ? 0 : rounded)
}

/** Mirrors .NET `ToString("0.##", InvariantCulture)`. */
export function formatDecimal(value: number): string {
  const abs = Math.abs(value)
  const rounded = Math.round((abs + Number.EPSILON * abs) * 100) / 100
  if (rounded === 0) return '0'
  return String(value < 0 ? -rounded : rounded)
}

export function formatSliderValue(def: GraphicsControlDef, value: number): string {
  if (def.format === 'percent') return `${formatWhole(value)}%`
  if (def.format === 'integer') return formatWhole(value)
  return formatDecimal(value)
}

export function sliderBounds(
  def: GraphicsControlDef,
  currentValue: string,
): { min: number; max: number; value: number; text: string; pct: number } {
  const baseMin = def.min ?? 0
  const baseMax = def.max ?? 1
  const parsed = parseSliderNumber(currentValue)
  let value: number
  if (parsed) {
    value = parsed.nonFinite ? baseMin : parsed.value
  } else {
    const fallback = parseSliderNumber(def.defaultValue)
    value = fallback && !fallback.nonFinite ? fallback.value : baseMin
  }
  const min = Math.min(baseMin, value)
  const max = Math.max(baseMax, value)
  const span = max - min || 1
  const pct = Math.max(0, Math.min(100, ((value - min) / span) * 100))
  return { min, max, value, text: formatSliderValue(def, value), pct }
}

/**
 * Mirrors the AuraSettings setter for each control: values are normalised the
 * same way the WPF controls normalised them on load and preset staging.
 */
export function applyControlValue(
  def: GraphicsControlDef,
  raw: string | null | undefined,
  state: FrameGenerationState,
): string {
  const value = raw ?? def.defaultValue
  switch (def.kind) {
    case 'toggle':
      return isTruthy(value) ? (def.onValue ?? 'on') : 'off'
    case 'frameGeneration': {
      const text = value.trim()
      if (isTruthy(text)) {
        state.frameGenerationOnValue = text
        return state.frameGenerationOnValue
      }
      return 'off'
    }
    case 'slider': {
      const parsed = parseSliderNumber(value)
      let numeric: number
      if (parsed) {
        numeric = parsed.nonFinite ? (def.min ?? 0) : parsed.value
      } else {
        const fallback = parseSliderNumber(def.defaultValue)
        numeric = fallback && !fallback.nonFinite ? fallback.value : (def.min ?? 0)
      }
      return formatSliderValue(def, numeric)
    }
    case 'select':
    default: {
      if (!value) return def.defaultValue
      const match = (def.options ?? []).find(option => option.toLowerCase() === value.toLowerCase())
      return match ?? value
    }
  }
}

const OPTION_LABELS: Record<string, string> = {
  default: 'Default',
  low: 'Low',
  medium: 'Medium',
  high: 'High',
  ultra: 'Ultra',
  off: 'Off',
  on: 'On',
  full: 'Full',
  native: 'Native',
  'ultra quality': 'Ultra Quality',
  quality: 'Quality',
  balanced: 'Balanced',
  performance: 'Performance',
  'ultra performance': 'Ultra Performance',
  fsr: 'FSR',
  xess: 'XeSS',
  dlss: 'DLSS',
  '1 level down': '1 Level Down',
  '2 levels down': '2 Levels Down',
}

export function graphicsOptionLabel(value: string): string {
  const mapped = OPTION_LABELS[value.toLowerCase()]
  if (mapped) return mapped
  if (/^\d+x\d+$/i.test(value)) return value.replace(/x/i, '×')
  if (/^[\d.]+%?$/.test(value)) return value
  return value.charAt(0).toUpperCase() + value.slice(1)
}

function esc(value: unknown): string {
  return String(value ?? '').replace(/[&<>"']/g, ch => ({
    '&': '&amp;',
    '<': '&lt;',
    '>': '&gt;',
    '"': '&quot;',
    "'": '&#39;',
  })[ch] as string)
}

function renderOptions(def: GraphicsControlDef, current: string): string[] {
  const options = [...(def.options ?? [])]
  if (current && !options.some(option => option.toLowerCase() === current.toLowerCase())) {
    options.push(current)
  }
  return options
}

function renderControlRow(def: GraphicsControlDef, values: Record<string, string>, frameGenerationOnValue: string): string {
  const current = values[def.key] ?? def.defaultValue
  const id = `gfx-${def.key}`
  let cellClass = 'gfx-control-cell'
  let control = ''

  if (def.kind === 'select') {
    cellClass += ' wide'
    const options = renderOptions(def, current)
    control = `
      <div class="select-wrap">
        <select id="${id}" class="select-native" data-gfx-select="${esc(def.key)}">
          ${options
            .map(
              option =>
                `<option value="${esc(option)}"${option === current ? ' selected' : ''}>${esc(graphicsOptionLabel(option))}</option>`,
            )
            .join('')}
        </select>
        <span class="select-chevron">${icons.chevron}</span>
      </div>`
  } else if (def.kind === 'toggle' || def.kind === 'frameGeneration') {
    cellClass += ' toggle'
    const checked = isTruthy(current)
    const label =
      def.kind === 'frameGeneration'
        ? checked
          ? `On · ${frameGenerationOnValue || '2x'}`
          : 'Off'
        : checked
          ? 'On'
          : 'Off'
    control = `
      <label class="gfx-toggle" for="${id}">
        <span class="switch">
          <input type="checkbox" id="${id}" data-gfx-toggle="${esc(def.key)}"${checked ? ' checked' : ''} aria-label="${esc(def.label)}">
          <span class="switch-track"></span>
        </span>
        <span class="gfx-toggle-label" id="gfx-toggle-label-${esc(def.key)}">${esc(label)}</span>
      </label>`
  } else {
    cellClass += ' slider'
    const bounds = sliderBounds(def, current)
    control = `
      <div class="slider-control gfx-slider">
        <input type="range" id="${id}" class="slider-input" data-gfx-slider="${esc(def.key)}"
          min="${bounds.min}" max="${bounds.max}" step="${def.step ?? 1}" value="${bounds.value}"
          style="--fill:${bounds.pct.toFixed(2)}%" aria-label="${esc(def.label)}">
        <span class="slider-readout" id="gfx-readout-${esc(def.key)}">${esc(bounds.text)}</span>
      </div>`
  }

  return `
    <div class="setting-row gfx-row" data-gfx-row="${esc(def.key)}">
      <div class="setting-info">
        <div class="setting-label-row">
          <label class="setting-label" for="${id}">${esc(def.label)}</label>
        </div>
        <p class="setting-desc">${esc(def.hint)}</p>
      </div>
      <div class="${cellClass}">${control}</div>
    </div>`
}

export interface GraphicsRenderModel {
  loaded: boolean
  loading: boolean
  saving: boolean
  dataDirSet: boolean
  path: string
  backupDir: string
  exists: boolean
  values: Record<string, string>
  frameGenerationOnValue: string
  stateLabel: string
  stateDot: GraphicsDotKind
  dirty: boolean
  status: GraphicsStatus
  backupStatus: string
  presets: GraphicsPresets | null
}

export function renderGraphicsView(model: GraphicsRenderModel): string {
  const busy = model.loading || model.saving
  const controlsDisabled = busy || !model.loaded || !model.dataDirSet
  const presetDisabled = controlsDisabled || !model.presets
  const saveDisabled = controlsDisabled
  const reloadDisabled = busy || !model.dataDirSet
  const openDisabled = controlsDisabled
  const pathText = model.path || 'Not set'
  const backupHint = model.backupDir
    ? `${model.backupDir}\\settings.ini.bak_yyyyMMdd_HHmmss`
    : 'Not set'

  const pagesHtml = GRAPHICS_PAGES.map(page => {
    const cardsHtml = page.cards
      .map(card => {
        const rows = GRAPHICS_CONTROLS.filter(def => def.card === card.id)
          .map(def => renderControlRow(def, model.values, model.frameGenerationOnValue))
          .join('')
        return `
          <section class="card gfx-card" aria-label="${esc(card.title)}">
            <div class="card-head gfx-card-head">
              <div class="gfx-head-copy">
                <h3 class="card-title">${esc(card.title)}</h3>
                <p class="card-subtitle">${esc(card.subtitle)}</p>
              </div>
            </div>
            <div class="gfx-rows">${rows}</div>
          </section>`
      })
      .join('')
    return `
      <section class="gfx-page" id="gfx-page-${page.id}" aria-labelledby="gfx-page-title-${page.id}">
        <div class="gfx-page-head">
          <h2 class="gfx-page-title" id="gfx-page-title-${page.id}">${esc(page.title)}</h2>
          <p class="gfx-page-subtitle">${esc(page.subtitle)}</p>
        </div>
        <div class="gfx-cards">${cardsHtml}</div>
      </section>`
  }).join('')

  return `
    <div class="gfx-shell" id="gfx-shell">
      <section class="card gfx-presets-card" aria-label="Graphics presets">
        <div class="card-head gfx-card-head">
          <div class="gfx-head-copy">
            <h2 class="card-title">Graphics presets</h2>
            <p class="card-subtitle">Presets only fill in the controls below; nothing is written until you click Save Changes. A timestamped .bak backup is created before every save.</p>
          </div>
          <span class="gfx-state-pill" id="gfx-state-pill" title="Current settings.ini state">
            <span class="dot ${model.stateDot}"></span>
            <span id="gfx-state-label">${esc(model.stateLabel)}</span>
          </span>
        </div>
        <div class="gfx-preset-row">
          <button type="button" class="btn sm" data-action="gfx-preset-gtx1660"${presetDisabled ? ' disabled' : ''}
            title="1280x720, 30 FPS, FSR Quality, sharpening 0.6, draw_scale 75%, frame generation/motion blur off, low shadows/RT/LOD/grass/vehicle.">
            GTX 1660 6 GB · 30 FPS Smooth
          </button>
          <button type="button" class="btn sm" data-action="gfx-preset-4gb"${presetDisabled ? ' disabled' : ''}
            title="1280x720, 30 FPS, FSR Balanced, texture detail 2 levels down, low shadows/RT/LOD/grass/vehicle. For 4 GB cards also set options.ini: stream_budget=1100, dyn_lod=15,19,0.5,0.65.">
            4 GB cards · 30 FPS
          </button>
          <span class="gfx-target-note">Target hardware · GTX 1660 Ti / 6 GB VRAM · 16 GB RAM</span>
        </div>
      </section>

      <section class="gfx-meta-card" aria-label="Settings file">
        <div class="gfx-meta-item">
          <span class="gfx-meta-label">Settings file</span>
          <code class="gfx-meta-value" title="${esc(pathText)}">${esc(pathText)}</code>
        </div>
        <div class="gfx-meta-item">
          <span class="gfx-meta-label">Backups</span>
          <code class="gfx-meta-value" title="${esc(backupHint)}">${esc(backupHint)}</code>
        </div>
      </section>

      ${pagesHtml}

      <div class="gfx-actionbar" id="gfx-actionbar">
        <div class="gfx-status-block">
          <p class="gfx-status is-${model.status.kind}" id="gfx-status-text">${esc(model.status.message)}</p>
          <p class="gfx-backup-status" id="gfx-backup-status">${esc(model.backupStatus)}</p>
        </div>
        <div class="gfx-actions">
          <button type="button" class="btn sm" id="gfx-reload-btn" data-action="gfx-reload"${reloadDisabled ? ' disabled' : ''}
            title="Discard unsaved changes and reload settings.ini from disk.">
            ${icons.refresh}<span>Reload</span>
          </button>
          <button type="button" class="btn sm" id="gfx-open-btn" data-action="gfx-open-file"${openDisabled ? ' disabled' : ''}
            title="Open data\\7952987A\\settings.ini in Notepad.">
            Open Settings File
          </button>
          <button type="button" class="btn sm primary" id="gfx-save-btn" data-action="gfx-save"${saveDisabled ? ' disabled' : ''}
            title="Write settings.ini, creating a timestamped .bak backup first.">
            Save Changes
          </button>
        </div>
      </div>
    </div>`
}
