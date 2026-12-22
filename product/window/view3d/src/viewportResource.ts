import { applyViewportDimming, prepareViewportDimming } from "./viewportDimmingPresentation.js";
import * as THREE from "three";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";
import type { Vec3 } from "./geometry.js";
import type { LabelBox } from "./viewportLabelLayout.js";
import type { EntityRef } from "./geometry.js";
import type { GeometryIndex } from "./geometry.js";
import type { EntityKey } from "./geometry.js";
import {
  authoredToLocal,
  localToAuthored,
  pickPointPrimitive,
  type PointPickPrimitive
} from "./viewportSelection.js";

import { ViewportSelectionPresentation, type SelectionMarker } from "./viewportSelectionPresentation.js";
import { ViewportHaloPresentation } from "./viewportHalo.js";
import { paintResultContourTheme } from "./resultContourMesh.js";
import { isFigureMaterial, setFigureEdge, setFigureShadeRatio } from "./viewportFigureMaterial.js";
import {
  DEFAULT_VIEWPORT_PALETTE_THEME,
  isViewportPaletteRole,
  viewportRoleHex,
  viewportShadeRatio,
  viewportTokenColour,
  type ViewportPaletteRole
} from "./viewportPalette.js";

export type FrameRequest = (callback: FrameRequestCallback) => number;
export type FrameCancel = (handle: number) => void;

export class ViewportInvalidationScheduler {
  private pendingHandle: number | null = null;
  private pendingOpportunityHandle: number | null = null;
  private paused = false;
  private disposed = false;

  constructor(
    private readonly renderFrame: (time: number) => boolean,
    private readonly requestFrame: FrameRequest = (callback) => window.requestAnimationFrame(callback),
    private readonly cancelFrame: FrameCancel = (handle) => window.cancelAnimationFrame(handle),
    private readonly onPendingChange: (count: number) => void = () => {}
  ) {}

  get pendingCount(): number {
    return (this.pendingHandle === null ? 0 : 1) + (this.pendingOpportunityHandle === null ? 0 : 1);
  }

  invalidate(): void {
    if (this.disposed || this.paused || this.pendingHandle !== null) return;
    this.pendingHandle = this.requestFrame((time) => {
      this.pendingHandle = null;
      this.onPendingChange(this.pendingCount);
      if (this.disposed || this.paused) return;
      if (this.renderFrame(time)) this.invalidate();
    });
    this.onPendingChange(this.pendingCount);
  }

  schedulePaintOpportunity(callback: FrameRequestCallback): void {
    if (this.disposed || this.paused) return;
    if (this.pendingOpportunityHandle !== null) this.cancelFrame(this.pendingOpportunityHandle);
    this.pendingOpportunityHandle = this.requestFrame((time) => {
      this.pendingOpportunityHandle = null;
      this.onPendingChange(this.pendingCount);
      if (!this.disposed && !this.paused) callback(time);
    });
    this.onPendingChange(this.pendingCount);
  }

  pause(): void {
    this.paused = true;
    this.cancelPending();
  }

  resume(): void {
    if (this.disposed) return;
    this.paused = false;
    this.invalidate();
  }

  dispose(): void {
    if (this.disposed) return;
    this.disposed = true;
    this.cancelPending();
  }

  private cancelPending(): void {
    if (this.pendingHandle !== null) this.cancelFrame(this.pendingHandle);
    if (this.pendingOpportunityHandle !== null) this.cancelFrame(this.pendingOpportunityHandle);
    this.pendingHandle = null;
    this.pendingOpportunityHandle = null;
    this.onPendingChange(this.pendingCount);
  }
}

/** How far a pressed pointer travels, in device pixels, before the press is the person moving the
 * camera rather than a click. */
export const INPUT_TRAVEL_DEVICE_PX = 2;
/** The canvas input listeners that tell the person's moves from the controls' rounding. */
const INPUT_LISTENER_COUNT = 5;

export class ViewportResourceRegistry {
  private readonly resources = new Set<{ dispose(): void }>();
  private disposed = false;

  own<T extends { dispose(): void }>(resource: T): T {
    if (this.disposed) {
      resource.dispose();
      throw new Error("Cannot own a viewport resource after disposal.");
    }
    this.resources.add(resource);
    return resource;
  }

  release(resource: { dispose(): void }): void {
    if (!this.resources.delete(resource)) return;
    resource.dispose();
  }

  dispose(): void {
    if (this.disposed) return;
    this.disposed = true;
    for (const resource of this.resources) resource.dispose();
    this.resources.clear();
  }
}

export type ViewportOwnedCounts = Readonly<{
  pipeMeshes: number;
  nodeMeshes: number;
  supportMeshes: number;
  componentMeshes: number;
  geometries: number;
  materials: number;
  textures: number;
  instanceMatrices: number;
  instanceColors: number;
  controls: number;
  eventBindings: number;
  resizeObservers: number;
}>;

export type ViewportOwnershipSnapshot = Readonly<{
  generation: number;
  live: ViewportOwnedCounts;
  created: ViewportOwnedCounts;
  disposed: ViewportOwnedCounts;
}>;

export type OwnedViewportResourceSnapshot = Readonly<{
  ownedPendingRafCount: number;
  owned: ViewportOwnershipSnapshot;
  context: Readonly<{
    generation: number;
    canvasConnected: boolean;
    lostCount: number;
    restoredCount: number;
  }>;
}>;

let latestOwnedViewportResourceSnapshot: OwnedViewportResourceSnapshot | null = null;

/** Bounded source-only owner state for component teardown witnesses. */
export function currentOwnedViewportResourceSnapshot(): OwnedViewportResourceSnapshot | null {
  return latestOwnedViewportResourceSnapshot;
}

export class ViewportOwnershipLedger {
  private readonly created = emptyOwnedCounts();
  private readonly disposed = emptyOwnedCounts();

  constructor(readonly generation: number) {}

  createObjects(objects: readonly THREE.Object3D[]): void {
    addOwnedCounts(this.created, countOwnedObjects(objects));
  }

  disposeObjects(objects: readonly THREE.Object3D[]): void {
    addOwnedCounts(this.disposed, countOwnedObjects(objects));
  }

  createLifecycle(counts: Partial<ViewportOwnedCounts>): void {
    addOwnedCounts(this.created, counts);
  }

  disposeLifecycle(counts: Partial<ViewportOwnedCounts>): void {
    addOwnedCounts(this.disposed, counts);
  }

  snapshot(): ViewportOwnershipSnapshot {
    const live = emptyOwnedCounts();
    for (const key of OWNED_COUNT_KEYS) live[key] = this.created[key] - this.disposed[key];
    return Object.freeze({
      generation: this.generation,
      live: Object.freeze({ ...live }),
      created: Object.freeze({ ...this.created }),
      disposed: Object.freeze({ ...this.disposed })
    });
  }
}

export type ViewportContextStatus = "ready" | "lost" | "restoring";
export type ViewportThemePresentation = "light" | "dark";

// The scene's ground, the selected colour and the selection cue's rim are design tokens like
// every other canvas colour: `canvas.bg`, `canvas.selection`, and `canvas.bg` again for the rim,
// which separates the cue from whatever it lies over. The selected colour paints the cue here and
// the halo in `viewportHalo.ts`; no element is recoloured by selection. The stylesheet's `--ui-canvas` and
// `--ui-viewport-selection-geometry` mirror the first two. No colour literal belongs in this folder.
function sceneBackground(theme: ViewportThemePresentation): number {
  return viewportTokenColour(theme, "canvas.bg").hex;
}

function selectedColour(theme: ViewportThemePresentation): number {
  return viewportTokenColour(theme, "canvas.selection").hex;
}

function selectionCueRim(theme: ViewportThemePresentation): number {
  return viewportTokenColour(theme, "canvas.bg").hex;
}

function gizmoThemePalette(theme: ViewportThemePresentation) {
  return Object.freeze({
    // The scene's ground.
    canvas: sceneBackground(theme),
    badge: viewportRoleHex(theme, "gizmoBadge"),
    axes: Object.freeze([
      viewportRoleHex(theme, "gizmoAxisX"),
      viewportRoleHex(theme, "gizmoAxisY"),
      viewportRoleHex(theme, "gizmoAxisZ")
    ] as const)
  });
}

export const GIZMO_THEME_PALETTES = Object.freeze({
  get light() {return gizmoThemePalette("light");},
  get dark() {return gizmoThemePalette("dark");}
});

export const GIZMO_MAX_CSS_SIZE = 96;
export const GIZMO_CAMERA_DISTANCE = 5;
export const GIZMO_AXIS_LABEL_WORLD_SIZE = 0.72;
export const GIZMO_AXIS_LABEL_FONT_PX = 46;

export function relativeContrastRatio(first: number, second: number): number {
  const luminance = (hex: number) => {
    const channel = (shift: number) => {
      const value = ((hex >> shift) & 0xff) / 255;
      return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
    };
    return 0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0);
  };
  const a = luminance(first);
  const b = luminance(second);
  return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
}
export type ViewportRendererInfo = Readonly<{
  geometries: number;
  textures: number;
  calls: number;
  triangles: number;
  points: number;
  lines: number;
}>;

// Scratch colours for repaint: no colour object is allocated per instance.
const scratchBaseColor = new THREE.Color();
const scratchSecondColor = new THREE.Color();

export function registerSelectionPresentation(object: THREE.Object3D, key: EntityKey): void {
  const ownershipKind = ownershipKindFromKey(key);
  object.traverse((child) => {
    child.userData.selectionEntityKey = key;
    if (ownershipKind && child instanceof THREE.Mesh) child.userData.viewportOwnershipKind = ownershipKind;
    for (const material of objectMaterials(child)) {
      if (!("color" in material) || !(material.color instanceof THREE.Color)) continue;
      if (material.userData.viewportBaseColor === undefined) {
        material.userData.viewportBaseColor = material.color.getHex();
      }
      if ("emissive" in material && material.emissive instanceof THREE.Color &&
          material.userData.viewportBaseEmissive === undefined) {
        material.userData.viewportBaseEmissive = material.emissive.getHex();
      }
    }
  });
}

export function registerInstancedSelectionPresentation(
  mesh: THREE.InstancedMesh,
  keys: readonly EntityKey[],
  baseColor: number
): void {
  mesh.userData.instanceEntityKeys = Object.freeze([...keys]);
  mesh.userData.viewportBaseColor = baseColor;
  const baseMatrices: THREE.Matrix4[] = [];
  for (let index = 0; index < keys.length; index += 1) {
    const matrix = new THREE.Matrix4();
    mesh.getMatrixAt(index, matrix);
    baseMatrices.push(matrix.clone());
  }
  mesh.userData.instanceBaseMatrices = Object.freeze(baseMatrices);
  // Cache conservative full-geometry bounds before any visibility mask can
  // zero instance matrices. Restoring a distant chunk must not retain masked bounds.
  mesh.computeBoundingBox();
  mesh.computeBoundingSphere();
  const ownershipKind = keys[0] ? ownershipKindFromKey(keys[0]) : null;
  if (ownershipKind) mesh.userData.viewportOwnershipKind = ownershipKind;
  paintInstancedBase(mesh);
}

/**
 * Registers an instanced mesh whose base colour is a palette role. The role is kept on
 * `userData`, so the mesh's `viewportBaseColor` is rewritten from the palette whenever it is
 * painted for a theme. A mesh registered with `registerInstancedSelectionPresentation` alone
 * has no role and keeps the number it was given.
 */
export function registerInstancedRolePresentation(
  mesh: THREE.InstancedMesh,
  keys: readonly EntityKey[],
  role: ViewportPaletteRole,
  theme: ViewportThemePresentation = DEFAULT_VIEWPORT_PALETTE_THEME
): void {
  mesh.userData.viewportPaletteRole = role;
  registerInstancedSelectionPresentation(mesh, keys, viewportRoleHex(theme, role));
  paintFigureShade(mesh, theme);
}

/** Gives a line or a mesh that is not instanced a palette role, and paints it for a theme. */
export function registerPaletteRole(
  object: THREE.Object3D,
  role: ViewportPaletteRole,
  theme: ViewportThemePresentation = DEFAULT_VIEWPORT_PALETTE_THEME
): void {
  object.userData.viewportPaletteRole = role;
  paintObjectForTheme(object, theme);
}

/**
 * Gives a `GridHelper` its two palette roles, the centre lines and every other line, and
 * paints it for a theme. Painting rewrites the values of the helper's colour attribute; the
 * helper is never rebuilt.
 */
export function registerGridPaletteRoles(
  grid: THREE.GridHelper,
  centreLineRole: ViewportPaletteRole,
  lineRole: ViewportPaletteRole,
  theme: ViewportThemePresentation = DEFAULT_VIEWPORT_PALETTE_THEME
): void {
  grid.userData.viewportPaletteGridRoles = Object.freeze({ centreLine: centreLineRole, line: lineRole });
  paintObjectForTheme(grid, theme);
}

/**
 * Paints every role-coloured object under the roots for a theme, in place: instance base
 * colours, material tints, the figure materials' shade ratio and edge line, line-material
 * colours and the colour attribute of each grid helper. It creates and disposes nothing.
 * Instances are left at their base colour, which a selected instance keeps: selection is a halo
 * (`viewportHalo.ts`) and never a colour of the element. `edgeWidth` is the edge line's width in device pixels: the renderer's pixel ratio,
 * for a line of one CSS pixel.
 */
export function applyPalettePresentation(
  roots: readonly THREE.Object3D[],
  theme: ViewportThemePresentation,
  edgeWidth = 1
): void {
  for (const root of roots) root.traverse((object) => paintObjectForTheme(object, theme, edgeWidth));
}

/**
 * Returns every selectable object under the roots to its own colour: each instance to its mesh's
 * base colour, each registered material to its base colour and base emissive. A selected element
 * is painted exactly as an unselected one, because selection is drawn as a halo outside the
 * element's silhouette (`viewportHalo.ts`, design system 6.6) and the element keeps its colour.
 * The keys and the theme stay in the signature for the callers that pass them; neither changes a
 * colour.
 */
export function applySelectionPresentation(
  roots: readonly THREE.Object3D[],
  _selectedKeys: ReadonlySet<EntityKey>,
  _theme: ViewportThemePresentation = "dark"
): void {
  for (const root of roots) {
    root.traverse((object) => {
      if (object instanceof THREE.InstancedMesh && Array.isArray(object.userData.instanceEntityKeys)) {
        paintInstancedBase(object);
        return;
      }
      const key = object.userData.selectionEntityKey as EntityKey | undefined;
      if (!key) return;
      for (const material of objectMaterials(object)) {
        if ("color" in material && material.color instanceof THREE.Color &&
            typeof material.userData.viewportBaseColor === "number") {
          material.color.setHex(material.userData.viewportBaseColor);
        }
        if ("emissive" in material && material.emissive instanceof THREE.Color &&
            typeof material.userData.viewportBaseEmissive === "number") {
          material.emissive.setHex(material.userData.viewportBaseEmissive);
        }
        material.needsUpdate = true;
      }
    });
  }
}

export function applyThemePresentation(scene: THREE.Scene, theme: ViewportThemePresentation): void {
  if (scene.background instanceof THREE.Color) scene.background.setHex(sceneBackground(theme));
  else scene.background = new THREE.Color(sceneBackground(theme));
}

export function applyGizmoThemePresentation(scene: THREE.Scene, theme: ViewportThemePresentation): void {
  const palette = GIZMO_THEME_PALETTES[theme];
  scene.traverse((object) => {
    if (object.userData.gizmoAxes && object instanceof THREE.AxesHelper) {
      const colors = object.geometry.getAttribute("color") as THREE.BufferAttribute;
      palette.axes.forEach((hex, axis) => {
        const color = scratchBaseColor.setHex(hex);
        colors.setXYZ(axis * 2, color.r, color.g, color.b);
        colors.setXYZ(axis * 2 + 1, color.r, color.g, color.b);
      });
      colors.needsUpdate = true;
    }
    if (object.userData.gizmoAxisLabel && object instanceof THREE.Sprite) {
      paintGizmoAxisLabel(
        object.userData.gizmoCanvas as HTMLCanvasElement,
        object.userData.gizmoAxisLabel as "X" | "Y" | "Z",
        palette.axes[object.userData.gizmoAxisIndex as 0 | 1 | 2],
        palette.badge
      );
      const material = object.material as THREE.SpriteMaterial;
      if (material.map) material.map.needsUpdate = true;
      material.needsUpdate = true;
    }
  });
}

export function applyVisibilityPresentation(
  roots: readonly THREE.Object3D[],
  hiddenKeys: ReadonlySet<EntityKey>,
  dimmedKeys: ReadonlySet<EntityKey> = new Set()
): void {
  applyViewportDimming(roots, hiddenKeys, dimmedKeys);
}

/**
 * A per-element result colour (design system 6.7), stated for both themes so a theme change
 * repaints it without deriving it again. Keyed by the element's entity key.
 */
export type ResultColourTable = ReadonlyMap<EntityKey, Readonly<Record<ViewportThemePresentation, number>>>;

const RESULT_COLOUR_ROLES: ReadonlySet<ViewportPaletteRole> = new Set<ViewportPaletteRole>(["pipe", "node", "componentRigid", "support"]);

/**
 * Gives every instanced tube under the roots the result colour table, or takes it away (null),
 * and repaints their instances in place: an instance whose element is in the table takes its
 * colour, every other instance its role colour. Display only: nothing is created or disposed, and
 * no other mesh is touched. A dimmed batch is a child of its tube and is reached by the same walk.
 */
export function applyResultColourPresentation(roots: readonly THREE.Object3D[], table: ResultColourTable | null): void {
  for (const root of roots) {
    root.traverse((object) => {
      if (!(object instanceof THREE.InstancedMesh) || !RESULT_COLOUR_ROLES.has(object.userData.viewportPaletteRole)) return;
      if (table) object.userData.viewportResultColours = table;
      else delete object.userData.viewportResultColours;
      if (Array.isArray(object.userData.instanceEntityKeys)) paintInstancedBase(object);
    });
  }
}

export type ViewportResourceOptions = {
  up?: Vec3;
  onContextStatus?: (status: ViewportContextStatus) => void;
  onAfterMainFrame?: (
    resource: ViewportResource,
    submittedAt: number,
    submissionSequence: number,
    rendererInfo: ViewportRendererInfo
  ) => void;
  onNextPaintOpportunity?: (resource: ViewportResource, opportunityAt: number, submissionSequence: number) => void;
  onOwnedRafCountChange?: (resource: ViewportResource, pendingCount: number) => void;
  onResourceStateChange?: (resource: ViewportResource, retired: boolean) => void;
  onCameraChange?: (resource: ViewportResource) => void;
  /**
   * The person's own navigation (orbit, pan, zoom) changed the camera's pose. Called once per
   * gesture, at the first pose change after their input asked for one (a pressed pointer that
   * travelled more than INPUT_TRAVEL_DEVICE_PX device pixels, or a wheel); a press that does not
   * move the pointer (a click, a right-click, a press released where it began) never calls it,
   * whatever the controls' rounding does to the pose, and a programmatic pose never does.
   */
  onCameraMovedByPerson?: (resource: ViewportResource) => void;
  /** The drawing surface took a new size; the camera's aspect is already updated. */
  onResize?: (resource: ViewportResource, width: number, height: number) => void;
  onRestore?: () => void;
};

let nextViewportResourceGeneration = 0;
let nextViewportCameraSequence = 0;

export class ViewportResource {
  readonly scene = new THREE.Scene();
  readonly camera: THREE.PerspectiveCamera;
  readonly renderer: THREE.WebGLRenderer;
  readonly controls: OrbitControls;
  readonly modelLayer = new THREE.Group();
  readonly authoredLoadLayer = new THREE.Group();
  readonly resultLayer = new THREE.Group();
  readonly diagnosticLayer = new THREE.Group();
  readonly routingLayer = new THREE.Group();
  readonly scheduler: ViewportInvalidationScheduler;
  readonly resourceGeneration = ++nextViewportResourceGeneration;

  private readonly gizmoScene = new THREE.Scene();
  private readonly gizmoCamera = new THREE.PerspectiveCamera(45, 1, 0.1, 100);
  private readonly resizeObserver: ResizeObserver | null;
  private readonly raycaster = new THREE.Raycaster();
  private pickables: THREE.Object3D[] = [];
  private pointPrimitives: readonly PointPickPrimitive[] = [];
  private selectionPresentation: ViewportSelectionPresentation | null = null;
  private modelIndex: GeometryIndex | null = null;
  private hiddenKeys: ReadonlySet<EntityKey> = new Set();
  private dimmedKeys: ReadonlySet<EntityKey> = new Set();
  // The undeformed ghost (DEL-07-05, A5): model-layer entities drawn at the dimmed opacity
  // while the deformed shape is shown. Display only; picking and hiding are unchanged.
  private ghostKeys: ReadonlySet<EntityKey> = new Set();
  private selectedKeys: ReadonlySet<EntityKey> = new Set();
  private hoveredKey: EntityKey | null = null;
  // Selection and hover halos. Display-only: never given to either picking path. Absent only on a
  // resource that was not built by this constructor.
  private readonly halo: ViewportHaloPresentation | null;
  private themePresentation: ViewportThemePresentation = "light";
  private gridVisible = true;
  private authoredLoadsVisible = true;
  private actualOdRadiusByPipe: ReadonlyMap<EntityKey, number> = new Map();
  private resultColours: ResultColourTable | null = null;
  private renderOrigin: Readonly<Vec3> = Object.freeze({ x: 0, y: 0, z: 0 });
  private labelUpdater: (() => void) | null = null;
  loadProfile?: EntityKey;
  private obstacles: readonly LabelBox[] = [];
  private overlayLabelUpdater: (() => void) | null = null;
  private disposed = false;
  private contextStatus: ViewportContextStatus = "ready";
  private contextLostCount = 0;
  private contextRestoredCount = 0;
  private frameSubmissionSequence = 0;
  private cameraChangeSequence = ++nextViewportCameraSequence;
  private navigationAdvancing = false;
  private suppressControlsChange = false;
  /**
   * The person's gesture with the controls: pressed (from the controls' start), released (after
   * their end, until the render loop has applied what the gesture asked), or none.
   */
  private gesture: "pressed" | "released" | null = null;
  /**
   * Whether the person's input asked the camera to move during the gesture: a pointer that travelled
   * more than INPUT_TRAVEL_DEVICE_PX device pixels while pressed, or a wheel. A pose change with no
   * such input is the controls' own normalisation (it recomputes the pose from spherical
   * coordinates; looking straight down, as the Top view does, it moves the polar angle by 1e-6),
   * never the person's move.
   */
  private inputMoved = false;
  /** Each pointer pressed on the canvas: where its travel is measured from (where it went down, or
   * where it was when a programmatic pose re-armed the gesture) and where it is now, in CSS pixels. */
  private readonly pointersDown = new Map<number, { x: number; y: number; currentX: number; currentY: number }>();

  private notePointerDown(event: Pick<PointerEvent, "pointerId" | "clientX" | "clientY">): void {
    if (this.pointersDown.size === 0) this.inputMoved = false;
    this.pointersDown.set(event.pointerId, { x: event.clientX, y: event.clientY, currentX: event.clientX, currentY: event.clientY });
  }

  private notePointerMove(event: Pick<PointerEvent, "pointerId" | "clientX" | "clientY">): void {
    const down = this.pointersDown.get(event.pointerId);
    if (!down) return;
    down.currentX = event.clientX;
    down.currentY = event.clientY;
    if (this.inputMoved) return;
    const ratio = typeof window === "undefined" ? 1 : window.devicePixelRatio || 1;
    if (Math.hypot(event.clientX - down.x, event.clientY - down.y) * ratio > INPUT_TRAVEL_DEVICE_PX) this.inputMoved = true;
  }

  private notePointerUp(event: Pick<PointerEvent, "pointerId">): void {
    this.pointersDown.delete(event.pointerId);
  }

  /** A wheel the controls consume: they dolly only on a vertical delta, and only while zoom is on. */
  private noteWheel(event: Pick<WheelEvent, "deltaY">): void {
    if (event.deltaY === 0 || this.controls.enabled === false || this.controls.enableZoom === false) return;
    this.inputMoved = true;
  }

  /**
   * A programmatic pose while a pointer is pressed (a view button pressed from the keyboard during a
   * drag, a refit for a new canvas size): the gesture is armed again from where the pointer is now,
   * so that its movement after the pose is the person's move, even though the controls send no new
   * start.
   */
  private rearmGesture(): void {
    this.gesture = "pressed";
    this.inputMoved = false;
    for (const pointer of this.pointersDown.values()) {
      pointer.x = pointer.currentX;
      pointer.y = pointer.currentY;
    }
  }

  private noteGestureStart(): void {
    this.gesture = "pressed";
  }

  /** A pose change during a gesture whose input moved: the person moved the camera. */
  private noteGestureMove(): void {
    if (!this.gesture || !this.inputMoved) return;
    this.clearGesture();
    this.options.onCameraMovedByPerson?.(this);
  }

  private noteGestureEnd(): void {
    if (this.gesture === "pressed") this.gesture = "released";
  }

  private clearGesture(): void {
    this.gesture = null;
    this.inputMoved = false;
  }

  // Bound once: the canvas's input listeners, added before the controls' own (capture, on the
  // target), so that the input is known when the controls apply it.
  private readonly handleInputPointerDown = (event: PointerEvent): void => this.notePointerDown(event);
  private readonly handleInputPointerMove = (event: PointerEvent): void => this.notePointerMove(event);
  private readonly handleInputPointerUp = (event: PointerEvent): void => this.notePointerUp(event);
  private readonly handleInputWheel = (event: WheelEvent): void => this.noteWheel(event);
  private presentationBottomInsetPx = 0;
  private readonly ownership = new ViewportOwnershipLedger(this.resourceGeneration);
  // The edge line is one CSS pixel wide, which is this many device pixels. It is the renderer's
  // pixel ratio, read where that ratio is set, once, and never per frame.
  private readonly figureEdgeWidth: number;

  constructor(
    readonly host: HTMLDivElement,
    private readonly options: ViewportResourceOptions = {}
  ) {
    this.scene.background = new THREE.Color(sceneBackground(this.themePresentation));
    this.camera = new THREE.PerspectiveCamera(42, safeAspect(host), 0.1, 10_000);
    // Why: OrbitControls computes its polar axis from camera.up once, during construction.
    if (options.up) this.camera.up.copy(options.up);
    this.renderer = new THREE.WebGLRenderer({ antialias: true });
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    this.figureEdgeWidth = this.renderer.getPixelRatio();
    this.renderer.setSize(Math.max(1, host.clientWidth), Math.max(1, host.clientHeight));
    host.replaceChildren(this.renderer.domElement);

    this.controls = new OrbitControls(this.camera, this.renderer.domElement);
    this.controls.enableDamping = true;
    this.controls.dampingFactor = 0.08;
    this.scene.add(this.modelLayer, this.authoredLoadLayer, this.resultLayer, this.diagnosticLayer, this.routingLayer);
    // The halo accounts to the ledger for exactly what it creates, and disposes it itself: its
    // masks share the figure's geometries, which the layers own.
    this.halo = new ViewportHaloPresentation({
      created: (counts) => this.ownership.createLifecycle(counts),
      disposed: (counts) => this.ownership.disposeLifecycle(counts)
    });
    this.halo.setTheme(this.themePresentation);
    this.scene.add(this.halo.group);
    // No light: every material in the scene is unlit (the matte figure, the load arrows, the
    // lines, the selection cue), so a drawn colour is its token.
    const gizmoAxes = new THREE.AxesHelper(1.25);
    gizmoAxes.userData.gizmoAxes = true;
    this.gizmoScene.add(gizmoAxes);
    this.gizmoScene.add(
      gizmoAxisLabel("X", 0, new THREE.Vector3(1.48, 0, 0)),
      gizmoAxisLabel("Y", 1, new THREE.Vector3(0, 1.48, 0)),
      gizmoAxisLabel("Z", 2, new THREE.Vector3(0, 0, 1.48))
    );
    applyGizmoThemePresentation(this.gizmoScene, "light");
    this.ownership.createObjects(this.gizmoScene.children);

    this.scheduler = new ViewportInvalidationScheduler(
      (time) => this.render(time),
      undefined,
      undefined,
      (pendingCount) => this.options.onOwnedRafCountChange?.(this, pendingCount)
    );
    this.controls.addEventListener("change", this.handleControlsChange);
    this.controls.addEventListener("start", this.handleControlsStart);
    this.controls.addEventListener("end", this.handleControlsEnd);
    this.renderer.domElement.addEventListener("webglcontextlost", this.handleContextLost);
    this.renderer.domElement.addEventListener("webglcontextrestored", this.handleContextRestored);
    for (const [type, listener] of this.inputListeners()) this.renderer.domElement.addEventListener(type, listener, { capture: true, passive: true });
    window.addEventListener("resize", this.resize);
    document.addEventListener("visibilitychange", this.handleVisibilityChange);
    // The view's one ResizeObserver: the canvas host, and the furniture watched through observeSize.
    this.resizeObserver = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(this.handleSizes);
    this.resizeObserver?.observe(host);
    this.ownership.createLifecycle({
      controls: 1,
      eventBindings: 7 + INPUT_LISTENER_COUNT,
      resizeObservers: this.resizeObserver ? 1 : 0
    });
    this.resize();
    if (document.visibilityState === "hidden") this.scheduler.pause();
    this.options.onContextStatus?.("ready");
    this.notifyResourceStateChange(false);
  }

  get origin(): Readonly<Vec3> {
    return this.renderOrigin;
  }

  get labelObstacles(): readonly LabelBox[] {
    return this.obstacles;
  }

  get pendingAppOwnedRafCount(): number {
    return this.scheduler.pendingCount;
  }

  get submissionSequence(): number {
    return this.frameSubmissionSequence;
  }

  get cameraSequence(): number {
    return this.cameraChangeSequence;
  }

  /** Moves only the painted orientation frame clear of shell furniture. */
  setPresentationBottomInsetPx(value: number): void {
    const next = Number.isFinite(value) ? Math.max(0, Math.round(value)) : 0;
    if (next === this.presentationBottomInsetPx) return;
    this.presentationBottomInsetPx = next;
    this.invalidate();
  }

  get ownershipSnapshot(): ViewportOwnershipSnapshot {
    return this.ownership.snapshot();
  }

  get contextSnapshot(): Readonly<{
    generation: number;
    canvasConnected: boolean;
    lostCount: number;
    restoredCount: number;
  }> {
    return Object.freeze({
      generation: this.resourceGeneration,
      canvasConnected: this.renderer.domElement.isConnected,
      lostCount: this.contextLostCount,
      restoredCount: this.contextRestoredCount
    });
  }

  get projectionAvailable(): boolean {
    return !this.disposed && this.contextStatus === "ready" && this.renderer.domElement.isConnected;
  }

  setOrigin(origin: Readonly<Vec3>): void {
    if (![origin.x, origin.y, origin.z].every(Number.isFinite)) {
      throw new Error("Viewport render origin must be finite.");
    }
    this.cancelNavigation();
    const localShift = new THREE.Vector3(
      this.renderOrigin.x - origin.x,
      this.renderOrigin.y - origin.y,
      this.renderOrigin.z - origin.z
    );
    this.camera.position.add(localShift);
    this.controls.target.add(localShift);
    this.renderOrigin = Object.freeze({ x: origin.x, y: origin.y, z: origin.z });
    // The next primitive inventory replaces this temporary origin translation.
    this.selectionPresentation?.group.position.add(localShift);
    this.camera.updateMatrixWorld();
    this.markCameraProjectionChanged();
    this.invalidate();
  }

  setPickables(pickables: readonly THREE.Object3D[]): void {
    this.pickables = [...pickables];
  }

  setPointPrimitives(index: GeometryIndex, primitives: readonly PointPickPrimitive[], marks:readonly SelectionMarker[]=[]): void {
    this.modelIndex = index;
    this.pointPrimitives = primitives;
    if (this.selectionPresentation) {
      this.ownership.disposeObjects([this.selectionPresentation.group]);
      disposeObjectChildren(this.selectionPresentation.group);
      this.scene.remove(this.selectionPresentation.group);
    }
    this.selectionPresentation = new ViewportSelectionPresentation(marks.length ? [...primitives,...marks] : primitives);
    this.scene.add(this.selectionPresentation.group);
    this.ownership.createObjects([this.selectionPresentation.group]);
    this.updateSelectionCue();
    this.notifyResourceStateChange(false);
    this.invalidate();
  }

  setActualOdRadiusByPipe(radii: ReadonlyMap<EntityKey, number>): void {
    this.actualOdRadiusByPipe = new Map(radii);
  }

  setLabelUpdater(updater: (() => void) | null): void {
    this.labelUpdater = updater;
  }

  /** The result overlay's own canvas labels (the contour's numbers), placed after each main
   * render as the entity labels are, or none. */
  setOverlayLabelUpdater(updater: (() => void) | null): void {
    this.overlayLabelUpdater = updater;
  }

  /**
   * Result colour on the model's tubes (design system 6.7), or none. Kept, so a rebuilt model
   * layer takes it again. Display only: instance colours are rewritten in place, once per call,
   * and nothing is created, disposed or done per frame.
   */
  setResultColourPresentation(table: ResultColourTable | null): void {
    if (table === this.resultColours) return;
    this.resultColours = table;
    // A dimmed batch keeps its own instance order, and is painted by its own keys.
    applyResultColourPresentation([this.modelLayer], table);
    this.invalidate();
  }

  setSelectionPresentation(selectedKeys: readonly EntityKey[]): void {
    this.selectedKeys = new Set(selectedKeys);
    applySelectionPresentation(
      [this.modelLayer, this.authoredLoadLayer, this.resultLayer, this.diagnosticLayer],
      this.selectedKeys,
      this.themePresentation
    );
    this.syncHalo();
    this.updateSelectionCue();
    this.invalidate();
  }

  /**
   * The hovered element, or none. Display-only. A change costs one scan for the key, one halo
   * instance and one invalidation; the same key again costs nothing. A selected or hidden element
   * shows no hover halo.
   */
  setHoverPresentation(hoveredKey: EntityKey | null): void {
    if (hoveredKey === this.hoveredKey) return;
    this.hoveredKey = hoveredKey;
    this.halo?.syncHover([this.modelLayer], this.selectedKeys, this.hiddenKeys, this.hoveredKey);
    this.invalidate();
  }

  get activeTheme() { return this.themePresentation; }

  setThemePresentation(theme: ViewportThemePresentation): void {
    this.themePresentation = theme;
    applyThemePresentation(this.scene, theme);
    applyGizmoThemePresentation(this.gizmoScene, theme);
    // All five layers: the routing layer holds role colours too, though never a selection.
    applyPalettePresentation(
      [this.modelLayer, this.authoredLoadLayer, this.resultLayer, this.diagnosticLayer, this.routingLayer],
      theme,
      this.figureEdgeWidth
    );
    applySelectionPresentation(
      [this.modelLayer, this.authoredLoadLayer, this.resultLayer, this.diagnosticLayer],
      this.selectedKeys,
      this.themePresentation
    );
    // In place: two colour uniforms, nothing created or disposed.
    this.halo?.setTheme(theme);
    this.updateSelectionCue();
    this.invalidate();
  }

  setAuxiliaryVisibility(gridVisible: boolean, authoredLoadsVisible: boolean): void {
    this.gridVisible = gridVisible;
    this.authoredLoadsVisible = authoredLoadsVisible;
    this.applyAuxiliaryVisibility();
    this.invalidate();
  }

  setVisibilityPresentation(hiddenKeys: ReadonlySet<EntityKey>, dimmedKeys: ReadonlySet<EntityKey> = new Set()): void {
    this.hiddenKeys = new Set(hiddenKeys);
    this.dimmedKeys = new Set(dimmedKeys);
    this.applyLayerVisibility();
    this.syncHalo();
    this.updateSelectionCue();
    this.invalidate();
  }

  markCameraProjectionChanged(): void {
    this.cameraChangeSequence = ++nextViewportCameraSequence;
    this.options.onCameraChange?.(this);
  }

  replaceLayer(layer: THREE.Group, objects: readonly THREE.Object3D[]): void {
    this.ownership.disposeObjects(layer.children);
    disposeObjectChildren(layer);
    layer.clear();
    // three reports an error when `add` is called with no object; an empty layer adds nothing.
    if (objects.length > 0) layer.add(...objects);
    prepareViewportDimming(objects);
    this.ownership.createObjects(objects);
    if (layer === this.modelLayer) applyResultColourPresentation(objects, this.resultColours);
    applyThemePresentation(this.scene, this.themePresentation);
    // The incoming objects were built without a theme; paint them for the current one so a
    // rebuilt layer is right without a theme change.
    applyPalettePresentation(objects, this.themePresentation, this.figureEdgeWidth);
    applySelectionPresentation(
      [this.modelLayer, this.authoredLoadLayer, this.resultLayer, this.diagnosticLayer],
      this.selectedKeys,
      this.themePresentation
    );
    this.applyLayerVisibility();
    this.applyAuxiliaryVisibility();
    // After the layer holds its new objects: halos of geometries that left with the old layer are
    // disposed, and the selected and hovered elements are haloed from the new ones.
    this.syncHalo();
    this.notifyResourceStateChange(false);
    this.invalidate();
  }

  /**
   * The undeformed ghost: these model-layer entities draw at the dimmed opacity, through the
   * same dim batches as isolation, so nothing is created or disposed. The deformed shape and the
   * other layers keep their opacity. Hide still wins; dimmed geometry stays selectable.
   */
  setUndeformedGhostPresentation(ghostKeys: ReadonlySet<EntityKey>): void {
    this.ghostKeys = new Set(ghostKeys);
    this.applyLayerVisibility();
    this.invalidate();
  }

  private applyLayerVisibility(): void {
    const dimmed = this.dimmedKeys ?? new Set<EntityKey>();
    const ghost = this.ghostKeys ?? new Set<EntityKey>();
    applyVisibilityPresentation([this.modelLayer], this.hiddenKeys, ghost.size ? new Set([...dimmed, ...ghost]) : dimmed);
    applyVisibilityPresentation([this.authoredLoadLayer, this.resultLayer, this.diagnosticLayer], this.hiddenKeys, dimmed);
  }

  /**
   * Halos follow the model layer alone: the elements the product draws and picks. A load arrow and
   * a deformed overlay carry their owner's key for visibility, and are not the element.
   */
  private syncHalo(): void {
    this.halo?.sync([this.modelLayer], this.selectedKeys, this.hiddenKeys, this.hoveredKey);
  }

  private updateSelectionCue(): void {
    this.selectionPresentation?.update(
      this.selectedKeys, this.hiddenKeys,
      selectedColour(this.themePresentation),
      selectionCueRim(this.themePresentation),
      this.renderer.getPixelRatio()
    );
  }

  private applyAuxiliaryVisibility(): void {
    const ground = this.modelLayer.getObjectByName("viewport-reference-ground") ??
      this.diagnosticLayer.getObjectByName("viewport-reference-ground");
    if (ground) ground.visible = this.gridVisible;
    this.authoredLoadLayer.visible = this.authoredLoadsVisible;
  }

  pick(event: { clientX: number; clientY: number }): EntityRef | null {
    if (this.modelIndex) {
      return pickPointPrimitive(this.pointPrimitives, {
        index: this.modelIndex,
        renderOrigin: this.renderOrigin,
        camera: this.camera,
        canvas: this.renderer.domElement,
        clientX: event.clientX,
        clientY: event.clientY,
        hiddenKeys: this.hiddenKeys,
        actualOdRadiusByPipe: this.actualOdRadiusByPipe
      });
    }
    const pointer = eventNdc(this.renderer.domElement, event);
    this.raycaster.setFromCamera(pointer, this.camera);
    for (const hit of this.raycaster.intersectObjects(this.pickables, true)) {
      let object: THREE.Object3D | null = hit.object;
      while (object) {
        if (object.userData?.entityRef) return object.userData.entityRef as EntityRef;
        object = object.parent;
      }
    }
    return null;
  }

  authoredToLocal(authored: Readonly<Vec3>): Vec3 {
    return authoredToLocal(authored, this.renderOrigin);
  }

  localToAuthored(local: Readonly<Vec3>): Vec3 {
    return localToAuthored(local, this.renderOrigin);
  }

  projectToAuthoredPlane(
    event: { clientX: number; clientY: number },
    normal: Readonly<Vec3>,
    authoredConstant: number
  ): Vec3 | null {
    if (![normal.x, normal.y, normal.z, authoredConstant].every(Number.isFinite)) return null;
    const localConstant =
      normal.x * this.renderOrigin.x + normal.y * this.renderOrigin.y + normal.z * this.renderOrigin.z - authoredConstant;
    const plane = new THREE.Plane(new THREE.Vector3(normal.x, normal.y, normal.z), localConstant);
    this.raycaster.setFromCamera(eventNdc(this.renderer.domElement, event), this.camera);
    const intersection = new THREE.Vector3();
    if (!this.raycaster.ray.intersectPlane(plane, intersection)) return null;
    return this.localToAuthored(intersection);
  }

  invalidate = (): void => {
    this.scheduler.invalidate();
  };

  private inputListeners(): ReadonlyArray<readonly [string, EventListener]> {
    const listeners: ReadonlyArray<readonly [string, EventListener]> = [
      ["pointerdown", this.handleInputPointerDown as EventListener],
      ["pointermove", this.handleInputPointerMove as EventListener],
      ["pointerup", this.handleInputPointerUp as EventListener],
      ["pointercancel", this.handleInputPointerUp as EventListener],
      ["wheel", this.handleInputWheel as EventListener]
    ];
    return listeners;
  }

  /**
   * Clear OrbitControls' retained damping offsets without moving the visible
   * camera. OrbitControls has no public stop-inertia method, but disabling
   * damping for one supported update clears its pending rotation/pan state.
   * The exact public camera/target pose is restored before returning.
   */
  cancelNavigation(options?: Readonly<{ keepGesture?: boolean }>): void {
    // A programmatic pose follows: nothing pending is the person's. A pointer still pressed has its
    // gesture armed again from where it is now (a view button pressed from the keyboard during a
    // drag, or a refit for a new canvas size, and the drag that follows is still the person's). The
    // render loop retiring a settled damping tail keeps the gesture as it is.
    if (!options?.keepGesture) {
      if (this.pointersDown.size > 0) this.rearmGesture();
      else this.clearGesture();
    }
    if (this.disposed || !this.navigationAdvancing) return;
    // The local Three addon declaration intentionally exposes only the
    // controls surface used by the app. OrbitControls' runtime API includes
    // autoRotate, which must be suspended alongside damping while its retained
    // deltas are consumed.
    const navigationControls = this.controls as typeof this.controls & { autoRotate: boolean };
    const position = this.camera.position.clone();
    const quaternion = this.camera.quaternion.clone();
    const target = navigationControls.target.clone();
    const zoom = this.camera.zoom;
    const dampingEnabled = navigationControls.enableDamping;
    const autoRotateEnabled = navigationControls.autoRotate;
    this.suppressControlsChange = true;
    try {
      navigationControls.enableDamping = false;
      navigationControls.autoRotate = false;
      navigationControls.update();
    } finally {
      navigationControls.enableDamping = dampingEnabled;
      navigationControls.autoRotate = autoRotateEnabled;
      navigationControls.target.copy(target);
      this.camera.position.copy(position);
      this.camera.quaternion.copy(quaternion);
      this.camera.zoom = zoom;
      this.camera.updateProjectionMatrix();
      this.camera.updateMatrixWorld(true);
      this.navigationAdvancing = false;
      this.suppressControlsChange = false;
    }
  }

  dispose(): void {
    if (this.disposed) return;
    this.disposed = true;
    this.scheduler.dispose();
    this.resizeObserver?.disconnect();
    this.sizeWatchers.clear();
    window.removeEventListener("resize", this.resize);
    document.removeEventListener("visibilitychange", this.handleVisibilityChange);
    this.controls.removeEventListener("change", this.handleControlsChange);
    this.controls.removeEventListener("start", this.handleControlsStart);
    this.controls.removeEventListener("end", this.handleControlsEnd);
    this.renderer.domElement.removeEventListener("webglcontextlost", this.handleContextLost);
    this.renderer.domElement.removeEventListener("webglcontextrestored", this.handleContextRestored);
    for (const [type, listener] of this.inputListeners()) this.renderer.domElement.removeEventListener(type, listener, { capture: true });
    // The halo first: it leaves the scene, counts out what it created and disposes it, and never
    // touches the geometries it shares with the layers, which the walk below counts and disposes.
    this.halo?.dispose();
    this.ownership.disposeObjects(this.scene.children);
    this.ownership.disposeObjects(this.gizmoScene.children);
    this.ownership.disposeLifecycle({
      controls: 1,
      eventBindings: 7 + INPUT_LISTENER_COUNT,
      resizeObservers: this.resizeObserver ? 1 : 0
    });
    this.controls.dispose();
    disposeObjectChildren(this.scene);
    disposeObjectChildren(this.gizmoScene);
    this.renderer.renderLists.dispose();
    this.renderer.dispose();
    this.renderer.forceContextLoss();
    this.pickables = [];
    this.pointPrimitives = [];
    this.modelIndex = null;
    this.selectionPresentation = null;
    this.hiddenKeys = new Set();
    this.dimmedKeys = new Set();
    this.actualOdRadiusByPipe = new Map();
    this.labelUpdater = null;
    this.overlayLabelUpdater = null;
    this.host.replaceChildren();
    this.notifyResourceStateChange(true);
  }

  /** A new drawing must reach the renderer even when WebKit has suspended animation frames.
   * Keep navigation paused while covered. Only submit the explicit change. */
  presentChange(): void {
    if (document.visibilityState === "hidden") this.render(performance.now());
    else this.scheduler.invalidate();
  }

  private render(_time: number): boolean {
    if (this.disposed || this.contextStatus !== "ready") return false;
    let navigationContinues = false;
    if (this.navigationAdvancing) {
      const position = this.camera.position.clone();
      const quaternion = this.camera.quaternion.clone();
      const target = this.controls.target.clone();
      const zoom = this.camera.zoom;
      this.suppressControlsChange = true;
      try {
        navigationContinues = this.controls.update();
      } finally {
        this.suppressControlsChange = false;
      }
      const cameraChanged = !position.equals(this.camera.position) ||
        !quaternion.equals(this.camera.quaternion) ||
        !target.equals(this.controls.target) ||
        zoom !== this.camera.zoom;
      if (cameraChanged) {
        this.markCameraProjectionChanged();
        this.noteGestureMove();
      }
      // Released with nothing left to apply and no move noted: a press that did not move the camera.
      if (!navigationContinues && this.gesture === "released") this.clearGesture();
      // OrbitControls retains a sub-EPS damping tail when update() returns
      // false. Clear it now so a later presentation-only frame cannot revive
      // the old gesture. (The person's gesture, if still pressed, stays theirs.)
      if (!navigationContinues) this.cancelNavigation({ keepGesture: true });
    }
    this.renderer.setScissorTest(false);
    this.renderer.setViewport(0, 0, Math.max(1, this.host.clientWidth), Math.max(1, this.host.clientHeight));
    this.renderer.render(this.scene, this.camera);
    const submittedAt = performance.now();
    const submissionSequence = ++this.frameSubmissionSequence;
    // Keep this bounded six-scalar record as ordinary render bookkeeping so a
    // later diagnostics read never has to cause another frame.
    const rendererInfo = copyRendererInfo(this.renderer.info);
    this.renderGizmo();
    this.labelUpdater?.();
    this.overlayLabelUpdater?.();
    // Renderer diagnostics are captured in the actual main-render completion
    // path above. Presentation timing comes from the external compositor
    // witness; diagnostics must not schedule an additional app-owned RAF.
    this.options.onAfterMainFrame?.(this, submittedAt, submissionSequence, rendererInfo);
    return navigationContinues;
  }

  private renderGizmo(): void {
    const width = Math.max(1, this.host.clientWidth);
    const height = Math.max(1, this.host.clientHeight);
    const configuredBottomInset = Number.isFinite(this.presentationBottomInsetPx)
      ? Math.max(0, Math.round(this.presentationBottomInsetPx))
      : 0;
    const bottomInset = Math.min(configuredBottomInset, Math.max(0, height - 1));
    const availableHeight = Math.max(1, height - bottomInset);
    const size = Math.min(GIZMO_MAX_CSS_SIZE, Math.floor(Math.min(width, availableHeight)));
    const insetX = Math.min(8, Math.max(0, width - size));
    const insetY = bottomInset + Math.min(8, Math.max(0, availableHeight - size));
    const offset = this.camera.position.clone().sub(this.controls.target);
    if (offset.lengthSq() === 0) offset.set(0, 0, 1);
    // Fit the full enlarged axis-label sprite envelope inside the square
    // scissor across the accepted orbit envelope while projecting legible
    // XYZ glyphs.
    this.gizmoCamera.position.copy(offset.normalize().multiplyScalar(GIZMO_CAMERA_DISTANCE));
    this.gizmoCamera.up.copy(this.camera.up);
    this.gizmoCamera.lookAt(0, 0, 0);
    const previousViewport = this.renderer.getViewport(new THREE.Vector4());
    const previousScissor = this.renderer.getScissor(new THREE.Vector4());
    const previousScissorTest = this.renderer.getScissorTest();
    const previousAutoClear = this.renderer.autoClear;
    this.renderer.setScissorTest(true);
    this.renderer.setScissor(insetX, insetY, size, size);
    this.renderer.setViewport(insetX, insetY, size, size);
    this.renderer.clearDepth();
    this.renderer.autoClear = false;
    this.renderer.render(this.gizmoScene, this.gizmoCamera);
    // Why: Scissors use a bottom-left origin and CSS labels use a top-left origin.
    const bottom=height-insetY;
    this.obstacles=[{left:insetX,top:bottom-size,right:insetX+size,bottom}];
    this.renderer.autoClear = previousAutoClear;
    this.renderer.setScissor(previousScissor);
    this.renderer.setViewport(previousViewport);
    this.renderer.setScissorTest(previousScissorTest);
  }

  private readonly sizeWatchers = new Map<Element, Set<() => void>>();

  /**
   * Calls back when the element's size changes, through the view's one ResizeObserver (so the
   * ledger's count of observers stays the view's whole count). Returns the function that stops it.
   */
  observeSize(element: Element, callback: () => void): () => void {
    const observer = this.resizeObserver;
    if (this.disposed || !observer || element === this.host) return () => {};
    let callbacks = this.sizeWatchers.get(element);
    if (!callbacks) {
      callbacks = new Set();
      this.sizeWatchers.set(element, callbacks);
      observer.observe(element);
    }
    callbacks.add(callback);
    return () => {
      const current = this.sizeWatchers.get(element);
      if (!current?.delete(callback) || current.size > 0) return;
      this.sizeWatchers.delete(element);
      if (!this.disposed) observer.unobserve(element);
    };
  }

  private deliverSizes(entries: readonly Pick<ResizeObserverEntry, "target">[]): void {
    let hostChanged = false;
    const callbacks = new Set<() => void>();
    for (const entry of entries) {
      if (entry.target === this.host) hostChanged = true;
      else for (const callback of this.sizeWatchers.get(entry.target) ?? []) callbacks.add(callback);
    }
    if (hostChanged) this.resize();
    for (const callback of callbacks) callback();
  }

  private readonly handleSizes = (entries: ResizeObserverEntry[]): void => this.deliverSizes(entries);

  readonly resize = (): void => {
    if (this.disposed) return;
    const width = this.host.clientWidth;
    const height = this.host.clientHeight;
    // Why: A revision read hides the old frame. Its zero layout size must not shrink the next frame.
    if (!width || !height) return;
    this.camera.aspect = width / height;
    this.camera.updateProjectionMatrix();
    this.renderer.setSize(width, height);
    // The halo's width and its pixel arithmetic: read here, where the renderer is sized, never per frame.
    this.halo?.setViewportFromRenderer(this.renderer);
    this.markCameraProjectionChanged();
    this.options.onResize?.(this, width, height);
    this.invalidate();
  };

  private handleContextLost = (event: Event): void => {
    event.preventDefault();
    this.contextLostCount += 1;
    this.contextStatus = "lost";
    this.cancelNavigation();
    this.scheduler.pause();
    this.options.onContextStatus?.("lost");
    this.notifyResourceStateChange(false);
  };

  private handleContextRestored = (): void => {
    this.contextRestoredCount += 1;
    this.contextStatus = "restoring";
    this.options.onContextStatus?.("restoring");
    this.options.onRestore?.();
    this.contextStatus = "ready";
    this.options.onContextStatus?.("ready");
    this.notifyResourceStateChange(false);
    if (document.visibilityState === "hidden") {
      this.scheduler.pause();
      this.presentChange();
    } else {
      this.scheduler.resume();
    }
  };

  private handleVisibilityChange = (): void => {
    if (document.visibilityState === "hidden") {
      this.cancelNavigation();
      this.scheduler.pause();
      return;
    }
    if (this.contextStatus === "ready") this.scheduler.resume();
  };

  private handleControlsChange = (): void => {
    if (this.suppressControlsChange) return;
    // A change the controls report outside the render loop is their own input moving the camera.
    this.noteGestureMove();
    this.navigationAdvancing = true;
    this.markCameraProjectionChanged();
    this.invalidate();
  };

  private handleControlsStart = (): void => {
    this.navigationAdvancing = true;
    this.noteGestureStart();
    this.invalidate();
  };

  private handleControlsEnd = (): void => {
    // The controls apply a gesture's movement in the render loop (below), which may come after the
    // gesture ends (a wheel, a quick flick): the gesture stays pending until that loop has applied
    // it or found nothing to apply.
    this.noteGestureEnd();
    this.navigationAdvancing = true;
    this.invalidate();
  };

  private notifyResourceStateChange(retired: boolean): void {
    this.recordOwnedResourceSnapshot();
    this.options.onResourceStateChange?.(this, retired);
  }

  private recordOwnedResourceSnapshot(): void {
    const snapshot = Object.freeze({
      ownedPendingRafCount: this.pendingAppOwnedRafCount,
      owned: this.ownershipSnapshot,
      context: this.contextSnapshot
    });
    if (!latestOwnedViewportResourceSnapshot ||
        snapshot.context.generation >= latestOwnedViewportResourceSnapshot.context.generation) {
      latestOwnedViewportResourceSnapshot = snapshot;
    }
  }
}

function gizmoAxisLabel(label: "X" | "Y" | "Z", axisIndex: 0 | 1 | 2, position: THREE.Vector3): THREE.Sprite {
  const canvas = document.createElement("canvas");
  canvas.width = 64;
  canvas.height = 64;
  const texture = new THREE.CanvasTexture(canvas);
  texture.colorSpace = THREE.SRGBColorSpace;
  texture.needsUpdate = true;
  const sprite = new THREE.Sprite(new THREE.SpriteMaterial({ map: texture, depthTest: false, transparent: true }));
  sprite.userData.gizmoAxisLabel = label;
  sprite.userData.gizmoAxisIndex = axisIndex;
  sprite.userData.gizmoCanvas = canvas;
  sprite.position.copy(position);
  sprite.scale.setScalar(GIZMO_AXIS_LABEL_WORLD_SIZE);
  return sprite;
}

function paintGizmoAxisLabel(canvas: HTMLCanvasElement, label: "X" | "Y" | "Z", color: number, badge: number): void {
  const context = canvas.getContext("2d");
  if (context) {
    context.clearRect(0, 0, 64, 64);
    context.fillStyle = `#${badge.toString(16).padStart(6, "0")}`;
    context.beginPath();
    context.arc(32, 32, 28, 0, Math.PI * 2);
    context.fill();
    context.fillStyle = `#${color.toString(16).padStart(6, "0")}`;
    context.font = `700 ${GIZMO_AXIS_LABEL_FONT_PX}px sans-serif`;
    context.textAlign = "center";
    context.textBaseline = "middle";
    context.fillText(label, 32, 34);
  }
}

function safeAspect(host: HTMLElement): number {
  return Math.max(1, host.clientWidth) / Math.max(1, host.clientHeight);
}

function eventNdc(element: HTMLElement, event: { clientX: number; clientY: number }): THREE.Vector2 {
  const rect = element.getBoundingClientRect();
  const width = rect.width || element.clientWidth || 1;
  const height = rect.height || element.clientHeight || 1;
  const left = rect.width ? rect.left : 0;
  const top = rect.height ? rect.top : 0;
  return new THREE.Vector2(
    ((event.clientX - left) / width) * 2 - 1,
    -(((event.clientY - top) / height) * 2 - 1)
  );
}

export function disposeObjectChildren(root: THREE.Object3D): void {
  const geometries = new Set<THREE.BufferGeometry>();
  const materials = new Set<THREE.Material>();
  const textures = new Set<THREE.Texture>();
  const instances = new Set<THREE.InstancedMesh>();
  root.traverse((object) => {
    if (object instanceof THREE.InstancedMesh) instances.add(object);
    const renderable = object as THREE.Object3D & {
      geometry?: THREE.BufferGeometry;
      material?: THREE.Material | THREE.Material[];
    };
    if (renderable.geometry) geometries.add(renderable.geometry);
    const ownedMaterials = Array.isArray(renderable.material) ? renderable.material : renderable.material ? [renderable.material] : [];
    for (const material of ownedMaterials) {
      materials.add(material);
      for (const value of Object.values(material)) if (value instanceof THREE.Texture) textures.add(value);
    }
  });
  for (const instance of instances) instance.dispose();
  for (const texture of textures) texture.dispose();
  for (const geometry of geometries) geometry.dispose();
  for (const material of materials) material.dispose();
}

function objectMaterials(object: THREE.Object3D): THREE.Material[] {
  const material = (object as THREE.Object3D & { material?: THREE.Material | THREE.Material[] }).material;
  return Array.isArray(material) ? material : material ? [material] : [];
}

/**
 * Every instance at its mesh's base colour, or at its result colour where the mesh carries a
 * result colour table for that instance's element. Selection does not enter: it is a halo.
 */
function paintInstancedBase(mesh: THREE.InstancedMesh): void {
  const keys = mesh.userData.instanceEntityKeys as readonly EntityKey[];
  const base = scratchBaseColor.setHex(mesh.userData.viewportBaseColor as number);
  const table = mesh.userData.viewportResultColours as ResultColourTable | undefined;
  const theme = (mesh.userData.viewportPaintedTheme as ViewportThemePresentation | undefined) ?? DEFAULT_VIEWPORT_PALETTE_THEME;
  for (let index = 0; index < keys.length; index += 1) {
    const result = table?.get(keys[index]);
    mesh.setColorAt(index, result ? scratchSecondColor.setHex(result[theme]) : base);
  }
  if (mesh.instanceColor) mesh.instanceColor.needsUpdate = true;
}

type GridPaletteRoles = Readonly<{ centreLine: ViewportPaletteRole; line: ViewportPaletteRole }>;

/** The figure's own theme values: the shade ratio, and the edge line where the material draws one. */
function paintFigureShade(object: THREE.Object3D, theme: ViewportThemePresentation, edgeWidth = 1): void {
  for (const material of objectMaterials(object)) {
    if (!isFigureMaterial(material)) continue;
    setFigureShadeRatio(material, viewportShadeRatio(theme));
    setFigureEdge(material, viewportTokenColour(theme, "canvas.edge").hex, edgeWidth);
  }
}

function paintObjectForTheme(object: THREE.Object3D, theme: ViewportThemePresentation, edgeWidth = 1): void {
  paintFigureShade(object, theme, edgeWidth);
  // A result contour sleeve holds both themes' vertex colours and has no palette role.
  paintResultContourTheme(object, theme);
  const gridRoles = object.userData.viewportPaletteGridRoles as GridPaletteRoles | undefined;
  if (gridRoles && object instanceof THREE.LineSegments) paintGridColors(object, gridRoles, theme);
  const role: unknown = object.userData.viewportPaletteRole;
  if (!isViewportPaletteRole(role)) return;
  const hex = viewportRoleHex(theme, role);
  if (object instanceof THREE.InstancedMesh) {
    object.userData.viewportBaseColor = hex;
    object.userData.viewportPaintedTheme = theme;
    const base = scratchBaseColor.setHex(hex);
    const table = object.userData.viewportResultColours as ResultColourTable | undefined;
    const keys = object.userData.instanceEntityKeys as readonly EntityKey[] | undefined;
    for (let index = 0; index < object.count; index += 1) {
      const result = table && keys ? table.get(keys[index]) : undefined;
      object.setColorAt(index, result ? scratchSecondColor.setHex(result[theme]) : base);
    }
    if (object.instanceColor) object.instanceColor.needsUpdate = true;
    return;
  }
  for (const material of objectMaterials(object)) {
    if (!("color" in material) || !(material.color instanceof THREE.Color)) continue;
    material.color.setHex(hex);
    // A material registered for selection returns to its base colour when deselected.
    if (typeof material.userData.viewportBaseColor === "number") material.userData.viewportBaseColor = hex;
  }
}

/**
 * Rewrites a grid helper's colour attribute in three's own layout: four vertices per line
 * index, the centre index (when the division count is even) in the first colour and every
 * other index in the second.
 */
function paintGridColors(grid: THREE.LineSegments, roles: GridPaletteRoles, theme: ViewportThemePresentation): void {
  const colors = grid.geometry.getAttribute("color") as THREE.BufferAttribute | undefined;
  if (!colors) return;
  const lineIndices = colors.count / 4;
  const centreIndex = (lineIndices - 1) / 2;
  const centre = scratchBaseColor.setHex(viewportRoleHex(theme, roles.centreLine));
  const line = scratchSecondColor.setHex(viewportRoleHex(theme, roles.line));
  for (let index = 0; index < lineIndices; index += 1) {
    const color = index === centreIndex ? centre : line;
    for (let vertex = index * 4; vertex < index * 4 + 4; vertex += 1) colors.setXYZ(vertex, color.r, color.g, color.b);
  }
  colors.needsUpdate = true;
}

function copyRendererInfo(info: THREE.WebGLInfo): ViewportRendererInfo {
  return Object.freeze({
    geometries: info.memory.geometries,
    textures: info.memory.textures,
    calls: info.render.calls,
    triangles: info.render.triangles,
    points: info.render.points,
    lines: info.render.lines
  });
}

type MutableOwnedCounts = { -readonly [K in keyof ViewportOwnedCounts]: number };

const OWNED_COUNT_KEYS: readonly (keyof ViewportOwnedCounts)[] = Object.freeze([
  "pipeMeshes",
  "nodeMeshes",
  "supportMeshes",
  "componentMeshes",
  "geometries",
  "materials",
  "textures",
  "instanceMatrices",
  "instanceColors",
  "controls",
  "eventBindings",
  "resizeObservers"
]);

function emptyOwnedCounts(): MutableOwnedCounts {
  return {
    pipeMeshes: 0,
    nodeMeshes: 0,
    supportMeshes: 0,
    componentMeshes: 0,
    geometries: 0,
    materials: 0,
    textures: 0,
    instanceMatrices: 0,
    instanceColors: 0,
    controls: 0,
    eventBindings: 0,
    resizeObservers: 0
  };
}

function addOwnedCounts(target: MutableOwnedCounts, source: Partial<ViewportOwnedCounts>): void {
  for (const key of OWNED_COUNT_KEYS) target[key] += source[key] ?? 0;
}

function countOwnedObjects(objects: readonly THREE.Object3D[]): MutableOwnedCounts {
  const counts = emptyOwnedCounts();
  const geometries = new Set<THREE.BufferGeometry>();
  const materials = new Set<THREE.Material>();
  const textures = new Set<THREE.Texture>();
  const instances = new Set<THREE.InstancedMesh>();
  const meshes = new Set<THREE.Object3D>();
  for (const root of objects) {
    root.traverse((object) => {
      if ((object instanceof THREE.Mesh || object instanceof THREE.Line || object instanceof THREE.Points) &&
          !meshes.has(object)) {
        meshes.add(object);
        const kind = object.userData.viewportOwnershipKind as "pipe" | "node" | "support" | "component" | undefined;
        if (kind === "pipe") counts.pipeMeshes += 1;
        if (kind === "node") counts.nodeMeshes += 1;
        if (kind === "support") counts.supportMeshes += 1;
        if (kind === "component") counts.componentMeshes += 1;
      }
      if (object instanceof THREE.InstancedMesh) instances.add(object);
      const renderable = object as THREE.Object3D & {
        geometry?: THREE.BufferGeometry;
        material?: THREE.Material | THREE.Material[];
      };
      if (renderable.geometry) geometries.add(renderable.geometry);
      for (const material of objectMaterials(object)) {
        materials.add(material);
        for (const value of Object.values(material)) if (value instanceof THREE.Texture) textures.add(value);
      }
    });
  }
  counts.geometries = geometries.size;
  counts.materials = materials.size;
  counts.textures = textures.size;
  counts.instanceMatrices = instances.size;
  counts.instanceColors = [...instances].filter((instance) => instance.instanceColor !== null).length;
  return counts;
}

function ownershipKindFromKey(key: EntityKey): "pipe" | "node" | "support" | "component" | null {
  try {
    const parsed: unknown = JSON.parse(key);
    if (!Array.isArray(parsed)) return null;
    const type = parsed[0];
    return type === "pipe" || type === "node" || type === "support" || type === "component" ? type : null;
  } catch {
    return null;
  }
}
