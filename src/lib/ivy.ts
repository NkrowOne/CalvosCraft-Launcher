import {
  AmbientLight,
  BufferGeometry,
  DirectionalLight,
  DoubleSide,
  Float32BufferAttribute,
  Group,
  Mesh,
  MeshLambertMaterial,
  NearestFilter,
  PerspectiveCamera,
  Quaternion,
  Scene,
  ShaderChunk,
  SRGBColorSpace,
  TextureLoader,
  Vector3,
  WebGLRenderer,
} from 'three';
import type { Moment } from './daytime';
import model from './ivy-model.json';

/** «wave» saluda, «nod» asiente y «point» señala lo que tiene al lado */
export type Gesture = 'wave' | 'nod' | 'point';
export type Mouth = 'closed' | 'small' | 'open';

type Point = [number, number, number];
type Side = 'north' | 'south' | 'east' | 'west' | 'up' | 'down';
interface Part {
  pivot: Point;
  boxes: { from: Point; to: Point; faces: Partial<Record<Side, [number, number, number, number]>> }[];
}
type PartName = keyof typeof model;

const SHEET = { width: 128, height: 64 };
/** Las caras, en fila en la lámina. Cada una mide 8 × 8. */
const FACE = { closed: 0, half: 1, closedShut: 2, open: 3, openShut: 4, small: 5, smallShut: 6 };
const FACE_BOX = { from: [-3.75, 0, -3.75] as Point, to: [3.75, 7.5, 3.75] as Point };

const PIXELS = 11; // Lo que mide en pantalla cada unidad del modelo
const FEET = 4.6; // Hasta aquí llega el borde inferior: se la ve desde las rodillas
const FOV = 22;
const LENGTH: Record<Gesture, number> = { wave: 2.1, nod: 0.75, point: 2.4 };

const rad = (degrees: number) => (degrees * Math.PI) / 180;
const clamp = (value: number, limit: number) => Math.max(-limit, Math.min(limit, value));
const DOWN = new Vector3(0, -1, 0);

/** Las cuatro esquinas de una cara, desde arriba a la izquierda de su dibujo, como las lee el juego. */
function corners(side: Side, [x0, y0, z0]: Point, [x1, y1, z1]: Point): Point[] {
  switch (side) {
    case 'north': return [[x1, y1, z0], [x0, y1, z0], [x1, y0, z0], [x0, y0, z0]];
    case 'south': return [[x0, y1, z1], [x1, y1, z1], [x0, y0, z1], [x1, y0, z1]];
    case 'east': return [[x1, y1, z1], [x1, y1, z0], [x1, y0, z1], [x1, y0, z0]];
    case 'west': return [[x0, y1, z0], [x0, y1, z1], [x0, y0, z0], [x0, y0, z1]];
    case 'up': return [[x0, y1, z0], [x1, y1, z0], [x0, y1, z1], [x1, y1, z1]];
    case 'down': return [[x0, y0, z1], [x1, y0, z1], [x0, y0, z0], [x1, y0, z0]];
  }
}

const NORMAL: Record<Side, Point> = { north: [0, 0, -1], south: [0, 0, 1], east: [1, 0, 0], west: [-1, 0, 0], up: [0, 1, 0], down: [0, -1, 0] };

function uvs([u0, v0, u1, v1]: number[]): number[] {
  // Un poco hacia dentro: en el borde se colaría el color del dibujo de al lado
  const inset = (a: number, b: number) => a + Math.sign(b - a) * 0.03;
  const [left, right] = [inset(u0, u1) / SHEET.width, inset(u1, u0) / SHEET.width];
  const [top, bottom] = [1 - inset(v0, v1) / SHEET.height, 1 - inset(v1, v0) / SHEET.height];
  return [left, top, right, top, left, bottom, right, bottom];
}

function geometry(faces: { side: Side; from: Point; to: Point; uv: number[] }[]): BufferGeometry {
  const position: number[] = [];
  const normal: number[] = [];
  const uv: number[] = [];
  const index: number[] = [];
  faces.forEach((face, i) => {
    for (const corner of corners(face.side, face.from, face.to)) {
      position.push(...corner);
      normal.push(...NORMAL[face.side]);
    }
    uv.push(...uvs(face.uv));
    const n = i * 4;
    index.push(n, n + 2, n + 1, n + 2, n + 3, n + 1);
  });
  const result = new BufferGeometry();
  result.setAttribute('position', new Float32BufferAttribute(position, 3));
  result.setAttribute('normal', new Float32BufferAttribute(normal, 3));
  result.setAttribute('uv', new Float32BufferAttribute(uv, 2));
  result.setIndex(index);
  return result;
}

const faceUv = (frame: number) => uvs([64 + frame * 8, 32, 72 + frame * 8, 40]);

/** Ivy en 3D, con las mismas piezas y los mismos gestos que en el servidor. */
export class IvyStage {
  private readonly renderer: WebGLRenderer;
  private readonly scene = new Scene();
  private readonly camera = new PerspectiveCamera(FOV, 1, 1, 2000);
  private readonly body = new Group();
  private readonly parts = {} as Record<PartName, Group>;
  private readonly material: MeshLambertMaterial;
  private readonly face: BufferGeometry;
  private readonly ambient = new AmbientLight();
  private readonly front = new DirectionalLight();
  private readonly rim = new DirectionalLight();

  private frame = 0;
  private last = 0;
  private time = 0;
  private shownFace = -1;
  private ready = false;
  private disposed = false;

  private running = false;
  private still = false;
  private gesture: { name: Gesture; start: number } | null = null;
  private mouth: Mouth = 'open';
  private covered = false;
  private look = { x: 0.25, y: 0 };
  private head = { yaw: 0, pitch: 0, roll: 0 };
  private reach = 0;
  private blinkAt = 2;

  constructor(private readonly canvas: HTMLCanvasElement, onReady: () => void) {
    this.renderer = new WebGLRenderer({ canvas, alpha: true, antialias: true, powerPreference: 'low-power' });
    this.renderer.setPixelRatio(Math.min(2, window.devicePixelRatio || 1));

    const texture = new TextureLoader().load('/img/ivy-piezas.png', () => {
      if (this.disposed) return;
      this.ready = true;
      this.render(0);
      onReady();
    });
    texture.magFilter = texture.minFilter = NearestFilter;
    texture.generateMipmaps = false;
    texture.colorSpace = SRGBColorSpace;
    this.material = new MeshLambertMaterial({ map: texture, alphaTest: 0.5, side: DoubleSide });
    // Con «centroid», el borde suavizado de una cara no toma el color del dibujo de al lado
    const centroid = (chunk: 'uv_pars_vertex' | 'uv_pars_fragment') => ShaderChunk[chunk].replace('varying vec2 vMapUv', 'centroid varying vec2 vMapUv');
    this.material.onBeforeCompile = (shader) => {
      shader.vertexShader = shader.vertexShader.replace('#include <uv_pars_vertex>', centroid('uv_pars_vertex'));
      shader.fragmentShader = shader.fragmentShader.replace('#include <uv_pars_fragment>', centroid('uv_pars_fragment'));
    };

    for (const [name, part] of Object.entries(model) as unknown as [PartName, Part][]) {
      const group = new Group();
      group.position.set(...part.pivot);
      const faces = part.boxes.flatMap(({ from, to, faces }) => (Object.entries(faces) as [Side, number[]][]).map(([side, uv]) => ({ side, from, to, uv })));
      group.add(new Mesh(geometry(faces), this.material));
      this.parts[name] = group;
      this.body.add(group);
    }
    for (const leg of [this.parts.rightLeg, this.parts.leftLeg]) leg.scale.set(0.98, 1, 0.98); // Por debajo de la sudadera, sin parpadeos
    this.face = geometry([{ side: 'north', ...FACE_BOX, uv: [0, 0, 0, 0] }]);
    this.parts.head.add(new Mesh(this.face, this.material));
    this.parts.head.rotation.order = 'YXZ';

    this.front.position.set(-0.35, 0.5, 1);
    this.rim.position.set(-1, 0.6, -0.8);
    this.scene.add(this.body, this.ambient, this.front, this.rim);
    this.setMoment('dia');
    this.relax();
  }

  setMoment(moment: Moment) {
    const night = moment === 'noche';
    this.ambient.color.set(night ? '#d6ddf5' : '#ffffff');
    this.ambient.intensity = night ? 2.15 : 2.05;
    this.front.color.set(night ? '#ffe9c4' : '#fffaf0');
    this.front.intensity = night ? 1.15 : 1.3;
    this.rim.color.set(night ? '#9db4ff' : '#ffffff');
    this.rim.intensity = night ? 1.2 : 0.6;
    this.redraw();
  }

  /** La escena siempre se ve desde el mismo punto: Ivy no cambia de tamaño con la ventana. */
  resize(width: number, height: number) {
    if (!width || !height) return;
    const distance = height / PIXELS / 2 / Math.tan(rad(FOV / 2));
    this.camera.aspect = width / height;
    this.camera.position.set(0, FEET + height / PIXELS / 2, distance);
    this.camera.updateProjectionMatrix();
    this.renderer.setSize(width, height, false);
    this.redraw();
  }

  /** Sin movimiento, se queda en la postura final. */
  setStill(still: boolean) {
    this.still = still;
    this.redraw();
  }

  /** Con la ventana en segundo plano no se dibuja. */
  setRunning(running: boolean) {
    if (running === this.running) return;
    this.running = running;
    cancelAnimationFrame(this.frame);
    this.last = 0;
    if (running) this.frame = requestAnimationFrame(this.tick);
  }

  play(gesture: Gesture) {
    this.gesture = { name: gesture, start: this.time };
  }

  setMouth(mouth: Mouth) {
    this.mouth = mouth;
  }

  /** Se tapa los ojos mientras se escribe la contraseña. */
  setCovered(covered: boolean) {
    if (covered === this.covered) return;
    this.covered = covered;
    this.blinkAt = this.time + 1.5;
    this.redraw();
  }

  /** Mira hacia un punto de la ventana. */
  lookAt(x: number, y: number) {
    const box = this.canvas.getBoundingClientRect();
    const headY = box.bottom - (26 - FEET) * PIXELS;
    this.look.x = clamp((x - box.left - box.width / 2) / 620, 0.62);
    this.look.y = clamp((y - headY) / 620, 0.34);
  }

  dispose() {
    this.disposed = true;
    cancelAnimationFrame(this.frame);
    this.scene.traverse((object) => object instanceof Mesh && object.geometry.dispose());
    this.material.map?.dispose();
    this.material.dispose();
    this.renderer.dispose();
    this.renderer.forceContextLoss(); // El navegador limita cuántos puede haber a la vez
  }

  private tick = (now: number) => {
    this.frame = requestAnimationFrame(this.tick);
    const step = this.last ? Math.min(0.1, (now - this.last) / 1000) : 0;
    this.last = now;
    if (!this.still) this.render(step);
  };

  private redraw() {
    if (this.still || !this.running) this.render(this.still ? 10 : 0);
  }

  private relax() {
    this.parts.rightArm.rotation.z = rad(6);
    this.parts.leftArm.rotation.z = rad(-6);
  }

  private aim(name: 'rightArm' | 'leftArm', x: number, y: number, z: number, speed: number, step: number) {
    const target = new Quaternion().setFromUnitVectors(DOWN, new Vector3(x, y, z).normalize());
    this.parts[name].quaternion.slerp(target, 1 - Math.exp(-step / speed));
  }

  private render(step: number) {
    if (!this.ready || this.disposed) return;
    this.time += step;
    const t = this.time;
    const ease = (speed: number) => 1 - Math.exp(-step / speed);

    if (this.gesture && t - this.gesture.start > LENGTH[this.gesture.name]) this.gesture = null;
    const name = this.still ? null : this.gesture?.name;
    const g = this.gesture ? t - this.gesture.start : 0;
    const wave = this.still ? 0 : Math.sin(t * 1.05);

    // Brazos: cada uno apunta hacia donde le toca. En el modelo, la derecha de la pantalla es la x negativa.
    let right: [Point, number] = [[Math.sin(rad(6 + wave * 1.6)), -1, 0.02], 0.16];
    let left: [Point, number] = [[-Math.sin(rad(6 + wave * 1.6)), -1, 0.02], 0.16];
    let roll = wave * 0.012;
    let nod = 0;
    let reach = 0;
    if (this.covered) {
      // Las manos, delante de los ojos: la cabeza se echa un poco hacia atrás para dejarles sitio
      right = [[-0.36, 0.6, -0.72], 0.09];
      left = [[0.36, 0.6, -0.72], 0.09];
      nod = -0.16;
      reach = 1;
    } else if (name === 'wave' && g < 1.8) {
      const angle = rad(g < 0.3 ? 128 : 121 + 18 * Math.sin((g - 0.3) * 10.5));
      right = [[Math.sin(angle), -Math.cos(angle), -0.12], 0.075];
      roll = 0.09;
    } else if (name === 'point' && g < 2) {
      // Casi todo hacia delante: más de lado, la mano se sale del panel
      left = [[-0.24, 0.12 + 0.05 * Math.sin(g * 8), -0.62], 0.1];
      roll = -0.05;
    } else if (name === 'nod') {
      nod = Math.max(0, Math.sin((g / LENGTH.nod) * Math.PI * 4 - 0.4)) * 0.17;
    }
    this.aim('rightArm', ...right[0], right[1], step);
    this.aim('leftArm', ...left[0], left[1], step);

    // Los hombros se adelantan para que los brazos no atraviesen la cabeza
    this.reach += (reach - this.reach) * ease(0.09);
    for (const [arm, side] of [[this.parts.rightArm, 1], [this.parts.leftArm, -1]] as const) {
      arm.position.set(side * (4.6875 + 0.25 * this.reach), 20.625 + 0.4 * this.reach, -2.4 * this.reach);
    }

    const breath = this.still ? 0 : Math.sin(t * 1.7) * 0.07;
    this.parts.body.scale.y = 1 + breath * 0.012;
    this.parts.head.position.y = 22.5 + breath;

    const turn = rad(13) + this.head.yaw * 0.22;
    this.body.rotation.y = Math.PI + turn;
    const look = this.still ? { x: 0.25, y: 0.02 } : this.look;
    this.head.yaw += (look.x - this.head.yaw) * ease(0.2);
    this.head.pitch += (look.y + nod - this.head.pitch) * ease(nod > 0 ? 0.05 : 0.18);
    this.head.roll += (roll - this.head.roll) * ease(0.18);
    this.parts.head.rotation.set(-this.head.pitch, this.head.yaw - turn * 0.8, this.head.roll);

    this.setFace();
    this.renderer.render(this.scene, this.camera);
  }

  private setFace() {
    const since = this.time - this.blinkAt;
    if (since > 0.13) this.blinkAt = this.time + 2.2 + Math.random() * 3.2;
    const shut = this.covered || (!this.still && since > 0 && since <= 0.13);
    const next = FACE[shut ? (`${this.mouth}Shut` as const) : this.mouth];
    if (next === this.shownFace) return;
    this.shownFace = next;
    this.face.setAttribute('uv', new Float32BufferAttribute(faceUv(next), 2));
  }
}
